//! Zrzuty ekranu oraz logi / raporty awarii profili (`instances/<id>/{screenshots,logs,crash-reports}`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;

use crate::{instances, paths};

const IMG_EXT: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
/// Maksymalny rozmiar zwracanego logu (po dekompresji); dłuższe logi są ucinane od początku.
const MAX_LOG_BYTES: usize = 24 * 1024 * 1024;
const MCLOGS_MAX: usize = 10_000_000;

fn secs(t: std::io::Result<std::time::SystemTime>) -> u64 {
    t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

/// Kanonizuje ścieżkę i wymaga, by leżała w `instances/<id>/<jeden z podkatalogów>/` (ochrona przed `..` i symlinkami).
fn resolve(path: &str, subdirs: &[&str]) -> Result<PathBuf> {
    let root = paths::instances_dir().canonicalize().context("brak katalogu profili")?;
    let p = Path::new(path).canonicalize().map_err(|_| anyhow!("Plik nie istnieje"))?;
    let rel = p.strip_prefix(&root).map_err(|_| anyhow!("Ścieżka poza katalogiem profili"))?;
    let parts: Vec<_> = rel.components().collect();
    let ok = parts.len() == 3 && subdirs.iter().any(|s| parts[1].as_os_str() == *s);
    if !ok || !p.is_file() {
        bail!("Niedozwolona ścieżka");
    }
    Ok(p)
}

fn targets(instance_id: Option<&str>) -> Result<Vec<(String, String, PathBuf)>> {
    Ok(match instance_id {
        Some(id) => {
            let i = instances::get(id)?;
            vec![(i.id.clone(), i.name.clone(), instances::dir(&i.id)?)]
        }
        None => instances::list().into_iter().filter_map(|i| instances::dir(&i.id).ok().map(|d| (i.id, i.name, d))).collect(),
    })
}

// ---------- zrzuty ekranu ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screenshot {
    pub id: String,
    pub filename: String,
    pub file_path: String,
    pub instance_id: String,
    pub instance_name: String,
    pub size_bytes: u64,
    pub created_at: u64,
    pub width: u32,
    pub height: u32,
}

pub fn list_screenshots(instance_id: Option<&str>) -> Result<Vec<Screenshot>> {
    let mut out = vec![];
    for (iid, iname, dir) in targets(instance_id)? {
        for e in std::fs::read_dir(dir.join("screenshots")).into_iter().flatten().flatten() {
            let p = e.path();
            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
            let Ok(md) = e.metadata() else { continue };
            if !md.is_file() || !IMG_EXT.contains(&ext.as_str()) {
                continue;
            }
            let (width, height) = imagesize::size(&p).map(|s| (s.width as u32, s.height as u32)).unwrap_or((0, 0));
            let filename = e.file_name().to_string_lossy().into_owned();
            out.push(Screenshot {
                id: format!("{iid}/{filename}"),
                filename,
                file_path: p.to_string_lossy().into_owned(),
                instance_id: iid.clone(),
                instance_name: iname.clone(),
                size_bytes: md.len(),
                created_at: secs(md.created().or_else(|_| md.modified())),
                width,
                height,
            });
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.filename.cmp(&a.filename)));
    Ok(out)
}

pub fn delete_screenshot(path: &str) -> Result<()> {
    let p = resolve(path, &["screenshots"])?;
    std::fs::remove_file(p)?;
    Ok(())
}

/// Bezpieczna nazwa pliku: bez separatorów i znaków specjalnych, rozszerzenie zostaje z oryginału.
pub fn sanitize_name(new_name: &str, ext: &str) -> Result<String> {
    let stem = new_name.trim().trim_end_matches(&format!(".{ext}")[..]).trim();
    let stem: String = stem.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0') && !c.is_control()).collect();
    let stem = stem.trim().trim_matches('.').to_string();
    if stem.is_empty() || stem.len() > 120 {
        bail!("Niepoprawna nazwa pliku");
    }
    Ok(format!("{stem}.{ext}"))
}

pub fn rename_screenshot(path: &str, new_name: &str) -> Result<String> {
    let p = resolve(path, &["screenshots"])?;
    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("png").to_string();
    let name = sanitize_name(new_name, &ext)?;
    let target = p.with_file_name(&name);
    if target == p {
        return Ok(p.to_string_lossy().into_owned());
    }
    if target.exists() {
        bail!("Plik o takiej nazwie już istnieje");
    }
    std::fs::rename(&p, &target)?;
    Ok(target.to_string_lossy().into_owned())
}

pub fn copy_to_clipboard(path: &str) -> Result<()> {
    use std::sync::{Mutex, OnceLock};
    static CB: OnceLock<Mutex<Option<arboard::Clipboard>>> = OnceLock::new();
    let p = resolve(path, &["screenshots"])?;
    let img = image::open(&p).context("Nie udało się odczytać obrazu")?.to_rgba8();
    let data = arboard::ImageData { width: img.width() as usize, height: img.height() as usize, bytes: std::borrow::Cow::Owned(img.into_raw()) };
    // schowek musi żyć dalej (X11 / Wayland), dlatego trzymamy instancję globalnie
    let mut guard = CB.get_or_init(|| Mutex::new(None)).lock().map_err(|_| anyhow!("Schowek niedostępny"))?;
    if guard.is_none() {
        *guard = Some(arboard::Clipboard::new().map_err(|e| anyhow!("Schowek niedostępny: {e}"))?);
    }
    guard.as_mut().unwrap().set_image(data).map_err(|e| anyhow!("Nie udało się skopiować: {e}"))
}

/// Otwiera folder pliku (zaznaczając plik tam, gdzie system to umożliwia).
pub fn reveal(path: &str) -> Result<()> {
    let p = resolve(path, &["screenshots", "logs", "crash-reports"])?;
    let mut cmd;
    if cfg!(windows) {
        cmd = std::process::Command::new("explorer");
        cmd.arg(format!("/select,{}", p.display()));
    } else if cfg!(target_os = "macos") {
        cmd = std::process::Command::new("open");
        cmd.arg("-R").arg(&p);
    } else {
        cmd = std::process::Command::new("xdg-open");
        cmd.arg(p.parent().unwrap_or(&p));
    }
    cmd.spawn().context("nie udało się otworzyć")?;
    Ok(())
}

// ---------- logi i raporty awarii ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFile {
    pub file_path: String,
    pub filename: String,
    /// "crash" | "latest" | "archive"
    pub category: String,
    pub instance_id: String,
    pub instance_name: String,
    pub size_bytes: u64,
    pub modified_at: u64,
}

pub fn list_logs(instance_id: Option<&str>) -> Result<Vec<LogFile>> {
    let mut out = vec![];
    for (iid, iname, dir) in targets(instance_id)? {
        for (sub, crash) in [("logs", false), ("crash-reports", true)] {
            for e in std::fs::read_dir(dir.join(sub)).into_iter().flatten().flatten() {
                let Ok(md) = e.metadata() else { continue };
                let filename = e.file_name().to_string_lossy().into_owned();
                let lower = filename.to_ascii_lowercase();
                let category = if crash {
                    if !(lower.starts_with("crash-") && lower.ends_with(".txt")) && !lower.ends_with(".txt") {
                        continue;
                    }
                    "crash"
                } else if lower == "latest.log" || lower == "debug.log" {
                    "latest"
                } else if lower.ends_with(".log.gz") || lower.ends_with(".log") {
                    "archive"
                } else {
                    continue;
                };
                if !md.is_file() {
                    continue;
                }
                out.push(LogFile {
                    file_path: e.path().to_string_lossy().into_owned(),
                    filename,
                    category: category.into(),
                    instance_id: iid.clone(),
                    instance_name: iname.clone(),
                    size_bytes: md.len(),
                    modified_at: secs(md.modified()),
                });
            }
        }
    }
    out.sort_by(|a, b| b.modified_at.cmp(&a.modified_at).then_with(|| a.filename.cmp(&b.filename)));
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogContent {
    pub content: String,
    pub truncated: bool,
    pub suspected_mods: Vec<String>,
}

/// Wyciąga podejrzane mody z raportu awarii (`Suspected Mods:`, `Mod File:`).
pub fn suspected_mods(report: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut push = |s: String| {
        let s = s.trim().to_string();
        if !s.is_empty() && !s.eq_ignore_ascii_case("none") && !out.contains(&s) {
            out.push(s);
        }
    };
    let mut in_section = false;
    let mut base = 0usize;
    for line in report.lines() {
        let t = line.trim();
        let indent = line.len() - line.trim_start().len();
        if in_section {
            if t.is_empty() || indent <= base {
                in_section = false;
            } else {
                push(t.to_string());
                continue;
            }
        }
        if let Some(rest) = t.strip_prefix("Suspected Mods:") {
            let rest = rest.trim();
            if rest.is_empty() {
                in_section = true;
                base = indent;
            } else {
                push(rest.to_string());
            }
        } else if let Some(rest) = t.strip_prefix("Mod File:") {
            let f = rest.trim().rsplit(['/', '\\']).next().unwrap_or("").to_string();
            push(f);
        }
    }
    out
}

pub fn read_log(path: &str) -> Result<LogContent> {
    let p = resolve(path, &["logs", "crash-reports"])?;
    let gz = p.extension().and_then(|x| x.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("gz"));
    let file = std::fs::File::open(&p)?;
    let mut buf = Vec::new();
    // czytamy z limitem (ochrona przed „bombą” gzip); nadmiar uciętych logów odrzucamy od początku
    let limit = (MAX_LOG_BYTES * 2) as u64;
    if gz {
        flate2::read::GzDecoder::new(file).take(limit).read_to_end(&mut buf)?;
    } else {
        file.take(limit).read_to_end(&mut buf)?;
    }
    let mut truncated = false;
    if buf.len() > MAX_LOG_BYTES {
        buf.drain(..buf.len() - MAX_LOG_BYTES);
        truncated = true;
    }
    let content = String::from_utf8_lossy(&buf).into_owned();
    let is_crash = p.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "crash-reports");
    let suspected_mods = if is_crash { suspected_mods(&content) } else { vec![] };
    Ok(LogContent { content, truncated, suspected_mods })
}

#[derive(Serialize)]
pub struct Uploaded {
    pub url: String,
    pub raw: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub content: String,
    pub redactions: usize,
}

/// Wersja logu, która faktycznie zostanie wysłana (ścieżki, nazwa użytkownika i tokeny zamaskowane).
pub fn preview_share(content: &str) -> Preview {
    // dodatkowo UUID, adresy IP i e-maile (tak jak w podsumowaniu zgłoszenia); operacja jest idempotentna
    let r = crate::redact::redact(content);
    Preview { content: crate::log_analyzer::sanitize(&r.text), redactions: r.count }
}

pub async fn upload_mclogs(client: &reqwest::Client, content: &str) -> Result<Uploaded> {
    if content.trim().is_empty() {
        bail!("Log jest pusty");
    }
    let content = &crate::log_analyzer::sanitize(&crate::redact::redact(content).text);
    // mclo.gs ma limit 10 MB – wysyłamy końcówkę logu
    let mut start = content.len().saturating_sub(MCLOGS_MAX);
    while !content.is_char_boundary(start) {
        start += 1;
    }
    let resp = client.post("https://api.mclo.gs/1/log").form(&[("content", &content[start..])]).timeout(std::time::Duration::from_secs(30)).send().await?;
    let v: serde_json::Value = resp.json().await?;
    if v["success"].as_bool() != Some(true) {
        bail!("mclo.gs: {}", v["error"].as_str().unwrap_or("nieznany błąd"));
    }
    Ok(Uploaded { url: v["url"].as_str().unwrap_or_default().into(), raw: v["raw"].as_str().unwrap_or_default().into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_names() {
        assert_eq!(sanitize_name("  ../moje:zdjęcie.png ", "png").unwrap(), "mojezdjęcie.png");
        assert_eq!(sanitize_name("a/b\\c", "png").unwrap(), "abc.png");
        assert!(sanitize_name("...", "png").is_err());
        assert!(sanitize_name("   ", "png").is_err());
    }

    #[test]
    fn finds_suspected_mods() {
        let r = "-- System Details --\nDetails:\n\tSuspected Mods: \n\t\tSodium (sodium), Version: 0.5.3\n\t\tIris (iris)\n\tOther: x\n\nMod File: /home/u/mods/foo-1.0.jar\nSuspected Mods: None\n";
        let m = suspected_mods(r);
        assert_eq!(m, vec!["Sodium (sodium), Version: 0.5.3", "Iris (iris)", "foo-1.0.jar"]);
    }

    #[test]
    fn rejects_paths_outside_instances() {
        assert!(resolve("/etc/passwd", &["logs"]).is_err());
        assert!(resolve("../../etc/passwd", &["logs"]).is_err());
    }
}
