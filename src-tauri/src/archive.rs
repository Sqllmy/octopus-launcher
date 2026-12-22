//! Podgląd archiwów `.zip` i `.0cto` bez rozpakowywania: lista wpisów, rozmiar po rozpakowaniu, manifest `.0cto`
//! oraz wykrywanie zagrożeń (Zip Slip, ścieżki bezwzględne, dowiązania symboliczne, Zip Bomb).

use std::io::Read;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::Value;

use crate::{octo_pack, paths};

const MAX_ENTRIES: usize = 100_000;
const MAX_TOTAL: u64 = 6 * 1024 * 1024 * 1024;
const MAX_ENTRY: u64 = 1024 * 1024 * 1024;
/// Podejrzany współczynnik kompresji (po rozpakowaniu / w archiwum) dla wpisów większych niż `RATIO_MIN_SIZE`.
const MAX_RATIO: u64 = 200;
const RATIO_MIN_SIZE: u64 = 10 * 1024 * 1024;
const MAX_ARCHIVE: u64 = 8 * 1024 * 1024 * 1024;
const MAX_MANIFEST: u64 = 4 * 1024 * 1024;
/// Ile wpisów zwracamy do wyświetlenia (reszta jest tylko zliczana).
const LIST_LIMIT: usize = 500;

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveEntry {
    pub path: String,
    pub size: u64,
    pub compressed: u64,
    pub is_dir: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveIssue {
    /// "zipSlip" | "absolutePath" | "symlink" | "tooManyEntries" | "tooLarge" | "entryTooLarge" | "zipBomb" | "manifest" | "manifestUnsupported" | "noManifest"
    pub code: &'static str,
    pub path: Option<String>,
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct ManifestInstance {
    pub name: String,
    pub mc_version: String,
    pub loader: String,
    pub files: usize,
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct ManifestSummary {
    pub format_version: u64,
    pub created_at: u64,
    pub launcher_version: String,
    pub includes_worlds: bool,
    pub instances: Vec<ManifestInstance>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveReport {
    pub path: String,
    /// "0cto" | "zip"
    pub kind: &'static str,
    pub archive_size: u64,
    pub entries_total: usize,
    pub entries: Vec<ArchiveEntry>,
    pub uncompressed_total: u64,
    pub manifest: Option<ManifestSummary>,
    pub issues: Vec<ArchiveIssue>,
    /// `true`, gdy nie znaleziono żadnego zagrożenia (ostrzeżenia o manifeście go nie unieważniają).
    pub safe: bool,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExportFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified: u64,
}

/// Klasyfikacja nazwy wpisu archiwum: `None` = bezpieczna ścieżka względna.
pub fn entry_problem(name: &str) -> Option<&'static str> {
    if name.is_empty() || name.contains('\0') {
        return Some("zipSlip");
    }
    let b = name.as_bytes();
    if name.starts_with('/') || name.starts_with('\\') || (b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic()) {
        return Some("absolutePath");
    }
    // separator `\` traktujemy jak `/` – Windows rozpoznałby `..\` jako wyjście z katalogu
    if name.split(['/', '\\']).any(|seg| seg == "..") {
        return Some("zipSlip");
    }
    None
}

fn is_symlink_mode(mode: Option<u32>) -> bool {
    mode.is_some_and(|m| m & 0o170000 == 0o120000)
}

fn summarize(v: &Value) -> ManifestSummary {
    ManifestSummary {
        format_version: v["formatVersion"].as_u64().unwrap_or(0),
        created_at: v["createdAt"].as_u64().unwrap_or(0),
        launcher_version: v["launcher"]["version"].as_str().unwrap_or_default().chars().take(40).collect(),
        includes_worlds: v["includesWorlds"].as_bool().unwrap_or(false),
        instances: v["instances"]
            .as_array()
            .into_iter()
            .flatten()
            .take(100)
            .map(|i| ManifestInstance {
                name: i["name"].as_str().unwrap_or_default().chars().take(80).collect(),
                mc_version: i["mcVersion"].as_str().unwrap_or_default().chars().take(30).collect(),
                loader: i["loader"].as_str().unwrap_or_default().chars().take(20).collect(),
                files: i["files"].as_array().map_or(0, |f| f.len()),
            })
            .collect(),
    }
}

/// Analizuje archiwum, nic nie rozpakowując na dysk.
pub fn inspect(path: &Path) -> Result<ArchiveReport> {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    if ext != "zip" && ext != "0cto" {
        bail!("Obsługiwane są tylko pliki .zip i .0cto");
    }
    let md = path.symlink_metadata().with_context(|| format!("Nie można odczytać {}", path.display()))?;
    if !md.is_file() {
        bail!("To nie jest zwykły plik (dowiązania symboliczne i katalogi są odrzucane)");
    }
    if md.len() > MAX_ARCHIVE {
        bail!("Archiwum jest zbyt duże do podglądu");
    }
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path)?).context("Plik nie jest poprawnym archiwum ZIP")?;
    let mut issues: Vec<ArchiveIssue> = Vec::new();
    let mut push = |code: &'static str, path: Option<String>| {
        if issues.len() < 50 && !issues.iter().any(|i| i.code == code && i.path == path) {
            issues.push(ArchiveIssue { code, path });
        }
    };
    let total_entries = zip.len();
    if total_entries > MAX_ENTRIES {
        push("tooManyEntries", None);
    }
    let (mut entries, mut uncompressed, mut compressed_total) = (Vec::new(), 0u64, 0u64);
    for i in 0..total_entries.min(MAX_ENTRIES) {
        let f = zip.by_index_raw(i)?; // bez dekompresji
        let name = f.name().map(|n| n.into_owned()).unwrap_or_default();
        let (size, comp) = (f.size(), f.compressed_size());
        if let Some(code) = entry_problem(&name) {
            push(code, Some(name.chars().take(160).collect()));
        }
        if is_symlink_mode(f.unix_mode()) {
            push("symlink", Some(name.chars().take(160).collect()));
        }
        if size > MAX_ENTRY {
            push("entryTooLarge", Some(name.chars().take(160).collect()));
        }
        if size > RATIO_MIN_SIZE && size / comp.max(1) > MAX_RATIO {
            push("zipBomb", Some(name.chars().take(160).collect()));
        }
        uncompressed = uncompressed.saturating_add(size);
        compressed_total = compressed_total.saturating_add(comp);
        if entries.len() < LIST_LIMIT {
            entries.push(ArchiveEntry { path: name.chars().take(240).collect(), size, compressed: comp, is_dir: f.is_dir() });
        }
    }
    if uncompressed > MAX_TOTAL {
        push("tooLarge", None);
    }
    if uncompressed > RATIO_MIN_SIZE && uncompressed / compressed_total.max(1) > MAX_RATIO {
        push("zipBomb", None);
    }
    let mut manifest = None;
    match zip.by_name("manifest.json") {
        Ok(mf) if mf.size() <= MAX_MANIFEST => {
            let mut buf = Vec::new();
            mf.take(MAX_MANIFEST).read_to_end(&mut buf)?;
            match serde_json::from_slice::<Value>(&buf) {
                Ok(v) if v["format"].as_str() == Some(octo_pack::FORMAT) => {
                    let m = summarize(&v);
                    if m.format_version > octo_pack::FORMAT_VERSION as u64 {
                        push("manifestUnsupported", None);
                    }
                    manifest = Some(m);
                }
                _ => push("manifest", None),
            }
        }
        Ok(_) => push("manifest", None),
        Err(_) => {
            if ext == "0cto" {
                push("noManifest", None);
            }
        }
    }
    let safe = !issues.iter().any(|i| !matches!(i.code, "manifest" | "manifestUnsupported" | "noManifest"));
    Ok(ArchiveReport {
        path: path.to_string_lossy().into_owned(),
        kind: if ext == "0cto" { "0cto" } else { "zip" },
        archive_size: md.len(),
        entries_total: total_entries,
        entries,
        uncompressed_total: uncompressed,
        manifest,
        issues,
        safe,
    })
}

/// Pliki `.0cto` z `<dane>/exports/` (najnowsze pierwsze).
pub fn list_exports() -> Vec<ExportFile> {
    let mut v: Vec<ExportFile> = std::fs::read_dir(paths::exports_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let md = e.path().symlink_metadata().ok()?;
            let name = e.file_name().to_string_lossy().into_owned();
            (md.is_file() && name.to_ascii_lowercase().ends_with(".0cto")).then(|| ExportFile {
                path: e.path().to_string_lossy().into_owned(),
                name,
                size: md.len(),
                modified: md.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()),
            })
        })
        .collect();
    v.sort_by_key(|f| std::cmp::Reverse(f.modified));
    v.truncate(50);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn tmp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("octo-arc-{}-{name}", std::process::id()))
    }

    fn build(path: &Path, files: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (n, d) in files {
            z.start_file(*n, SimpleFileOptions::default()).unwrap();
            z.write_all(d).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn entry_names_are_classified() {
        assert_eq!(entry_problem("mods/a.jar"), None);
        assert_eq!(entry_problem("../evil"), Some("zipSlip"));
        assert_eq!(entry_problem("a/../../b"), Some("zipSlip"));
        assert_eq!(entry_problem("a\\..\\b"), Some("zipSlip"));
        assert_eq!(entry_problem("/etc/passwd"), Some("absolutePath"));
        assert_eq!(entry_problem("\\windows\\x"), Some("absolutePath"));
        assert_eq!(entry_problem("C:\\x"), Some("absolutePath"));
        assert_eq!(entry_problem("a..b/c"), None);
    }

    #[test]
    fn inspects_clean_0cto_with_manifest() {
        let p = tmp("ok.0cto");
        let manifest = br#"{"format":"0cto","formatVersion":1,"createdAt":5,"launcher":{"version":"0.1.2"},"includesWorlds":false,"instances":[{"name":"A","mcVersion":"1.21","loader":"fabric","files":[{}]}]}"#;
        build(&p, &[("manifest.json", manifest), ("instances/i0/mods/a.jar", b"jar")]);
        let r = inspect(&p).unwrap();
        assert!(r.safe && r.issues.is_empty());
        assert_eq!(r.kind, "0cto");
        assert_eq!(r.entries_total, 2);
        let m = r.manifest.unwrap();
        assert_eq!((m.format_version, m.instances[0].name.as_str(), m.instances[0].files), (1, "A", 1));
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn flags_zip_slip_and_missing_manifest() {
        let p = tmp("slip.0cto");
        build(&p, &[("../evil.txt", b"x"), ("/abs.txt", b"x")]);
        let r = inspect(&p).unwrap();
        assert!(!r.safe);
        let codes: Vec<_> = r.issues.iter().map(|i| i.code).collect();
        assert!(codes.contains(&"zipSlip") && codes.contains(&"absolutePath") && codes.contains(&"noManifest"));
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn rejects_wrong_extension_and_non_zip() {
        let p = tmp("x.txt");
        std::fs::write(&p, b"x").unwrap();
        assert!(inspect(&p).is_err());
        let z = tmp("fake.zip");
        std::fs::write(&z, b"not a zip").unwrap();
        assert!(inspect(&z).is_err());
        let _ = (std::fs::remove_file(p), std::fs::remove_file(z));
    }

    #[test]
    fn detects_zip_bomb_by_ratio() {
        let p = tmp("bomb.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        z.start_file("zeros.bin", SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
        let chunk = vec![0u8; 1024 * 1024];
        for _ in 0..40 {
            z.write_all(&chunk).unwrap();
        }
        z.finish().unwrap();
        let r = inspect(&p).unwrap();
        assert!(!r.safe && r.issues.iter().any(|i| i.code == "zipBomb"));
        let _ = std::fs::remove_file(p);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_path_is_refused() {
        let real = tmp("real.zip");
        build(&real, &[("a.txt", b"x")]);
        let link = tmp("link.zip");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(inspect(&link).is_err());
        let _ = (std::fs::remove_file(real), std::fs::remove_file(link));
    }
}
