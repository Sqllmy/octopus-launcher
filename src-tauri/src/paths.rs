//! Układ katalogu danych launchera (`<data_dir>/mc-launcher/`):
//!
//! ```text
//! instances/            izolowane profile i modpacki
//! runtime/              assets/ libraries/ versions/ natives/ java/ (+ launcher_profiles.json dla instalatorów)
//! custom/               themes/ locales/ skins/ – zasoby użytkownika
//! cache/                tmp/ loaders/ version_manifest_v2.json
//! exports/              eksportowane paczki i pliki
//! settings.json, accounts.json
//! ```
//! Starszy, rozproszony układ jest migrowany przy starcie przez [`migrate`].

use std::path::{Path, PathBuf};

pub fn root() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("mc-launcher")
}

fn instances_override() -> &'static std::sync::RwLock<Option<PathBuf>> {
    static O: std::sync::OnceLock<std::sync::RwLock<Option<PathBuf>>> = std::sync::OnceLock::new();
    O.get_or_init(|| std::sync::RwLock::new(None))
}

/// Ustawia własny katalog instancji (pusty = domyślny `<root>/instances`).
pub fn set_instances_override(dir: &str) {
    let v = dir.trim();
    *instances_override().write().unwrap_or_else(|e| e.into_inner()) = if v.is_empty() { None } else { Some(PathBuf::from(v)) };
}

pub fn instances_dir() -> PathBuf {
    instances_override().read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| root().join("instances"))
}
pub fn runtime_dir() -> PathBuf {
    root().join("runtime")
}
pub fn versions_dir() -> PathBuf {
    runtime_dir().join("versions")
}
pub fn version_dir(id: &str) -> PathBuf {
    versions_dir().join(id)
}
pub fn libraries_dir() -> PathBuf {
    runtime_dir().join("libraries")
}
pub fn assets_dir() -> PathBuf {
    runtime_dir().join("assets")
}
pub fn natives_dir(id: &str) -> PathBuf {
    runtime_dir().join("natives").join(id)
}
/// Własne środowiska Java (Temurin): `runtime/java/java-<ver>/`.
pub fn runtimes_dir() -> PathBuf {
    runtime_dir().join("java")
}
pub fn custom_dir() -> PathBuf {
    root().join("custom")
}
pub fn themes_dir() -> PathBuf {
    custom_dir().join("themes")
}
pub fn locales_dir() -> PathBuf {
    custom_dir().join("locales")
}
/// Biblioteka skinów: `custom/skins/library.json` + `custom/skins/<id>.png`.
pub fn skins_dir() -> PathBuf {
    custom_dir().join("skins")
}
pub fn favorites_dir() -> PathBuf {
    custom_dir().join("favorites")
}
pub fn cache_dir() -> PathBuf {
    root().join("cache")
}
pub fn tmp_dir() -> PathBuf {
    cache_dir().join("tmp")
}
pub fn loaders_dir() -> PathBuf {
    cache_dir().join("loaders")
}
pub fn manifest_cache() -> PathBuf {
    cache_dir().join("version_manifest_v2.json")
}
pub fn exports_dir() -> PathBuf {
    root().join("exports")
}
pub fn settings_file() -> PathBuf {
    root().join("settings.json")
}
pub fn auth_file() -> PathBuf {
    root().join("auth.json")
}
pub fn accounts_file() -> PathBuf {
    root().join("accounts.json")
}

/// Przenosi `from` → `to` bez nadpisywania: brakujące elementy są przenoszone, kolidujące
/// zostają w źródle (nic nie ginie). Zwraca liczbę pominiętych kolizji.
fn merge_move(from: &Path, to: &Path) -> usize {
    if !from.exists() {
        return 0;
    }
    if !to.exists() {
        if let Some(p) = to.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if std::fs::rename(from, to).is_ok() {
            return 0;
        }
    }
    if from.is_dir() && to.is_dir() {
        let mut skipped = 0;
        for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
            skipped += merge_move(&e.path(), &to.join(e.file_name()));
        }
        let _ = std::fs::remove_dir(from); // tylko jeśli pusty
        skipped
    } else {
        1
    }
}

/// Zamienia stare absolutne ścieżki w plikach JSON (ustawienia, instancje) na nowe.
fn rewrite_paths(file: &Path, pairs: &[(String, String)]) {
    let Ok(mut s) = std::fs::read_to_string(file) else { return };
    let before = s.clone();
    for (old, new) in pairs {
        s = s.replace(old, new);
        // forma z ucieczkami JSON (Windows: `\\`)
        let (eo, en) = (old.replace('\\', "\\\\"), new.replace('\\', "\\\\"));
        if eo != *old {
            s = s.replace(&eo, &en);
        }
    }
    if s != before {
        let _ = std::fs::write(file, s);
    }
}

/// Jednorazowa, bezpieczna migracja starego układu katalogów. Idempotentna.
pub fn migrate() {
    let r = root();
    if !r.is_dir() {
        return;
    }
    let moves: [(&str, PathBuf); 13] = [
        ("assets", assets_dir()),
        ("libraries", libraries_dir()),
        ("versions", versions_dir()),
        ("natives", runtime_dir().join("natives")),
        ("runtimes", runtimes_dir()),
        ("launcher_profiles.json", runtime_dir().join("launcher_profiles.json")),
        ("themes", themes_dir()),
        ("locales", locales_dir()),
        ("skins", skins_dir()),
        ("tmp", tmp_dir()),
        ("loaders", loaders_dir()),
        ("version_manifest_v2.json", manifest_cache()),
        // Pozostałość po starym trybie jednego katalogu gry (nieużywana przez kod) – zachowana, bo
        // może zawierać światy i ustawienia użytkownika.
        ("game", r.join("legacy").join("game")),
    ];
    let mut moved_java = false;
    for (old, new) in moves {
        let from = r.join(old);
        if from.exists() {
            let skipped = merge_move(&from, &new);
            if old == "runtimes" {
                moved_java = true;
            }
            if skipped > 0 {
                eprintln!("migracja: {old}: {skipped} elementów pozostawiono w starym miejscu (kolizje)");
            }
        }
    }
    if moved_java {
        let pairs = vec![(r.join("runtimes").to_string_lossy().into_owned(), runtimes_dir().to_string_lossy().into_owned())];
        rewrite_paths(&settings_file(), &pairs);
        for e in std::fs::read_dir(instances_dir()).into_iter().flatten().flatten() {
            rewrite_paths(&e.path().join("instance.json"), &pairs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ręczny test na kopii prawdziwych danych: `XDG_DATA_HOME=<kopia> cargo test migrate_layout -- --ignored`.
    #[test]
    #[ignore]
    fn migrate_layout() {
        migrate();
        for d in ["runtime/assets", "runtime/libraries", "runtime/versions", "custom/locales", "cache", "legacy/game", "instances"] {
            assert!(root().join(d).exists(), "brak {d}");
        }
        for d in ["assets", "libraries", "versions", "natives", "game", "tmp", "locales"] {
            assert!(!root().join(d).exists(), "stary {d} nadal jest");
        }
        migrate(); // idempotencja
    }

    #[test]
    fn merge_move_never_overwrites() {
        let base = std::env::temp_dir().join(format!("octopus-mig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (a, b) = (base.join("a"), base.join("b"));
        std::fs::create_dir_all(a.join("sub")).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("same.txt"), "stare").unwrap();
        std::fs::write(a.join("only.txt"), "x").unwrap();
        std::fs::write(a.join("sub/f.txt"), "y").unwrap();
        std::fs::write(b.join("same.txt"), "nowe").unwrap();
        let skipped = merge_move(&a, &b);
        assert_eq!(skipped, 1);
        assert_eq!(std::fs::read_to_string(b.join("same.txt")).unwrap(), "nowe");
        assert!(b.join("only.txt").is_file() && b.join("sub/f.txt").is_file());
        assert_eq!(std::fs::read_to_string(a.join("same.txt")).unwrap(), "stare"); // nic nie zginęło
        let _ = std::fs::remove_dir_all(&base);
    }
}
