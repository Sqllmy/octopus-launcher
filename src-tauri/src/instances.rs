//! Instancje (profile): każda ma izolowany katalog `instances/<id>/{mods,config,saves}`.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};

use crate::paths;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    /// "vanilla" | "fabric" | "forge" | "neoforge"
    pub loader: String,
    /// Wymagana wersja loadera (np. z modpacka); `None` = najnowsza stabilna.
    #[serde(default)]
    pub loader_version: Option<String>,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub ram_gb: Option<u32>,
    #[serde(default)]
    pub java_path: Option<String>,
    /// Nadpisania ustawień globalnych (None = wartość globalna).
    #[serde(default)]
    pub ram_min_gb: Option<u32>,
    #[serde(default)]
    pub jvm_args: Option<String>,
    #[serde(default)]
    pub window_width: Option<u32>,
    #[serde(default)]
    pub window_height: Option<u32>,
    #[serde(default)]
    pub fullscreen: Option<bool>,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub playtime_secs: u64,
    #[serde(default)]
    pub last_played: u64,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NewInstance {
    pub name: String,
    pub mc_version: String,
    pub loader: String,
    pub color: String,
    pub icon: String,
    #[serde(default)]
    pub loader_version: Option<String>,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn dir(id: &str) -> Result<PathBuf> {
    if !valid_id(id) {
        bail!("Niepoprawny identyfikator profilu");
    }
    Ok(paths::instances_dir().join(id))
}

fn check_loader(l: &str) -> Result<()> {
    if matches!(l, "vanilla" | "fabric" | "forge" | "neoforge") {
        Ok(())
    } else {
        bail!("Nieobsługiwany loader: {l}")
    }
}

pub fn get(id: &str) -> Result<Instance> {
    let path = dir(id)?.join("instance.json");
    let bytes = std::fs::read(&path).map_err(|_| anyhow!("Nie znaleziono profilu {id}"))?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn list() -> Vec<Instance> {
    let mut out: Vec<Instance> = std::fs::read_dir(paths::instances_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read(e.path().join("instance.json")).ok())
        .filter_map(|b| serde_json::from_slice(&b).ok())
        .collect();
    out.sort_by_key(|i| i.created);
    out
}

pub fn save(inst: &Instance) -> Result<()> {
    check_loader(&inst.loader)?;
    let d = dir(&inst.id)?;
    if !d.is_dir() {
        bail!("Profil nie istnieje");
    }
    if inst.name.trim().is_empty() {
        bail!("Nazwa profilu nie może być pusta");
    }
    crate::fsutil::write_atomic(&d.join("instance.json"), serde_json::to_vec_pretty(inst)?)?;
    Ok(())
}

pub fn create(n: NewInstance) -> Result<Instance> {
    let name = n.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 40 {
        bail!("Nazwa profilu musi mieć 1–40 znaków");
    }
    if n.mc_version.trim().is_empty() {
        bail!("Wybierz wersję Minecrafta");
    }
    check_loader(&n.loader)?;

    let mut slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-');
    let slug: String = if slug.is_empty() { "profil".into() } else { slug.chars().take(24).collect() };

    let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
    let id = format!("{}-{:x}", slug.trim_matches('-'), now.as_millis());
    let d = dir(&id)?;
    for sub in ["mods", "config", "saves"] {
        std::fs::create_dir_all(d.join(sub))?;
    }
    let inst = Instance {
        id,
        name,
        mc_version: n.mc_version,
        loader: n.loader,
        loader_version: n.loader_version.filter(|v| !v.trim().is_empty()),
        color: n.color,
        icon: n.icon,
        ram_gb: None,
        java_path: None,
        ram_min_gb: None,
        jvm_args: None,
        window_width: None,
        window_height: None,
        fullscreen: None,
        created: now.as_secs(),
        playtime_secs: 0,
        last_played: 0,
    };
    save(&inst)?;
    Ok(inst)
}

pub fn delete(id: &str) -> Result<()> {
    let d = dir(id)?;
    if d.join("instance.json").is_file() {
        std::fs::remove_dir_all(d)?;
    }
    Ok(())
}

const ICON_FILE: &str = "icon.png";
const ICON_MAX: usize = 2 * 1024 * 1024;

/// Ikona profilu jako data URL (plik `icon.png` w katalogu instancji).
pub fn icon_data(id: &str) -> Option<String> {
    use base64::Engine;
    let bytes = std::fs::read(dir(id).ok()?.join(ICON_FILE)).ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

pub fn set_icon_bytes(id: &str, bytes: &[u8]) -> Result<()> {
    if bytes.len() > ICON_MAX {
        bail!("Ikona jest zbyt duża (maks. 2 MB)");
    }
    if !bytes.starts_with(b"\x89PNG") && !bytes.starts_with(b"\xFF\xD8") && !(bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")) {
        bail!("Nieobsługiwany format ikony (PNG, JPG lub WebP)");
    }
    let d = dir(id)?;
    if !d.is_dir() {
        bail!("Profil nie istnieje");
    }
    std::fs::write(d.join(ICON_FILE), bytes)?;
    Ok(())
}

pub fn clear_icon(id: &str) -> Result<()> {
    let _ = std::fs::remove_file(dir(id)?.join(ICON_FILE));
    Ok(())
}

/// Dolicza czas gry po zakończeniu procesu.
pub fn add_playtime(id: &str, secs: u64) -> Result<()> {
    let mut inst = get(id)?;
    inst.playtime_secs += secs;
    inst.last_played = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    save(&inst)
}

fn copy_dir(src: &std::path::Path, dst: &std::path::Path, top: bool) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let name = e.file_name();
        if top && name == "instance.json" {
            continue;
        }
        let (from, to) = (e.path(), dst.join(&name));
        if e.file_type()?.is_dir() {
            copy_dir(&from, &to, false)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

pub fn duplicate(id: &str) -> Result<Instance> {
    let src = get(id)?;
    let name: String = format!("{} (kopia)", src.name).chars().take(40).collect();
    let mut copy = create(NewInstance {
        name,
        mc_version: src.mc_version.clone(),
        loader: src.loader.clone(),
        color: src.color.clone(),
        icon: src.icon.clone(),
        loader_version: src.loader_version.clone(),
    })?;
    copy_dir(&dir(&src.id)?, &dir(&copy.id)?, true)?;
    copy.ram_gb = src.ram_gb;
    copy.java_path = src.java_path.clone();
    copy.ram_min_gb = src.ram_min_gb;
    copy.jvm_args = src.jvm_args.clone();
    copy.window_width = src.window_width;
    copy.window_height = src.window_height;
    copy.fullscreen = src.fullscreen;
    save(&copy)?;
    Ok(copy)
}
