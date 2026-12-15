//! Wykrywanie Javy (JAVA_HOME, PATH, /usr/lib/jvm, lokalizacje Windows) i dobór wersji.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Result};
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct JavaInstall {
    pub path: String,
    pub major: u32,
    pub version: String,
    /// Środowisko zainstalowane przez launcher (`runtimes/`).
    pub managed: bool,
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

fn parse_major(version: &str) -> Option<u32> {
    let v = version.strip_prefix("1.").unwrap_or(version);
    let digits: String = v.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// Uruchamia `java -version` i zwraca (major, pełny napis wersji).
pub fn probe(path: &Path) -> Option<JavaInstall> {
    // tylko istniejący plik o nazwie java/javaw; żadnej powłoki – ścieżka jest samym programem
    let stem = path.file_stem()?.to_str()?.to_ascii_lowercase();
    if !matches!(stem.as_str(), "java" | "javaw") || !path.is_file() || path.to_string_lossy().chars().any(|c| c.is_control()) {
        return None;
    }
    let mut cmd = Command::new(path);
    cmd.arg("-version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&out.stderr).into_owned()
        + &String::from_utf8_lossy(&out.stdout);
    let start = text.find('"')? + 1;
    let end = start + text[start..].find('"')?;
    let version = &text[start..end];
    Some(JavaInstall {
        path: path.to_string_lossy().into_owned(),
        major: parse_major(version)?,
        version: version.to_string(),
        managed: false,
    })
}

fn push_children(out: &mut Vec<PathBuf>, dir: &Path) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            out.push(e.path().join("bin").join(exe_name()));
        }
    }
}

fn candidates() -> Vec<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();

    if let Ok(home) = std::env::var("JAVA_HOME") {
        c.push(PathBuf::from(home).join("bin").join(exe_name()));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            c.push(dir.join(exe_name()));
        }
    }

    if cfg!(windows) {
        let vendors = [
            "Java",
            "Eclipse Adoptium",
            "Eclipse Foundation",
            "Microsoft",
            "Zulu",
            "BellSoft",
            "Amazon Corporation",
            "Semeru",
            "AdoptOpenJDK",
        ];
        for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
            if let Some(pf) = std::env::var_os(var) {
                for v in vendors {
                    push_children(&mut c, &Path::new(&pf).join(v));
                }
            }
        }
        if let Some(home) = dirs::home_dir() {
            push_children(&mut c, &home.join(".jdks"));
        }
    } else {
        for d in ["/usr/lib/jvm", "/usr/lib64/jvm", "/usr/java", "/opt/java", "/opt/jdk"] {
            push_children(&mut c, Path::new(d));
        }
        if let Some(home) = dirs::home_dir() {
            push_children(&mut c, &home.join(".jdks"));
            push_children(&mut c, &home.join(".sdkman/candidates/java"));
        }
    }
    c
}

/// Środowiska własne launchera (pierwsze, żeby wygrywały z systemowymi o tej samej wersji).
fn managed() -> Vec<(PathBuf, bool)> {
    crate::runtimes::SUPPORTED
        .iter()
        .filter_map(|m| crate::runtimes::find_java(*m))
        .map(|p| (p, true))
        .collect()
}

pub fn detect() -> Vec<JavaInstall> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let all = managed().into_iter().chain(candidates().into_iter().map(|p| (p, false)));
    for (p, is_managed) in all {
        if !p.is_file() {
            continue;
        }
        let key = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if !seen.insert(key) {
            continue;
        }
        if let Some(mut j) = probe(&p) {
            j.managed = is_managed;
            out.push(j);
        }
    }
    out.sort_by_key(|j| (j.major, !j.managed));
    out
}

/// Wybiera Javę dla wymaganej wersji głównej. Zwraca instalację i ewentualne ostrzeżenie.
pub fn select(required: u32, installs: &[JavaInstall]) -> Option<(JavaInstall, Option<String>)> {
    let find = |m: u32| installs.iter().find(|j| j.major == m).cloned();
    let highest = installs.iter().max_by_key(|j| j.major)?.clone();

    if let Some(j) = find(required) {
        return Some((j, None));
    }
    if required >= 21 {
        // Nowe wersje MC: najwyższa dostępna Java.
        let warn = if highest.major >= required {
            format!(
                "Brak Javy {required}; używam najwyższej dostępnej (Java {}).",
                highest.major
            )
        } else {
            format!(
                "Wymagana Java {required}, a najwyższa dostępna to {} – gra może się nie uruchomić.",
                highest.major
            )
        };
        return Some((highest, Some(warn)));
    }
    // Starsze wersje: preferuj Javę 17.
    if let Some(j) = find(17) {
        let warn = (required < 16).then(|| {
            format!("Ta wersja MC wymaga Javy {required}; używam Javy 17 – starsze wersje mogą nie działać.")
        });
        return Some((j, warn));
    }
    if let Some(j) = installs.iter().filter(|j| j.major >= required).min_by_key(|j| j.major) {
        return Some((j.clone(), None));
    }
    let warn = format!(
        "Wymagana Java {required}, a najwyższa dostępna to {} – gra może się nie uruchomić.",
        highest.major
    );
    Some((highest, Some(warn)))
}

/// Rozstrzyga, której Javy użyć (ręczna ścieżka ma pierwszeństwo).
pub fn resolve(manual: Option<&str>, required: u32) -> Result<(JavaInstall, Vec<String>)> {
    if let Some(p) = manual.map(str::trim).filter(|p| !p.is_empty()) {
        let Some(j) = probe(Path::new(p)) else {
            bail!("Wskazana Java nie działa: {p}");
        };
        let mut warns = vec![];
        if j.major < required {
            warns.push(format!(
                "Wskazana Java {} jest starsza niż wymagana ({required}).",
                j.major
            ));
        }
        return Ok((j, warns));
    }
    let installs = detect();
    match select(required, &installs) {
        Some((j, w)) => Ok((j, w.into_iter().collect())),
        None => bail!("Nie znaleziono żadnej Javy. Zainstaluj JDK/JRE lub wskaż ścieżkę ręcznie."),
    }
}

/// Jak `resolve`, ale gdy nie ma ręcznej ścieżki i brakuje dokładnie wymaganej Javy
/// (8 / 17 / 21), pobiera ją automatycznie jako Eclipse Temurin do `runtimes/`.
pub async fn resolve_auto(
    app: &tauri::AppHandle,
    client: &reqwest::Client,
    manual: Option<&str>,
    required: u32,
) -> Result<(JavaInstall, Vec<String>)> {
    let manual_set = manual.map(str::trim).is_some_and(|p| !p.is_empty());
    if !manual_set && crate::runtimes::SUPPORTED.contains(&required) {
        let have = tauri::async_runtime::spawn_blocking(detect)
            .await
            .map(|l| l.iter().any(|j| j.major == required))
            .unwrap_or(false);
        if !have {
            crate::events::log(app, "launcher", format!("Brak Javy {required} – pobieram Eclipse Temurin {required}…"));
            if let Err(e) = crate::runtimes::install(app, client, required).await {
                crate::events::java_progress(app, required, "error", 0, 0);
                crate::events::log(app, "launcher", format!("⚠ nie udało się pobrać Javy {required}: {e:#}"));
            }
        }
    }
    let manual = manual.map(String::from);
    tauri::async_runtime::spawn_blocking(move || resolve(manual.as_deref(), required))
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?
}
