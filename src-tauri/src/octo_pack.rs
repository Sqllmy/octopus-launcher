//! Eksport paczek do formatu `.0cto` (Beta): archiwum ZIP z `manifest.json` i zawartością instancji.
//! Specyfikacja: `docs/0cto-format.md`. Na razie tylko eksport; manifest zawiera wszystko, czego
//! przyszły import potrzebuje (wersja formatu, ustawienia instancji, lista plików z sumami SHA-256).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

use crate::{instances, java, paths};

pub const FORMAT: &str = "0cto";
pub const FORMAT_VERSION: u32 = 1;
const MAX_FILES: usize = 100_000;
const MAX_TOTAL: u64 = 6 * 1024 * 1024 * 1024;
const MAX_FILE: u64 = 1024 * 1024 * 1024;
const MAX_INSTANCES: usize = 50;

/// Katalogi i pliki instancji, które trafiają do paczki (reszta: logi, crash-reports, cache itp. – pomijana).
const INCLUDE_DIRS: &[&str] = &["mods", "config", "resourcepacks", "shaderpacks", "datapacks", "defaultconfigs", "kubejs", "scripts"];
const INCLUDE_FILES: &[&str] = &["options.txt", "optionsof.txt", "optionsshaders.txt", "servers.dat"];
const WORLDS_DIR: &str = "saves";

/// Elementy najwyższego poziomu, które użytkownik może zaznaczyć w panelu eksportu (nic poza tą listą nie trafia do paczki).
pub fn selectable() -> Vec<&'static str> {
    INCLUDE_DIRS.iter().chain(INCLUDE_FILES).copied().chain([WORLDS_DIR]).collect()
}

/// Domyślnie zaznaczone elementy (wszystko oprócz światów).
fn default_items() -> Vec<String> {
    selectable().into_iter().filter(|n| *n != WORLDS_DIR).map(String::from).collect()
}

/// Katalogi i pliki, których nie eksportujemy nigdy – także zagnieżdżone (logi, konta, sesje, cache, pliki tymczasowe).
const DENY_DIRS: &[&str] = &["logs", "log", "crash-reports", "cache", ".cache", "accounts", "sessions", "tokens", ".git"];
const DENY_FILES: &[&str] = &["accounts.json", "launcher_accounts.json", "launcher_profiles.json", "usercache.json", "session.lock", "latest.log", "debug.log"];
const DENY_EXT: &[&str] = &[".part", ".log", ".tmp", ".lock"];

/// Czy ścieżka względna (separator `/`) jest objęta twardym wykluczeniem bezpieczeństwa.
pub(crate) fn denied(rel: &str) -> bool {
    let parts: Vec<String> = rel.split('/').map(|p| p.to_ascii_lowercase()).collect();
    let Some((file, dirs)) = parts.split_last() else { return true };
    dirs.iter().any(|d| DENY_DIRS.contains(&d.as_str())) || DENY_FILES.contains(&file.as_str()) || DENY_EXT.iter().any(|e| file.ends_with(e))
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct FileEntry {
    /// Ścieżka względem katalogu instancji (separator `/`).
    path: String,
    size: u64,
    sha256: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct JavaInfo {
    /// Główna wersja Javy ustawionej ręcznie dla instancji; `None` = dobór automatyczny.
    major: Option<u32>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct InstanceSettings {
    ram_gb: Option<u32>,
    ram_min_gb: Option<u32>,
    jvm_args: Option<String>,
    window_width: Option<u32>,
    window_height: Option<u32>,
    fullscreen: Option<bool>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct InstanceEntry {
    /// Klucz w archiwum: pliki leżą w `instances/<key>/…`.
    key: String,
    name: String,
    mc_version: String,
    loader: String,
    loader_version: Option<String>,
    color: String,
    icon: String,
    java: JavaInfo,
    settings: InstanceSettings,
    playtime_secs: u64,
    files: Vec<FileEntry>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Launcher {
    name: &'static str,
    version: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format: &'static str,
    format_version: u32,
    beta: bool,
    created_at: u64,
    launcher: Launcher,
    includes_worlds: bool,
    instances: Vec<InstanceEntry>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    pub size: u64,
    pub instances: usize,
    pub files: usize,
}

/// Pozycja panelu eksportu: element najwyższego poziomu z szacowanym rozmiarem.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportItem {
    pub name: String,
    pub is_dir: bool,
    pub files: usize,
    pub size: u64,
    pub default_on: bool,
}

/// Liczy pliki i rozmiar elementu (bez dowiązań symbolicznych i wykluczeń), z górnym limitem odwiedzin.
fn measure(path: &Path, rel: &str) -> (usize, u64) {
    let (mut files, mut size, mut visited) = (0usize, 0u64, 0usize);
    let mut stack = vec![(path.to_path_buf(), rel.to_string())];
    while let Some((p, r)) = stack.pop() {
        visited += 1;
        if visited > MAX_FILES * 2 {
            break;
        }
        let Ok(md) = p.symlink_metadata() else { continue };
        if md.is_file() && !denied(&r) {
            files += 1;
            size += md.len();
        } else if md.is_dir() && (!r.contains('/') || !denied(&format!("{r}/x"))) {
            if let Ok(rd) = std::fs::read_dir(&p) {
                for e in rd.flatten() {
                    stack.push((e.path(), format!("{r}/{}", e.file_name().to_string_lossy())));
                }
            }
        }
    }
    (files, size)
}

/// Plan eksportu: istniejące elementy z listy dozwolonych, zsumowane po wybranych instancjach.
pub fn plan(ids: &[String]) -> Result<Vec<ExportItem>> {
    if ids.len() > MAX_INSTANCES {
        bail!("Zbyt wiele paczek w jednym eksporcie (maks. {MAX_INSTANCES})");
    }
    let mut out: Vec<ExportItem> = Vec::new();
    for id in ids {
        let root = instances::dir(&instances::get(id).with_context(|| format!("Nie znaleziono paczki {id}"))?.id)?;
        for name in selectable() {
            let p = root.join(name);
            let Ok(md) = p.symlink_metadata() else { continue };
            if !(md.is_file() || md.is_dir()) {
                continue;
            }
            let (files, size) = measure(&p, name);
            match out.iter_mut().find(|i| i.name == name) {
                Some(i) => {
                    i.files += files;
                    i.size += size;
                }
                None => out.push(ExportItem { name: name.into(), is_dir: md.is_dir(), files, size, default_on: name != WORLDS_DIR }),
            }
        }
    }
    Ok(out)
}

/// Plik do spakowania: ścieżka w instancji, ścieżka na dysku, rozmiar.
type PackFile = (String, PathBuf, u64);

/// Zbiera pliki instancji do spakowania (bez dowiązań symbolicznych), z limitami liczby i rozmiaru.
fn collect(root: &Path, items: &[String], count: &mut usize, total: &mut u64) -> Result<Vec<PackFile>> {
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, String)> = Vec::new();
    for item in items {
        // tylko elementy z listy dozwolonych; reszta (logi, konta, cache…) nie ma jak się tu dostać
        if !selectable().contains(&item.as_str()) {
            bail!("Element „{item}” nie może być eksportowany");
        }
        let p = root.join(item);
        if p.symlink_metadata().is_ok() {
            stack.push((p, item.clone()));
        }
    }
    while let Some((path, rel)) = stack.pop() {
        let md = match path.symlink_metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if rel.contains('/') && denied(&rel) && md.is_file() {
            continue;
        }
        if md.is_dir() && rel.contains('/') && denied(&format!("{rel}/x")) {
            continue;
        }
        if md.is_file() {
            if md.len() > MAX_FILE {
                bail!("Plik „{rel}” jest zbyt duży do eksportu (maks. 1 GB)");
            }
            *count += 1;
            *total += md.len();
            if *count > MAX_FILES || *total > MAX_TOTAL {
                bail!("Paczka jest zbyt duża do eksportu (limit: {MAX_FILES} plików / 6 GB)");
            }
            out.push((rel, path, md.len()));
        } else if md.is_dir() {
            for e in std::fs::read_dir(&path)?.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                stack.push((e.path(), format!("{rel}/{name}")));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Bezpieczna nazwa pliku z nazwy instancji (bez separatorów i znaków specjalnych).
fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let s = s.trim_matches('-').chars().take(40).collect::<String>();
    if s.is_empty() { "paczka".into() } else { s }
}

/// Eksportuje wskazane instancje do `<dane>/exports/<nazwa>-<czas>.0cto`.
pub fn export(ids: &[String], items: Option<Vec<String>>) -> Result<ExportResult> {
    let items = items.unwrap_or_else(default_items);
    let include_worlds = items.iter().any(|i| i == WORLDS_DIR);
    if items.is_empty() {
        bail!("Nie wybrano żadnych elementów do eksportu");
    }
    if ids.is_empty() {
        bail!("Nie wybrano żadnej paczki do eksportu");
    }
    if ids.len() > MAX_INSTANCES {
        bail!("Zbyt wiele paczek w jednym eksporcie (maks. {MAX_INSTANCES})");
    }
    let dir = paths::exports_dir();
    std::fs::create_dir_all(&dir)?;
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();

    let mut entries: Vec<(InstanceEntry, Vec<PackFile>)> = Vec::new();
    let (mut count, mut total) = (0usize, 0u64);
    let mut seen = std::collections::HashSet::new();
    for (n, id) in ids.iter().enumerate() {
        if !seen.insert(id.as_str()) {
            continue;
        }
        let inst = instances::get(id).with_context(|| format!("Nie znaleziono paczki {id}"))?;
        let root = instances::dir(&inst.id)?;
        let files = collect(&root, &items, &mut count, &mut total)?;
        let java_major = inst.java_path.as_deref().and_then(|p| java::probe(Path::new(p))).map(|j| j.major);
        entries.push((
            InstanceEntry {
                key: format!("i{n}"),
                name: inst.name.clone(),
                mc_version: inst.mc_version.clone(),
                loader: inst.loader.clone(),
                loader_version: inst.loader_version.clone(),
                color: inst.color.clone(),
                icon: inst.icon.clone(),
                java: JavaInfo { major: java_major },
                settings: InstanceSettings {
                    ram_gb: inst.ram_gb,
                    ram_min_gb: inst.ram_min_gb,
                    jvm_args: inst.jvm_args.clone(),
                    window_width: inst.window_width,
                    window_height: inst.window_height,
                    fullscreen: inst.fullscreen,
                },
                playtime_secs: inst.playtime_secs,
                files: Vec::new(),
            },
            files,
        ));
    }
    crate::fsutil::ensure_free_space(&dir, total + 16 * 1024 * 1024)?;

    let base = if entries.len() == 1 { slug(&entries[0].0.name) } else { "paczki".into() };
    let path = dir.join(format!("{base}-{ts}.{FORMAT}"));
    let tmp = path.with_extension("0cto.part");
    let result = (|| -> Result<ExportResult> {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&tmp)?);
        let deflated = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        // jary i obrazy są już skompresowane – przechowujemy bez ponownego pakowania
        let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let mut written = 0usize;
        let mut manifest_instances = Vec::new();
        for (mut entry, files) in entries {
            for (rel, abs, size) in files {
                let sha = sha256_file(&abs).with_context(|| format!("Nie można odczytać {rel}"))?;
                let lower = rel.to_ascii_lowercase();
                let opts = if lower.ends_with(".jar") || lower.ends_with(".png") || lower.ends_with(".zip") || lower.ends_with(".disabled") { stored } else { deflated };
                zip.start_file(format!("instances/{}/{rel}", entry.key), opts.large_file(size > 3 * 1024 * 1024 * 1024))?;
                let mut f = std::fs::File::open(&abs)?;
                std::io::copy(&mut f, &mut zip)?;
                entry.files.push(FileEntry { path: rel, size, sha256: sha });
                written += 1;
            }
            manifest_instances.push(entry);
        }
        let manifest = Manifest {
            format: FORMAT,
            format_version: FORMAT_VERSION,
            beta: true,
            created_at: ts,
            launcher: Launcher { name: "Octopus Launcher", version: env!("CARGO_PKG_VERSION").into() },
            includes_worlds: include_worlds,
            instances: manifest_instances,
        };
        zip.start_file("manifest.json", deflated)?;
        zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
        zip.finish()?;
        std::fs::rename(&tmp, &path)?;
        Ok(ExportResult { path: path.to_string_lossy().into_owned(), size: std::fs::metadata(&path)?.len(), instances: manifest.instances.len(), files: written })
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_is_safe() {
        assert_eq!(slug("../Moja paczka!"), "Moja-paczka");
        assert_eq!(slug("///"), "paczka");
        assert!(slug(&"a".repeat(100)).len() <= 40);
    }

    #[test]
    fn collect_picks_only_whitelisted_and_skips_worlds() {
        let d = std::env::temp_dir().join(format!("octo-pack-{}", std::process::id()));
        for sub in ["mods", "config/sub", "saves/W", "logs"] {
            std::fs::create_dir_all(d.join(sub)).unwrap();
        }
        for f in ["mods/a.jar", "config/sub/x.toml", "saves/W/level.dat", "logs/latest.log", "options.txt", "secret.txt"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        let (mut c, mut t) = (0, 0);
        let names = |w: bool, c: &mut usize, t: &mut u64| {
            let mut items = default_items();
            if w {
                items.push("saves".into());
            }
            collect(&d, &items, c, t).unwrap().into_iter().map(|x| x.0).collect::<Vec<_>>()
        };
        assert_eq!(names(false, &mut c, &mut t), ["config/sub/x.toml", "mods/a.jar", "options.txt"]);
        let (mut c2, mut t2) = (0, 0);
        assert!(names(true, &mut c2, &mut t2).contains(&"saves/W/level.dat".to_string()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn hard_exclusions_apply_everywhere() {
        for bad in ["logs/latest.log", "config/logs/x.txt", "mods/a.jar.part", "saves/W/session.lock", "config/accounts.json", "config/cache/x", "config/debug.log", "mods/x.tmp"] {
            assert!(denied(bad), "{bad}");
        }
        for ok in ["mods/a.jar", "config/sub/x.toml", "options.txt", "saves/W/level.dat"] {
            assert!(!denied(ok), "{ok}");
        }
    }

    #[test]
    fn collect_rejects_unlisted_items_and_skips_denied_nested() {
        let d = std::env::temp_dir().join(format!("octo-pack-sel-{}", std::process::id()));
        for sub in ["mods", "config/cache", "logs"] {
            std::fs::create_dir_all(d.join(sub)).unwrap();
        }
        for f in ["mods/a.jar", "mods/b.jar.part", "config/x.toml", "config/cache/c.bin", "config/y.log", "logs/latest.log"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        let (mut c, mut t) = (0, 0);
        assert!(collect(&d, &["logs".to_string()], &mut c, &mut t).is_err());
        assert!(collect(&d, &["../etc".to_string()], &mut c, &mut t).is_err());
        let names: Vec<String> = collect(&d, &["mods".to_string(), "config".to_string()], &mut c, &mut t).unwrap().into_iter().map(|x| x.0).collect();
        assert_eq!(names, ["config/x.toml", "mods/a.jar"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn manifest_serializes_camel_case() {
        let m = Manifest { format: FORMAT, format_version: 1, beta: true, created_at: 1, launcher: Launcher { name: "x", version: "0".into() }, includes_worlds: false, instances: vec![] };
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["format"], "0cto");
        assert_eq!(v["formatVersion"], 1);
        assert_eq!(v["includesWorlds"], false);
    }
}
