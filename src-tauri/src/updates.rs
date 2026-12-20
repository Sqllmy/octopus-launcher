//! Sprawdzanie i instalowanie aktualizacji modów (Modrinth przez hashe SHA-1, CurseForge przez
//! fingerprinty murmur2) z zachowaniem wersji Minecrafta i loadera instancji.

use std::collections::HashMap;

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use crate::installer::{download, Job};
use crate::instances::{self, Instance};
use crate::mods::{self, cf_loader_id, safe_filename, str_of, CF, CF_UA, MR};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdate {
    /// Bieżący plik w `mods/` (może kończyć się na `.disabled`).
    pub file: String,
    pub name: String,
    /// "modrinth" | "curseforge"
    pub source: String,
    pub project_id: String,
    pub current_version: String,
    pub new_version: String,
    pub new_file: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub enabled: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceUpdates {
    pub instance_id: String,
    pub instance_name: String,
    pub checked: usize,
    pub updates: Vec<ModUpdate>,
    pub error: Option<String>,
}

#[derive(Serialize, Default)]
pub struct UpdateResult {
    pub updated: Vec<String>,
    pub failed: Vec<String>,
}

/// MurmurHash2 (seed 1) bez białych znaków – fingerprint używany przez CurseForge.
#[allow(unknown_lints, clippy::chunks_exact_to_as_chunks)] // `as_chunks` wymaga nowszego Rusta niż minimalny
fn murmur2(data: &[u8]) -> u32 {
    const M: u32 = 0x5bd1_e995;
    let b: Vec<u8> = data.iter().copied().filter(|c| !matches!(c, 9 | 10 | 13 | 32)).collect();
    let mut h: u32 = 1 ^ (b.len() as u32);
    let mut chunks = b.chunks_exact(4);
    for c in &mut chunks {
        let mut k = u32::from_le_bytes(c.try_into().expect("fragment 4 bajtów"));
        k = k.wrapping_mul(M);
        k ^= k >> 24;
        k = k.wrapping_mul(M);
        h = h.wrapping_mul(M) ^ k;
    }
    let r = chunks.remainder();
    if r.len() >= 3 {
        h ^= (r[2] as u32) << 16;
    }
    if r.len() >= 2 {
        h ^= (r[1] as u32) << 8;
    }
    if !r.is_empty() {
        h ^= r[0] as u32;
        h = h.wrapping_mul(M);
    }
    h ^= h >> 13;
    h = h.wrapping_mul(M);
    h ^ (h >> 15)
}

struct Local {
    file: String,
    sha1: String,
    fp: u32,
}

fn scan(inst: &Instance) -> Result<Vec<Local>> {
    let dir = instances::dir(&inst.id)?.join("mods");
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let file = e.file_name().to_string_lossy().into_owned();
        let l = file.to_lowercase();
        if file.starts_with('.') || !(l.ends_with(".jar") || l.ends_with(".jar.disabled")) || !e.path().is_file() {
            continue;
        }
        let bytes = std::fs::read(e.path())?;
        out.push(Local { file, sha1: format!("{:x}", Sha1::digest(&bytes)), fp: murmur2(&bytes) });
    }
    Ok(out)
}

fn primary(ver: &Value) -> Option<Value> {
    let files = ver["files"].as_array()?;
    files.iter().find(|f| f["primary"].as_bool() == Some(true)).or(files.first()).cloned()
}

async fn modrinth_updates(client: &reqwest::Client, inst: &Instance, local: &[Local]) -> Result<(Vec<ModUpdate>, Vec<String>)> {
    let hashes: Vec<&String> = local.iter().map(|l| &l.sha1).collect();
    let body = json!({ "hashes": hashes, "algorithm": "sha1" });
    let cur: Value = client.post(format!("{MR}/version_files")).json(&body).send().await?.error_for_status()?.json().await?;
    let latest: Value = client
        .post(format!("{MR}/version_files/update"))
        .json(&json!({ "hashes": hashes, "algorithm": "sha1", "loaders": [inst.loader], "game_versions": [inst.mc_version] }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let mut known = vec![];
    let mut raw = vec![];
    for l in local {
        if cur.get(&l.sha1).is_none() {
            continue;
        }
        known.push(l.sha1.clone());
        let Some(new) = latest.get(&l.sha1) else { continue };
        let Some(f) = primary(new) else { continue };
        if f["hashes"]["sha1"].as_str() == Some(l.sha1.as_str()) {
            continue;
        }
        raw.push((l, new.clone(), f));
    }
    // nazwy projektów
    let ids: Vec<String> = raw.iter().filter_map(|(_, v, _)| v["project_id"].as_str().map(String::from)).collect();
    let mut titles: HashMap<String, String> = HashMap::new();
    if !ids.is_empty() {
        if let Ok(r) = client.get(format!("{MR}/projects")).query(&[("ids", json!(ids).to_string())]).send().await {
            let v: Value = r.json().await.unwrap_or(Value::Null);
            for p in v.as_array().into_iter().flatten() {
                titles.insert(str_of(p, "id"), str_of(p, "title"));
            }
        }
    }
    let mut out = vec![];
    for (l, new, f) in raw {
        let pid = str_of(&new, "project_id");
        let Ok(new_file) = safe_filename("mod", f["filename"].as_str().unwrap_or_default()) else { continue };
        out.push(ModUpdate {
            file: l.file.clone(),
            name: titles.get(&pid).cloned().unwrap_or_else(|| l.file.clone()),
            source: "modrinth".into(),
            current_version: str_of(&cur[&l.sha1], "version_number"),
            new_version: str_of(&new, "version_number"),
            new_file,
            url: str_of(&f, "url"),
            sha1: f["hashes"]["sha1"].as_str().map(String::from),
            size: f["size"].as_u64(),
            enabled: !l.file.to_lowercase().ends_with(".disabled"),
            project_id: pid,
        });
    }
    Ok((out, known))
}

async fn curseforge_updates(client: &reqwest::Client, inst: &Instance, local: &[&Local]) -> Result<Vec<ModUpdate>> {
    let key = mods::cf_key()?;
    let fps: Vec<u32> = local.iter().map(|l| l.fp).collect();
    let r: Value = client
        .post(format!("{CF}/fingerprints/432"))
        .header("x-api-key", &key)
        .header("Accept", "application/json")
        .header("User-Agent", CF_UA)
        .json(&json!({ "fingerprints": fps }))
        .send()
        .await?
        .error_for_status()
        .map_err(|e| anyhow!("CurseForge: {e}"))?
        .json()
        .await?;
    let loader = cf_loader_id(&inst.loader)?;
    let mut out = vec![];
    for m in r["data"]["exactMatches"].as_array().into_iter().flatten() {
        let cur = &m["file"];
        let Some(l) = local.iter().find(|l| Some(l.fp as u64) == cur["fileFingerprint"].as_u64()) else { continue };
        let mod_id = m["id"].as_u64().unwrap_or(0).to_string();
        let files = mods::cf_get(
            client,
            &format!("/mods/{mod_id}/files"),
            &[("gameVersion", inst.mc_version.clone()), ("modLoaderType", loader.into()), ("pageSize", "10".into())],
        )
        .await;
        let Ok(files) = files else { continue };
        let cur_id = cur["id"].as_u64().unwrap_or(0);
        let best = files["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|f| f["downloadUrl"].as_str().is_some_and(|u| !u.is_empty()))
            .max_by_key(|f| f["id"].as_u64().unwrap_or(0));
        let Some(new) = best else { continue };
        if new["id"].as_u64().unwrap_or(0) <= cur_id {
            continue;
        }
        let Ok(new_file) = safe_filename("mod", new["fileName"].as_str().unwrap_or_default()) else { continue };
        let name = match mods::cf_get(client, &format!("/mods/{mod_id}"), &[]).await {
            Ok(v) => str_of(&v["data"], "name"),
            Err(_) => String::new(),
        };
        out.push(ModUpdate {
            file: l.file.clone(),
            name: if name.is_empty() { l.file.clone() } else { name },
            source: "curseforge".into(),
            project_id: mod_id,
            current_version: str_of(cur, "displayName"),
            new_version: str_of(new, "displayName"),
            new_file,
            url: str_of(new, "downloadUrl"),
            sha1: new["hashes"]
                .as_array()
                .and_then(|h| h.iter().find(|x| x["algo"].as_u64() == Some(1)))
                .and_then(|x| x["value"].as_str())
                .map(String::from),
            size: new["fileLength"].as_u64(),
            enabled: !l.file.to_lowercase().ends_with(".disabled"),
        });
    }
    Ok(out)
}

pub async fn check_instance(client: &reqwest::Client, id: &str) -> InstanceUpdates {
    let mut res = InstanceUpdates { instance_id: id.into(), instance_name: String::new(), checked: 0, updates: vec![], error: None };
    let run = async {
        let inst = instances::get(id)?;
        res.instance_name = inst.name.clone();
        if inst.loader == "vanilla" {
            return Ok::<_, anyhow::Error>(());
        }
        let local = tauri::async_runtime::spawn_blocking({
            let inst = inst.clone();
            move || scan(&inst)
        })
        .await??;
        res.checked = local.len();
        if local.is_empty() {
            return Ok(());
        }
        let (mut ups, known) = modrinth_updates(client, &inst, &local).await?;
        let rest: Vec<&Local> = local.iter().filter(|l| !known.contains(&l.sha1)).collect();
        if !rest.is_empty() {
            // CurseForge jest uzupełnieniem – brak klucza lub błąd API nie psuje wyniku Modrinth.
            if let Ok(more) = curseforge_updates(client, &inst, &rest).await {
                ups.extend(more);
            }
        }
        ups.sort_by_key(|u| u.name.to_lowercase());
        res.updates = ups;
        Ok(())
    };
    if let Err(e) = run.await {
        res.error = Some(e.to_string());
    }
    res
}

pub(crate) fn trusted_url(u: &str) -> bool {
    ["https://cdn.modrinth.com/", "https://edge.forgecdn.net/", "https://mediafilez.forgecdn.net/", "https://media.forgecdn.net/"]
        .iter()
        .any(|p| u.starts_with(p))
}

/// Pobiera nowe wersje i podmienia stare pliki (status włączony/wyłączony zostaje zachowany).
pub async fn apply(client: &reqwest::Client, id: &str, updates: Vec<ModUpdate>) -> Result<UpdateResult> {
    let inst = instances::get(id)?;
    let dir = mods::target_dir(&inst, "mod")?;
    let mut res = UpdateResult::default();
    for u in updates {
        let step = async {
            if !trusted_url(&u.url) {
                bail!("niezaufany adres pobierania");
            }
            let old = dir.join(mods::plain_name(&u.file)?);
            if !old.is_file() {
                bail!("brak starego pliku");
            }
            let new_name = safe_filename("mod", &u.new_file)?;
            let new_path = dir.join(&new_name);
            if new_path != old && new_path.exists() {
                bail!("plik {new_name} już istnieje");
            }
            download(client, &Job { url: u.url.clone(), path: new_path.clone(), sha1: u.sha1.clone(), size: u.size }).await?;
            let final_path = if u.enabled { new_path.clone() } else { dir.join(format!("{new_name}.disabled")) };
            if final_path != new_path {
                std::fs::rename(&new_path, &final_path)?;
            }
            if old != final_path && old != new_path {
                std::fs::remove_file(&old)?;
            }
            Ok(())
        };
        match step.await {
            Ok(()) => res.updated.push(u.name),
            Err(_) => res.failed.push(u.name),
        }
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn murmur_ignores_whitespace_and_is_stable() {
        assert_eq!(murmur2(b"a b\n c\t"), murmur2(b"abc"));
        assert_ne!(murmur2(b"abc"), murmur2(b"abd"));
        assert_eq!(murmur2(b""), murmur2(b" \n"));
    }
}
