//! Paczki serwerowe z OctoHub: wykrywanie (CurseForge `serverPackFileId`, plik serwerowy w wersji Modrinth,
//! instalator serwera FTB) i bezpieczne pobieranie do `<dane>/exports/server-packs/`.
//! Adres pobierania zawsze wyznaczamy po stronie backendu na podstawie identyfikatorów – nigdy z danych frontendu.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::Value;
use sha1::{Digest, Sha1};
use tauri::AppHandle;
use tokio::io::AsyncWriteExt;

use crate::events::progress;
use crate::mods::{cf_get, mr_get};
use crate::paths;

/// Górny limit rozmiaru paczki serwerowej.
const MAX_SIZE: u64 = 4 * 1024 * 1024 * 1024;

/// Informacja o dostępnej paczce serwerowej przy wersji projektu (bez adresów – te powstają przy pobieraniu).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ServerPackInfo {
    /// "file" – osobny plik paczki; "installer" – instalator serwera (FTB).
    pub kind: &'static str,
    pub filename: Option<String>,
    pub size: Option<u64>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ServerPackResult {
    pub path: String,
    pub filename: String,
    pub size: u64,
}

struct Resolved {
    url: String,
    filename: String,
    sha1: Option<String>,
    size: Option<u64>,
}

pub fn dir() -> PathBuf {
    paths::exports_dir().join("server-packs")
}

fn ftb_os() -> Option<&'static str> {
    if cfg!(windows) {
        Some("windows")
    } else if cfg!(target_os = "linux") {
        Some("linux")
    } else {
        None // FTB nie publikuje instalatora serwera dla macOS
    }
}

/// CurseForge: identyfikator pliku paczki serwerowej z obiektu pliku (`serverPackFileId`).
pub fn cf_server_pack_id(file: &Value) -> Option<u64> {
    file["serverPackFileId"].as_u64().filter(|id| *id > 0)
}

/// Modrinth: dodatkowy (nie główny) plik wersji o nazwie wskazującej na serwer i rozszerzeniu archiwum.
pub fn mr_server_file(files: &Value) -> Option<&Value> {
    files.as_array()?.iter().find(|f| {
        let name = f["filename"].as_str().unwrap_or_default().to_ascii_lowercase();
        f["primary"].as_bool() != Some(true) && name.contains("server") && (name.ends_with(".zip") || name.ends_with(".mrpack"))
    })
}

pub fn cf_info(file: &Value) -> Option<ServerPackInfo> {
    cf_server_pack_id(file).map(|_| ServerPackInfo { kind: "file", filename: None, size: None })
}

pub fn mr_info(files: &Value) -> Option<ServerPackInfo> {
    mr_server_file(files).map(|f| ServerPackInfo { kind: "file", filename: f["filename"].as_str().map(String::from), size: f["size"].as_u64() })
}

pub fn ftb_info() -> Option<ServerPackInfo> {
    ftb_os().map(|_| ServerPackInfo { kind: "installer", filename: None, size: None })
}

/// Nazwa pliku bez ścieżki i znaków sterujących; odrzuca puste i `..`.
pub fn safe_name(name: &str) -> Result<String> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    if base.is_empty() || base == "." || base == ".." || base.chars().any(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        bail!("Niepoprawna nazwa pliku paczki serwerowej");
    }
    let lower = base.to_ascii_lowercase();
    if lower.ends_with(".part") {
        bail!("Niepoprawna nazwa pliku paczki serwerowej");
    }
    Ok(base.chars().take(120).collect())
}

fn digits(s: &str, what: &str) -> Result<()> {
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()) {
        bail!("Niepoprawny identyfikator ({what})");
    }
    Ok(())
}

fn cf_sha1(file: &Value) -> Option<String> {
    file["hashes"].as_array()?.iter().find(|h| h["algo"].as_u64() == Some(1))?["value"].as_str().map(String::from)
}

async fn resolve(client: &reqwest::Client, source: &str, project: &str, version: &str) -> Result<Resolved> {
    match source {
        "curseforge" => {
            digits(project, "projekt")?;
            digits(version, "wersja")?;
            let f = cf_get(client, &format!("/mods/{project}/files/{version}"), &[]).await?;
            let sid = cf_server_pack_id(&f["data"]).ok_or_else(|| anyhow!("Ta wersja nie ma paczki serwerowej"))?;
            let sf = cf_get(client, &format!("/mods/{project}/files/{sid}"), &[]).await?;
            let d = &sf["data"];
            let url = match d["downloadUrl"].as_str().filter(|u| !u.is_empty()) {
                Some(u) => u.to_string(),
                None => cf_get(client, &format!("/mods/{project}/files/{sid}/download-url"), &[]).await?["data"]
                    .as_str()
                    .filter(|u| !u.is_empty())
                    .map(String::from)
                    .ok_or_else(|| anyhow!("Autor zablokował pobieranie przez API – pobierz paczkę serwerową ze strony CurseForge"))?,
            };
            Ok(Resolved { url, filename: safe_name(d["fileName"].as_str().unwrap_or_default())?, sha1: cf_sha1(d), size: d["fileLength"].as_u64() })
        }
        "modrinth" => {
            if version.is_empty() || !version.chars().all(|c| c.is_ascii_alphanumeric()) {
                bail!("Niepoprawny identyfikator wersji");
            }
            let v = mr_get(client, &format!("/version/{version}"), &[]).await?;
            let f = mr_server_file(&v["files"]).ok_or_else(|| anyhow!("Ta wersja nie ma paczki serwerowej"))?;
            let url = f["url"].as_str().ok_or_else(|| anyhow!("Brak adresu pliku"))?.to_string();
            crate::net::check_mrpack_url(&url)?;
            Ok(Resolved { url, filename: safe_name(f["filename"].as_str().unwrap_or_default())?, sha1: f["hashes"]["sha1"].as_str().map(String::from), size: f["size"].as_u64() })
        }
        "ftb" => {
            digits(project, "paczka")?;
            digits(version, "wersja")?;
            let os = ftb_os().ok_or_else(|| anyhow!("FTB nie udostępnia instalatora serwera dla tego systemu"))?;
            let ext = if os == "windows" { ".exe" } else { "" };
            Ok(Resolved { url: format!("{}/modpack/{project}/{version}/server/{os}", crate::ftb::API), filename: format!("ftb-{project}-{version}-server-installer{ext}"), sha1: None, size: None })
        }
        _ => bail!("Źródło „{source}” nie udostępnia paczek serwerowych"),
    }
}

/// Pobiera plik do `.part` z postępem, weryfikuje rozmiar i SHA-1 (jeśli API je podało), po czym podmienia plik docelowy.
async fn fetch(app: &AppHandle, client: &reqwest::Client, r: &Resolved, dest: &Path) -> Result<u64> {
    crate::net::check_url(&r.url)?;
    let mut resp = client.get(&r.url).send().await?.error_for_status().context("pobieranie paczki serwerowej")?;
    let total = resp.content_length().or(r.size).unwrap_or(0);
    if total > MAX_SIZE || r.size.is_some_and(|s| s > MAX_SIZE) {
        bail!("Paczka serwerowa jest większa niż dozwolone {} GB", MAX_SIZE / 1024 / 1024 / 1024);
    }
    if total > 0 {
        crate::fsutil::ensure_free_space(dest, total)?;
    }
    if let Ok(md) = tokio::fs::symlink_metadata(dest).await {
        if md.file_type().is_symlink() || md.is_dir() {
            bail!("Odmowa nadpisania: {}", dest.display());
        }
    }
    let mut name = dest.file_name().ok_or_else(|| anyhow!("pusta nazwa"))?.to_os_string();
    name.push(".part");
    let tmp = dest.with_file_name(name);
    let _ = tokio::fs::remove_file(&tmp).await;
    let res: Result<u64> = async {
        let mut file = tokio::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).await?;
        let mut hasher = Sha1::new();
        let (mut done, mut last) = (0u64, Instant::now());
        progress(app, "paczka serwerowa", 0, 1, 0, total);
        while let Some(chunk) = resp.chunk().await? {
            done += chunk.len() as u64;
            if done > MAX_SIZE {
                bail!("Paczka serwerowa przekracza dozwolony rozmiar");
            }
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
            if last.elapsed() >= Duration::from_millis(120) {
                progress(app, "paczka serwerowa", 0, 1, done, total.max(done));
                last = Instant::now();
            }
        }
        file.flush().await?;
        file.sync_all().await?;
        verify(done, &hex::encode(hasher.finalize()), r.size, r.sha1.as_deref())?;
        progress(app, "paczka serwerowa", 1, 1, done, done);
        Ok(done)
    }
    .await;
    match res {
        Ok(n) => {
            tokio::fs::rename(&tmp, dest).await?;
            Ok(n)
        }
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            Err(e)
        }
    }
}

/// Weryfikacja po pobraniu: rozmiar i SHA-1 (gdy źródło je podaje).
fn verify(got_size: u64, got_sha1: &str, want_size: Option<u64>, want_sha1: Option<&str>) -> Result<()> {
    if got_size == 0 {
        bail!("Pobrany plik jest pusty");
    }
    if let Some(s) = want_size.filter(|s| *s > 0) {
        if s != got_size {
            bail!("Zły rozmiar pliku (oczekiwano {s} B, pobrano {got_size} B)");
        }
    }
    if let Some(h) = want_sha1 {
        if !got_sha1.eq_ignore_ascii_case(h) {
            bail!("Zła suma SHA-1 (oczekiwano {h}, jest {got_sha1})");
        }
    }
    Ok(())
}

pub async fn download(app: &AppHandle, client: &reqwest::Client, source: &str, project: &str, version: &str) -> Result<ServerPackResult> {
    let r = resolve(client, source, project, version).await?;
    let d = dir();
    tokio::fs::create_dir_all(&d).await?;
    let dest = d.join(&r.filename);
    let size = fetch(app, client, &r, &dest).await?;
    Ok(ServerPackResult { path: dest.to_string_lossy().into_owned(), filename: r.filename, size })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detects_curseforge_server_pack() {
        assert_eq!(cf_server_pack_id(&json!({"serverPackFileId": 123})), Some(123));
        assert_eq!(cf_server_pack_id(&json!({"serverPackFileId": null})), None);
        assert_eq!(cf_server_pack_id(&json!({"serverPackFileId": 0})), None);
        assert_eq!(cf_server_pack_id(&json!({})), None);
        assert!(cf_info(&json!({"serverPackFileId": 5})).is_some());
    }

    #[test]
    fn detects_modrinth_server_file_only_when_additional() {
        let files = json!([
            {"filename": "Pack-1.0.mrpack", "primary": true},
            {"filename": "Pack-1.0-server.zip", "primary": false, "size": 10}
        ]);
        assert_eq!(mr_info(&files).unwrap().filename.as_deref(), Some("Pack-1.0-server.zip"));
        assert!(mr_info(&json!([{"filename": "Pack-server.zip", "primary": true}])).is_none());
        assert!(mr_info(&json!([{"filename": "Pack.mrpack", "primary": true}, {"filename": "sources.jar", "primary": false}])).is_none());
    }

    #[test]
    fn filenames_are_sanitized() {
        assert_eq!(safe_name("../../etc/Server Pack.zip").unwrap(), "Server Pack.zip");
        assert!(safe_name("..").is_err());
        assert!(safe_name("").is_err());
        assert!(safe_name("x.zip.part").is_err());
        assert!(safe_name("a:b.zip").is_err());
    }

    #[test]
    fn verification_checks_size_and_hash() {
        assert!(verify(10, "abc", Some(10), Some("ABC")).is_ok());
        assert!(verify(10, "abc", Some(11), None).is_err());
        assert!(verify(10, "abc", None, Some("def")).is_err());
        assert!(verify(0, "", None, None).is_err());
        assert!(verify(5, "x", None, None).is_ok());
    }
}
