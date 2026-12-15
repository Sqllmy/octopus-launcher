//! Bezpieczne zapisy plików: atomowo (plik tymczasowy + rename) i z restrykcyjnymi uprawnieniami.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};

static SEQ: AtomicU64 = AtomicU64::new(0);

/// Tworzy katalog (z rodzicami); na Uniksie z trybem 0700.
pub fn create_private_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn write_inner(path: &Path, data: &[u8], private: bool) -> Result<()> {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir)?;
    let name = path.file_name().context("pusta nazwa pliku")?.to_string_lossy().into_owned();
    let tmp = dir.join(format!(".{name}.{}.{}.tmp", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
    let res = (|| -> Result<()> {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(if private { 0o600 } else { 0o644 });
        }
        let _ = private;
        let mut f = opts.open(&tmp)?;
        f.write_all(data)?;
        f.flush()?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Zwraca `root/rel`, tworząc brakujące katalogi pośrednie i odmawiając, gdy któryś istniejący
/// element ścieżki jest dowiązaniem symbolicznym (ochrona przed wyjściem poza `root` przy rozpakowywaniu).
pub fn safe_join_create(root: &Path, rel: &Path) -> Result<std::path::PathBuf> {
    let mut cur = root.to_path_buf();
    let comps: Vec<_> = rel.components().collect();
    for (i, c) in comps.iter().enumerate() {
        cur.push(c);
        let last = i + 1 == comps.len();
        match std::fs::symlink_metadata(&cur) {
            Ok(md) if md.file_type().is_symlink() => anyhow::bail!("dowiązanie symboliczne w ścieżce: {}", cur.display()),
            Ok(_) => {}
            Err(_) if !last => std::fs::create_dir(&cur)?,
            Err(_) => {}
        }
    }
    Ok(cur)
}

/// Tworzy (obcina) plik zwykły; odmawia, gdy w tym miejscu jest dowiązanie symboliczne.
pub fn create_regular(path: &Path) -> Result<std::fs::File> {
    if let Ok(md) = std::fs::symlink_metadata(path) {
        if md.file_type().is_symlink() {
            anyhow::bail!("odmowa zapisu przez dowiązanie symboliczne: {}", path.display());
        }
    }
    Ok(std::fs::File::create(path)?)
}

/// Atomowy zapis: dane trafiają do pliku tymczasowego w tym samym katalogu, po `fsync` następuje `rename`.
pub fn write_atomic(path: &Path, data: impl AsRef<[u8]>) -> Result<()> {
    write_inner(path, data.as_ref(), false)
}

/// Jak `write_atomic`, ale plik ma tryb 0600 (Unix), a katalog nadrzędny 0700 jeśli został utworzony tu.
pub fn write_private(path: &Path, data: impl AsRef<[u8]>) -> Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.exists()) {
        create_private_dir(dir)?;
    }
    write_inner(path, data.as_ref(), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_atomically_and_privately() {
        let d = std::env::temp_dir().join(format!("octo-fs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = d.join("a/b.json");
        write_private(&f, b"1").unwrap();
        write_private(&f, b"22").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"22");
        assert_eq!(std::fs::read_dir(d.join("a")).unwrap().count(), 1); // brak pozostałości .tmp
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(std::fs::metadata(d.join("a")).unwrap().permissions().mode() & 0o777, 0o700);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// Wolne miejsce (bajty) na dysku, na którym leży `path` (najbliższy istniejący katalog nadrzędny).
pub fn free_space(path: &Path) -> Option<u64> {
    let mut p = path.to_path_buf();
    while !p.exists() {
        p = p.parent()?.to_path_buf();
    }
    let p = p.canonicalize().ok()?;
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter(|d| p.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
}

/// Odmawia dużego pobierania, gdy brakuje miejsca (rozmiar + 256 MB zapasu). Gdy miejsca nie da się
/// ustalić, nie blokuje (lepszy błąd zapisu niż fałszywy alarm).
pub fn ensure_free_space(path: &Path, needed: u64) -> anyhow::Result<()> {
    const MARGIN: u64 = 256 * 1024 * 1024;
    if let Some(free) = free_space(path) {
        let need = needed.saturating_add(MARGIN);
        if free < need {
            anyhow::bail!(
                "Za mało wolnego miejsca na dysku: potrzeba ok. {} MB, dostępne {} MB",
                need / 1_048_576,
                free / 1_048_576
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod space_tests {
    use super::*;

    #[test]
    fn rejects_impossible_size_and_accepts_tiny() {
        let tmp = std::env::temp_dir();
        if free_space(&tmp).is_none() {
            return; // środowisko bez listy dysków (np. kontener) – nic do sprawdzenia
        }
        assert!(ensure_free_space(&tmp.join("nie-istnieje/x"), u64::MAX / 2).is_err());
        assert!(ensure_free_space(&tmp, 1).is_ok());
    }
}
