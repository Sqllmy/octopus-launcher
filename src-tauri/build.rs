use std::path::Path;

/// Wczytuje `KEY='value'` / `KEY=value` z pliku .env (bez cudzysłowów).
fn read_env_file(path: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines().find_map(|line| {
        let (k, v) = line.trim().split_once('=')?;
        if k.trim() != key {
            return None;
        }
        let v = v.trim().trim_matches('"').trim_matches('\'').trim();
        Some(v.to_string()).filter(|s| !s.is_empty())
    })
}

fn main() {
    // Klucz CurseForge wbudowywany przy kompilacji: zmienna środowiskowa ma pierwszeństwo,
    // w przeciwnym razie lokalny plik ../.env (nie trafia do repozytorium).
    println!("cargo:rerun-if-env-changed=CURSEFORGE_API_KEY");
    println!("cargo:rerun-if-changed=../.env");
    if std::env::var("CURSEFORGE_API_KEY").map(|v| v.trim().is_empty()).unwrap_or(true) {
        if let Some(key) = read_env_file(Path::new("../.env"), "CURSEFORGE_API_KEY") {
            println!("cargo:rustc-env=CURSEFORGE_API_KEY={key}");
        }
    }
    tauri_build::build()
}
