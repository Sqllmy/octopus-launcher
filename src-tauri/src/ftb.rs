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

/// Unikalne nazwy celów danego typu (`game` / `modloader`) ze wszystkich publicznych wersji paczki.
fn pack_targets(p: &Value, ty: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in p["versions"].as_array().into_iter().flatten().filter(|v| !v["private"].as_bool().unwrap_or(false)) {
        for t in v["targets"].as_array().into_iter().flatten().filter(|t| t["type"].as_str() == Some(ty)) {
            let val = if ty == "game" { t["version"].as_str() } else { t["name"].as_str() };
            if let Some(val) = val.map(str::to_lowercase) {
                if !out.contains(&val) {
                    out.push(val);
                }
            }
        }
    }
    out
}

/// Czy któraś publiczna wersja paczki pasuje jednocześnie do wersji MC i loadera (puste = dowolne).
pub(crate) fn pack_matches(p: &Value, mc: &str, loader: &str) -> bool {
    if mc.is_empty() && loader.is_empty() {
        return true;
    }
    let loader = loader.to_lowercase();
    p["versions"].as_array().into_iter().flatten().filter(|v| !v["private"].as_bool().unwrap_or(false)).any(|v| {
        let ts = v["targets"].as_array().cloned().unwrap_or_default();
        let has = |ty: &str, f: &dyn Fn(&Value) -> bool| ts.iter().any(|t| t["type"].as_str() == Some(ty) && f(t));
        (mc.is_empty() || has("game", &|t| t["version"].as_str() == Some(mc))) && (loader.is_empty() || loader == "vanilla" || has("modloader", &|t| t["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&loader))))
    })
}

/// Szczegóły paczki z krótkim cache w pamięci (filtrowanie wymaga pobrania wielu paczek; kolejne strony go nie powtarzają).
async fn pack_detail(client: &reqwest::Client, id: u64) -> Option<Value> {
    type Cache = std::sync::Mutex<std::collections::HashMap<u64, (std::time::Instant, Value)>>;
    static C: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
    let cache = C.get_or_init(Default::default);
    if let Some((at, v)) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&id) {
        if at.elapsed() < std::time::Duration::from_secs(600) {
            return Some(v.clone());
        }
    }
    let v = get(client, &format!("/modpack/{id}"), &[]).await.ok()?;
    let mut g = cache.lock().unwrap_or_else(|e| e.into_inner());
    if g.len() > 400 {
        g.clear();
    }
    g.insert(id, (std::time::Instant::now(), v.clone()));
    Some(v)
}

/// Górny limit kandydatów pobieranych przy aktywnych filtrach (każdy to osobne zapytanie do API).
const FILTER_SCAN: usize = 96;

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
        loaders: pack_targets(p, "modloader"),
        game_versions: pack_targets(p, "game"),
        categories: p["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t["name"].as_str().map(String::from))
            .collect(),
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn search(client: &reqwest::Client, query: &str, mc: &str, loader: &str, sort: &str, offset: u32, limit: usize) -> Result<Vec<ModHit>> {
    let offset = offset as usize;
    let page = limit.clamp(12, 100);
    let filtering = !mc.is_empty() || (!loader.is_empty() && loader != "vanilla");
    // przy filtrach przeglądamy szerszą listę kandydatów, bo część paczek odpadnie po sprawdzeniu wersji
    let n = if filtering { FILTER_SCAN.max(offset + page) } else { offset + page };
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
    let window: Vec<u64> = if filtering { ids.into_iter().take(n).collect() } else { ids.into_iter().skip(offset).take(page).collect() };
    let packs: Vec<Option<Value>> = stream::iter(window.into_iter().map(|id| {
        let client = client.clone();
        async move { pack_detail(&client, id).await }
    }))
    .buffered(8)
    .collect()
    .await;
    let mut hits = packs.iter().flatten().filter(|p| !p["private"].as_bool().unwrap_or(false) && pack_matches(p, mc, loader));
    let out: Vec<ModHit> = if filtering { hits.by_ref().skip(offset).take(page).map(hit_of).collect() } else { hits.map(hit_of).collect() };
    Ok(out)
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pack() -> Value {
        json!({"versions":[
            {"private":false,"targets":[{"type":"game","version":"1.18.2"},{"type":"modloader","name":"forge","version":"40.2.34"}]},
            {"private":true,"targets":[{"type":"game","version":"1.21.1"},{"type":"modloader","name":"neoforge","version":"21"}]},
        ]})
    }

    #[test]
    fn filters_by_version_and_loader_on_same_release() {
        let p = pack();
        assert!(pack_matches(&p, "", ""));
        assert!(pack_matches(&p, "1.18.2", "forge"));
        assert!(pack_matches(&p, "1.18.2", "Forge"));
        assert!(!pack_matches(&p, "1.18.2", "fabric"));
        assert!(!pack_matches(&p, "1.21.1", "")); // wersja prywatna nie liczy się
        assert_eq!(pack_targets(&p, "game"), vec!["1.18.2"]);
        assert_eq!(pack_targets(&p, "modloader"), vec!["forge"]);
    }
}
