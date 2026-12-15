//! Lokalna biblioteka skinów: `skins/library.json` + `skins/<id>.png`.

use anyhow::{bail, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};

use crate::paths;

const MAX_BYTES: usize = 1024 * 1024;

#[derive(Serialize, Deserialize, Clone)]
struct Entry {
    id: String,
    name: String,
    /// "classic" | "slim"
    model: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinItem {
    pub id: String,
    pub name: String,
    pub model: String,
    pub data_url: String,
}

fn index() -> Vec<Entry> {
    std::fs::read(paths::skins_dir().join("library.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(list: &[Entry]) -> Result<()> {
    std::fs::create_dir_all(paths::skins_dir())?;
    crate::fsutil::write_atomic(&paths::skins_dir().join("library.json"), serde_json::to_vec_pretty(list)?)?;
    Ok(())
}

fn file(id: &str) -> Result<std::path::PathBuf> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        bail!("Niepoprawny identyfikator skina");
    }
    Ok(paths::skins_dir().join(format!("{id}.png")))
}

/// Sprawdza, że to PNG o wymiarach 64x64 lub 64x32 (nagłówek IHDR).
pub fn validate_png(b: &[u8]) -> Result<()> {
    if b.len() > MAX_BYTES {
        bail!("Plik skina jest zbyt duży (maks. 1 MB)");
    }
    if b.len() < 24 || !b.starts_with(b"\x89PNG\r\n\x1a\n") || &b[12..16] != b"IHDR" {
        bail!("To nie jest plik PNG");
    }
    let w = u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
    let h = u32::from_be_bytes([b[20], b[21], b[22], b[23]]);
    if w != 64 || (h != 64 && h != 32) {
        bail!("Skin musi mieć 64x64 lub 64x32 px (ten ma {w}x{h})");
    }
    Ok(())
}

fn model_of(m: &str) -> String {
    if m == "slim" { "slim".into() } else { "classic".into() }
}

fn item(e: &Entry) -> Option<SkinItem> {
    let b = std::fs::read(file(&e.id).ok()?).ok()?;
    Some(SkinItem { id: e.id.clone(), name: e.name.clone(), model: e.model.clone(), data_url: format!("data:image/png;base64,{}", STANDARD.encode(b)) })
}

pub fn list() -> Vec<SkinItem> {
    index().iter().filter_map(item).collect()
}

pub fn add(name: &str, model: &str, data_url: &str) -> Result<SkinItem> {
    let b64 = data_url.split_once(',').map(|x| x.1).ok_or_else(|| anyhow::anyhow!("Niepoprawne dane skina"))?;
    let bytes = STANDARD.decode(b64.trim())?;
    validate_png(&bytes)?;
    let id = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos());
    std::fs::create_dir_all(paths::skins_dir())?;
    std::fs::write(file(&id)?, &bytes)?;
    let name = name.trim();
    let e = Entry { id, name: if name.is_empty() { "Skin".into() } else { name.chars().take(40).collect() }, model: model_of(model) };
    let mut l = index();
    l.push(e.clone());
    save(&l)?;
    item(&e).ok_or_else(|| anyhow::anyhow!("Nie udało się zapisać skina"))
}

/// Dodaje skin z pliku `.png` przeciągniętego na okno (limit 1 MB, walidacja nagłówka PNG).
pub fn add_from_path(path: &str) -> Result<SkinItem> {
    let p = std::path::Path::new(path);
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
        bail!("To nie jest plik .png");
    }
    let md = std::fs::metadata(p)?;
    if !md.is_file() || md.len() as usize > MAX_BYTES {
        bail!("Plik skina jest zbyt duży (maks. 1 MB)");
    }
    let bytes = std::fs::read(p)?;
    validate_png(&bytes)?;
    let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Skin");
    add(name, "classic", &format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

pub fn update(id: &str, name: &str, model: &str) -> Result<()> {
    let mut l = index();
    let e = l.iter_mut().find(|e| e.id == id).ok_or_else(|| anyhow::anyhow!("Nie znaleziono skina"))?;
    let n = name.trim();
    if !n.is_empty() {
        e.name = n.chars().take(40).collect();
    }
    e.model = model_of(model);
    save(&l)
}

pub fn delete(id: &str) -> Result<()> {
    let mut l = index();
    l.retain(|e| e.id != id);
    save(&l)?;
    let _ = std::fs::remove_file(file(id)?);
    Ok(())
}

pub fn read_png(id: &str) -> Result<(Vec<u8>, String)> {
    let e = index().into_iter().find(|e| e.id == id).ok_or_else(|| anyhow::anyhow!("Nie znaleziono skina"))?;
    Ok((std::fs::read(file(id)?)?, e.model))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_dims() {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        b.extend_from_slice(&64u32.to_be_bytes());
        b.extend_from_slice(&64u32.to_be_bytes());
        assert!(validate_png(&b).is_ok());
        b[20..24].copy_from_slice(&32u32.to_be_bytes());
        assert!(validate_png(&b).is_ok());
        b[20..24].copy_from_slice(&48u32.to_be_bytes());
        assert!(validate_png(&b).is_err());
    }
}
