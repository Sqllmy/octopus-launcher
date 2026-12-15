//! Dane ekranu głównego: serwery z `servers.dat`, światy z `saves/`, statystyki zajętości.

use std::path::Path;

use anyhow::Result;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use serde_json::Value;

use crate::{instances, nbt, paths};

const MAX_ICON: u64 = 128 * 1024;
const MAX_WORLDS_SCANNED: usize = 300;
const MAX_WORLDS_SHOWN: usize = 8;
const MAX_SERVERS: usize = 50;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ServerEntry {
    pub name: String,
    pub address: String,
    /// `data:image/png;base64,…` (ikona z `servers.dat`), jeśli istnieje.
    pub icon: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorldEntry {
    /// Nazwa katalogu w `saves/` (to jej używa `--quickPlaySingleplayer`).
    pub folder: String,
    pub name: String,
    /// Sekundy unixowe ostatniej gry (0 = nieznana).
    pub last_played: u64,
    pub icon: Option<String>,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Extras {
    pub servers: Vec<ServerEntry>,
    pub worlds: Vec<WorldEntry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub mods: u64,
    pub disk_bytes: u64,
    pub free_bytes: Option<u64>,
}

fn png_data_url(b: &[u8]) -> Option<String> {
    (b.starts_with(&[0x89, b'P', b'N', b'G']) && b.len() as u64 <= MAX_ICON).then(|| format!("data:image/png;base64,{}", STANDARD.encode(b)))
}

pub(crate) fn servers_from(v: &Value) -> Vec<ServerEntry> {
    v["servers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["hidden"].as_i64().unwrap_or(0) == 0)
        .filter_map(|s| {
            let address = s["ip"].as_str()?.trim().to_string();
            if address.is_empty() {
                return None;
            }
            let name = s["name"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(&address).chars().take(80).collect();
            let icon = s["icon"]
                .as_str()
                .filter(|i| i.len() <= (MAX_ICON as usize) * 2)
                .and_then(|i| STANDARD.decode(i.trim()).ok())
                .and_then(|b| png_data_url(&b));
            Some(ServerEntry { name, address, icon })
        })
        .take(MAX_SERVERS)
        .collect()
}

fn world_from(dir: &Path) -> Option<WorldEntry> {
    let folder = dir.file_name()?.to_str()?.to_string();
    let lvl = nbt::read_file(&dir.join("level.dat")).ok()?;
    let data = &lvl["Data"];
    let name = data["LevelName"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(&folder).chars().take(80).collect();
    let last_played = data["LastPlayed"].as_i64().filter(|n| *n > 0).map(|ms| (ms / 1000) as u64).unwrap_or(0);
    let icon = dir
        .join("icon.png")
        .metadata()
        .ok()
        .filter(|m| m.is_file() && m.len() <= MAX_ICON)
        .and_then(|_| std::fs::read(dir.join("icon.png")).ok())
        .and_then(|b| png_data_url(&b));
    Some(WorldEntry { folder, name, last_played, icon })
}

/// Serwery i ostatnie światy instancji (błędy pojedynczych plików są pomijane, nie przerywają listy).
pub fn extras(instance_id: &str) -> Result<Extras> {
    let root = instances::dir(instance_id)?;
    let servers = nbt::read_file(&root.join("servers.dat")).map(|v| servers_from(&v)).unwrap_or_default();
    let mut worlds: Vec<WorldEntry> = std::fs::read_dir(root.join("saves"))
        .into_iter()
        .flatten()
        .flatten()
        .take(MAX_WORLDS_SCANNED)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| world_from(&e.path()))
        .collect();
    worlds.sort_by_key(|w| std::cmp::Reverse(w.last_played));
    worlds.truncate(MAX_WORLDS_SHOWN);
    Ok(Extras { servers, worlds })
}

/// Liczy pliki w `dir` (bez podążania za dowiązaniami) i ich sumaryczny rozmiar; limit wpisów chroni przed pętlą na gigantycznych drzewach.
fn walk_size(dir: &Path, budget: &mut u32) -> u64 {
    let mut total = 0;
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    for e in rd.flatten() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let Ok(md) = e.path().symlink_metadata() else { continue };
        if md.is_dir() {
            total += walk_size(&e.path(), budget);
        } else if md.is_file() {
            total += md.len();
        }
    }
    total
}

fn count_mods(dir: &Path) -> u64 {
    std::fs::read_dir(dir.join("mods"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            n.ends_with(".jar") || n.ends_with(".jar.disabled")
        })
        .count() as u64
}

pub fn stats() -> Stats {
    let root = paths::instances_dir();
    let mut mods = 0;
    for i in instances::list() {
        if let Ok(d) = instances::dir(&i.id) {
            mods += count_mods(&d);
        }
    }
    let mut budget = 400_000;
    Stats { mods, disk_bytes: walk_size(&root, &mut budget), free_bytes: crate::fsutil::free_space(&root) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_servers_and_skips_hidden_or_empty() {
        let v = serde_json::json!({"servers":[
            {"name":"A","ip":"mc.a.net:25565"},
            {"name":"","ip":"b.net"},
            {"name":"X","ip":"x.net","hidden":1},
            {"name":"Y","ip":"  "}
        ]});
        let s = servers_from(&v);
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].name, "b.net");
        assert!(s[0].icon.is_none());
    }

    #[test]
    fn reads_world_from_gzipped_level_dat() {
        use std::io::Write;
        let d = std::env::temp_dir().join(format!("octo-world-{}", std::process::id())).join("Moj świat");
        std::fs::create_dir_all(&d).unwrap();
        // Data { LevelName: "Zamek", LastPlayed: 1700000000000L }
        let mut o = vec![10, 0, 0, 10, 0, 4];
        o.extend(b"Data");
        o.extend([8, 0, 9]);
        o.extend(b"LevelName");
        o.extend([0, 5]);
        o.extend(b"Zamek");
        o.extend([4, 0, 10]);
        o.extend(b"LastPlayed");
        o.extend(1_700_000_000_000i64.to_be_bytes());
        o.extend([0, 0]);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&o).unwrap();
        std::fs::write(d.join("level.dat"), gz.finish().unwrap()).unwrap();
        let w = world_from(&d).unwrap();
        assert_eq!((w.folder.as_str(), w.name.as_str(), w.last_played), ("Moj świat", "Zamek", 1_700_000_000));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
}
