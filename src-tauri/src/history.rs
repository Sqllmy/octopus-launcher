//! Profil gracza: rozwiązywanie skina przez oficjalne API Mojang (z cache na dysku)
//! oraz lokalna historia nicków i skinów zapisywana przy logowaniu.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::{fsutil, paths, skins};

const SESSION_URL: &str = "https://sessionserver.mojang.com/session/minecraft/profile/";
const FRESH_SECS: u64 = 10 * 60;
const MAX_ENTRIES: usize = 30;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn dir() -> PathBuf {
    paths::root().join("history")
}

/// UUID w postaci bez myślników (walidacja chroni przed wyjściem poza katalog historii).
fn plain_uuid(uuid: &str) -> Result<String> {
    let p: String = uuid.chars().filter(|c| *c != '-').collect();
    if p.len() != 32 || !p.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("Niepoprawny UUID");
    }
    Ok(p.to_ascii_lowercase())
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct NameEntry {
    pub name: String,
    pub seen: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct SkinEntry {
    pub hash: String,
    pub url: String,
    pub variant: String,
    pub seen: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct Stored {
    names: Vec<NameEntry>,
    skins: Vec<SkinEntry>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SkinView {
    pub hash: String,
    pub variant: String,
    pub seen: u64,
    pub data_url: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct History {
    pub names: Vec<NameEntry>,
    pub skins: Vec<SkinView>,
}

fn png_path(hash: &str) -> PathBuf {
    dir().join("skins").join(format!("{hash}.png"))
}

fn data_url(hash: &str) -> Option<String> {
    let b = std::fs::read(png_path(hash)).ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(b)))
}

fn load(uuid: &str) -> Stored {
    std::fs::read(dir().join(format!("{uuid}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save(uuid: &str, s: &Stored) -> Result<()> {
    fsutil::create_private_dir(&dir().join("skins"))?;
    fsutil::write_atomic(&dir().join(format!("{uuid}.json")), serde_json::to_vec_pretty(s)?)
}

/// Pobiera PNG skina z serwerów tekstur Mojang (tylko https, limit 1 MB, walidacja nagłówka).
async fn fetch_png(http: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let url = url.replacen("http://", "https://", 1);
    if !url.starts_with("https://textures.minecraft.net/") {
        bail!("Niedozwolony adres skina");
    }
    let mut resp = http.get(&url).send().await?.error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(c) = resp.chunk().await? {
        bytes.extend_from_slice(&c);
        if bytes.len() > 1024 * 1024 {
            bail!("Plik skina jest zbyt duży");
        }
    }
    skins::validate_png(&bytes)?;
    Ok(bytes)
}

fn store_png(bytes: &[u8]) -> Result<String> {
    let hash = hex::encode(Sha1::digest(bytes));
    let p = png_path(&hash);
    if !p.is_file() {
        fsutil::create_private_dir(&dir().join("skins"))?;
        fsutil::write_atomic(&p, bytes)?;
    }
    Ok(hash)
}

/// Zapisuje nick i (jeśli się zmienił) skin w historii konta. Błędy sieci nie przerywają logowania.
pub async fn record(http: &reqwest::Client, uuid: &str, name: &str, skin_url: Option<&str>, variant: Option<&str>) -> Result<()> {
    let id = plain_uuid(uuid)?;
    let mut s = load(&id);
    let t = now();
    if s.names.last().map(|n| n.name.as_str()) != Some(name) {
        s.names.push(NameEntry { name: name.to_string(), seen: t });
    }
    if let Some(url) = skin_url {
        let known = s.skins.iter().any(|e| e.url == url && png_path(&e.hash).is_file());
        if !known {
            let bytes = fetch_png(http, url).await?;
            let hash = store_png(&bytes)?;
            if s.skins.last().map(|e| e.hash.as_str()) != Some(hash.as_str()) {
                s.skins.push(SkinEntry { hash, url: url.to_string(), variant: variant.unwrap_or("classic").to_string(), seen: t });
            }
        }
    }
    let drop = s.names.len().saturating_sub(MAX_ENTRIES);
    s.names.drain(..drop);
    let drop = s.skins.len().saturating_sub(MAX_ENTRIES);
    s.skins.drain(..drop);
    save(&id, &s)
}

/// Historia z podglądami skinów, od najnowszych.
pub fn history(uuid: &str) -> Result<History> {
    let s = load(&plain_uuid(uuid)?);
    Ok(History {
        names: s.names.into_iter().rev().collect(),
        skins: s.skins.into_iter().rev().map(|e| SkinView { data_url: data_url(&e.hash), hash: e.hash, variant: e.variant, seen: e.seen }).collect(),
    })
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Current {
    fetched_at: u64,
    hash: String,
    variant: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinTex {
    pub data_url: String,
    pub variant: String,
    /// true, gdy użyto kopii z dysku zamiast świeżej odpowiedzi Mojang.
    pub cached: bool,
}

fn current_path(id: &str) -> PathBuf {
    dir().join(format!("{id}.current.json"))
}

fn cached(id: &str) -> Option<(Current, SkinTex)> {
    let cur: Current = serde_json::from_slice(&std::fs::read(current_path(id)).ok()?).ok()?;
    let data_url = data_url(&cur.hash)?;
    let tex = SkinTex { data_url, variant: cur.variant.clone(), cached: true };
    Some((cur, tex))
}

async fn fetch_current(http: &reqwest::Client, id: &str) -> Result<SkinTex> {
    let v: Value = http.get(format!("{SESSION_URL}{id}")).send().await?.error_for_status()?.json().await?;
    let tex = v["properties"]
        .as_array()
        .and_then(|a| a.iter().find(|p| p["name"].as_str() == Some("textures")))
        .and_then(|p| p["value"].as_str())
        .ok_or_else(|| anyhow!("Brak tekstur w profilu"))?;
    let tex: Value = serde_json::from_slice(&STANDARD.decode(tex)?)?;
    let skin = &tex["textures"]["SKIN"];
    let url = skin["url"].as_str().ok_or_else(|| anyhow!("Profil nie ma skina"))?;
    let variant = if skin["metadata"]["model"].as_str() == Some("slim") { "slim" } else { "classic" };
    let bytes = fetch_png(http, url).await?;
    let hash = store_png(&bytes)?;
    fsutil::write_atomic(&current_path(id), serde_json::to_vec(&Current { fetched_at: now(), hash: hash.clone(), variant: variant.into() })?)?;
    Ok(SkinTex { data_url: format!("data:image/png;base64,{}", STANDARD.encode(&bytes)), variant: variant.into(), cached: false })
}

/// Skin gracza wg oficjalnego API sesji Mojang. Świeża kopia z dysku (10 min) oszczędza limity API;
/// przy błędzie sieci zwracana jest ostatnia znana kopia.
pub async fn skin_for(http: &reqwest::Client, uuid: &str, force: bool) -> Result<Option<SkinTex>> {
    let id = plain_uuid(uuid)?;
    let disk = cached(&id);
    if let Some((cur, tex)) = disk.as_ref().filter(|_| !force) {
        if now().saturating_sub(cur.fetched_at) < FRESH_SECS {
            return Ok(Some(SkinTex { data_url: tex.data_url.clone(), variant: tex.variant.clone(), cached: true }));
        }
    }
    match fetch_current(http, &id).await {
        Ok(t) => Ok(Some(t)),
        Err(_) => Ok(disk.map(|(_, t)| t)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_validation() {
        assert_eq!(plain_uuid("069A79F4-44E9-4726-A5BE-FCA90E38AAF5").unwrap(), "069a79f444e94726a5befca90e38aaf5");
        assert!(plain_uuid("../etc/passwd").is_err());
        assert!(plain_uuid("abc").is_err());
    }
}
