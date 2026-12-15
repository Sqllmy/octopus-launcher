//! Źródło FTB (Feed The Beast): publiczne API `api.feed-the-beast.com/v1/modpacks/public`.

use anyhow::{anyhow, bail, Result};
use futures::{stream, StreamExt};
use serde_json::Value;
use tauri::AppHandle;

use crate::events::log;
use crate::installer::{run_jobs, Job};
use crate::instances::{self, Instance, NewInstance};
use crate::mods::{cf_get, sanitize_rel, str_of, ModHit, PACK_COLORS};

pub const API: &str = "https://api.feed-the-beast.com/v1/modpacks/public";

pub async fn get(client: &reqwest::Client, path: &str, query: &[(&str, String)]) -> Result<Value> {
    let v: Value = client
        .get(format!("{API}{path}"))
        .query(query)
        .send()
        .await?
        .error_for_status()
        .map_err(|e| anyhow!("FTB: {e}"))?
        .json()
        .await?;
    if v["status"].as_str() == Some("error") {
        bail!("FTB: {}", v["message"].as_str().unwrap_or("błąd API"));
    }
    Ok(v)
}

pub fn icon_of(pack: &Value) -> Option<String> {
    let art = pack["art"].as_array()?;
    art.iter()
        .find(|a| a["type"].as_str() == Some("square"))
        .or(art.first())
        .and_then(|a| a["url"].as_str())
        .map(String::from)
}

fn hit_of(p: &Value) -> ModHit {
    ModHit {
        source: "ftb",
        project_id: p["id"].as_u64().unwrap_or(0).to_string(),
        title: str_of(p, "name"),
        description: str_of(p, "synopsis"),
        icon_url: icon_of(p),
        downloads: p["installs"].as_u64().unwrap_or(0),
        author: p["authors"][0]["name"].as_str().unwrap_or("FTB").to_string(),
        updated: p["refreshed"].as_u64().or_else(|| p["updated"].as_u64()).map(|n| n.to_string()).unwrap_or_default(),
        loaders: Vec::new(),
        game_versions: Vec::new(),
        categories: p["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t["name"].as_str().map(String::from))
            .collect(),
    }
}

pub async fn search(client: &reqwest::Client, query: &str, sort: &str, offset: u32, limit: usize) -> Result<Vec<ModHit>> {
    let offset = offset as usize;
    let page = limit.clamp(12, 100);
    let n = offset + page;
    let q = query.trim();
    let list = if !q.is_empty() {
        get(client, &format!("/modpack/search/{n}"), &[("term", q.to_string())]).await?
    } else {
        match sort {
            "downloads" => get(client, &format!("/modpack/popular/installs/{n}"), &[]).await?,
            "relevance" | "updated" => get(client, &format!("/modpack/popular/plays/{n}"), &[]).await?,
            _ => get(client, "/modpack/all", &[]).await?,
        }
    };
    let mut ids: Vec<u64> = list["packs"].as_array().into_iter().flatten().filter_map(|v| v.as_u64()).collect();
    if q.is_empty() && !matches!(sort, "downloads" | "relevance" | "updated") {
        ids.sort_unstable_by(|a, b| b.cmp(a)); // „najnowsze” ≈ najwyższe ID
    }
    let page: Vec<u64> = ids.into_iter().skip(offset).take(page).collect();
    let packs: Vec<Option<Value>> = stream::iter(page.into_iter().map(|id| {
        let client = client.clone();
        async move { get(&client, &format!("/modpack/{id}"), &[]).await.ok() }
    }))
    .buffered(8)
    .collect()
    .await;
    Ok(packs.iter().flatten().filter(|p| !p["private"].as_bool().unwrap_or(false)).map(hit_of).collect())
}

/// Cel instalacji z wersji FTB: (wersja MC, loader, wersja loadera).
fn targets(ver: &Value) -> Result<(String, String, Option<String>)> {
    let ts = ver["targets"].as_array().cloned().unwrap_or_default();
    let find = |ty: &str| ts.iter().find(|t| t["type"].as_str() == Some(ty));
    let mc = find("game")
        .and_then(|t| t["version"].as_str())
        .ok_or_else(|| anyhow!("Wersja paczki FTB nie podaje wersji Minecrafta"))?
        .to_string();
    let ml = find("modloader").ok_or_else(|| anyhow!("Wersja paczki FTB nie podaje loadera"))?;
    let loader = match ml["name"].as_str().unwrap_or_default().to_lowercase().as_str() {
        "forge" => "forge",
        "neoforge" => "neoforge",
        "fabric" => "fabric",
        other => bail!("Loader paczki FTB ({other}) nie jest obsługiwany – wspierane: Fabric, Forge i NeoForge"),
    };
    Ok((mc, loader.into(), ml["version"].as_str().map(String::from)))
}

/// Najnowsza wersja: preferuje wydania „release”, potem najświeższą wg daty.
pub fn latest_version_id(pack: &Value) -> Option<u64> {
    let vs = pack["versions"].as_array()?;
    let best = |only_release: bool| {
        vs.iter()
            .filter(|v| !only_release || v["type"].as_str() == Some("release"))
            .max_by_key(|v| v["updated"].as_u64().unwrap_or(0))
            .and_then(|v| v["id"].as_u64())
    };
    best(true).or_else(|| best(false))
}

async fn download_url(client: &reqwest::Client, f: &Value) -> Option<String> {
    if let Some(u) = f["url"].as_str().filter(|u| !u.is_empty()) {
        return Some(u.to_string());
    }
    // Plik hostowany na CurseForge – próbujemy przez API CF (wymaga klucza).
    let (p, id) = (f["curseforge"]["project"].as_u64()?, f["curseforge"]["file"].as_u64()?);
    let v = cf_get(client, &format!("/mods/{p}/files/{id}/download-url"), &[]).await.ok()?;
    v["data"].as_str().filter(|u| !u.is_empty()).map(String::from)
}

pub async fn install_modpack(
    app: &AppHandle,
    client: &reqwest::Client,
    project: &str,
    version_id: Option<&str>,
) -> Result<Instance> {
    if !project.chars().all(|c| c.is_ascii_digit()) {
        bail!("Niepoprawny identyfikator paczki FTB");
    }
    let pack = get(client, &format!("/modpack/{project}"), &[]).await?;
    let vid = match version_id {
        Some(v) if v.chars().all(|c| c.is_ascii_digit()) && !v.is_empty() => v.to_string(),
        Some(_) => bail!("Niepoprawny identyfikator wersji FTB"),
        None => latest_version_id(&pack).ok_or_else(|| anyhow!("Paczka FTB nie ma żadnej wersji"))?.to_string(),
    };
    let ver = get(client, &format!("/modpack/{project}/{vid}"), &[]).await?;
    let (mc, loader, loader_version) = targets(&ver)?;
    let name = str_of(&pack, "name");
    log(app, "launcher", format!("FTB: {name} {} (MC {mc}, {loader})", str_of(&ver, "name")));

    let inst = instances::create(NewInstance {
        name: name.chars().take(40).collect(),
        mc_version: mc,
        loader,
        loader_version,
        color: PACK_COLORS[project.len() % PACK_COLORS.len()].into(),
        icon: "package".into(),
    })?;

    let work = async {
        let root = instances::dir(&inst.id)?;
        let mut jobs = Vec::new();
        for f in ver["files"].as_array().into_iter().flatten() {
            if f["serveronly"].as_bool() == Some(true) {
                continue;
            }
            let rel = sanitize_rel(&format!("{}/{}", str_of(f, "path"), str_of(f, "name")))?;
            let Some(url) = download_url(client, f).await else {
                log(app, "launcher", format!("⚠ pominięto {} (brak adresu pobierania – ustaw klucz CurseForge)", rel.display()));
                continue;
            };
            jobs.push(Job {
                url,
                path: root.join(rel),
                sha1: f["sha1"].as_str().filter(|s| !s.is_empty()).map(String::from),
                size: f["size"].as_u64().filter(|s| *s > 0),
            });
        }
        run_jobs(app, client, "FTB: pliki paczki", jobs).await
    }
    .await;
    if let Err(e) = work {
        let _ = instances::delete(&inst.id);
        return Err(e);
    }
    log(app, "launcher", format!("Paczka FTB „{}” zainstalowana jako nowy profil", inst.name));
    Ok(inst)
}
