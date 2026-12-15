//! Katalog treści: Modrinth (api.modrinth.com/v2) i CurseForge.
//! Typy: mod, shader, resourcepack, modpack. Zarządzanie plikami instancji
//! (włącz/wyłącz przez `.disabled`, usuwanie, lista światów).

use std::collections::HashSet;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::AppHandle;

use crate::config;
use crate::events::log;
use crate::installer::{download, run_jobs, run_jobs_lenient, Job};
use crate::instances::{self, Instance, NewInstance};
use crate::paths;

pub(crate) const MR: &str = "https://api.modrinth.com/v2";
pub(crate) const CF: &str = "https://api.curseforge.com/v1";
/// Czytelny User-Agent dla api.curseforge.com.
pub(crate) const CF_UA: &str = concat!("OctopusLauncher/", env!("CARGO_PKG_VERSION"));
const CF_GAME_MINECRAFT: &str = "432";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ModHit {
    pub source: &'static str,
    pub project_id: String,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub author: String,
    /// Data ostatniej aktualizacji (ISO-8601 lub sekundy unixowe jako tekst); pusta, gdy brak.
    pub updated: String,
    /// Obsługiwane loadery (małe litery: fabric, forge, neoforge, quilt).
    pub loaders: Vec<String>,
    /// Obsługiwane wersje Minecrafta (rosnąco wg API).
    pub game_versions: Vec<String>,
    pub categories: Vec<String>,
}

#[derive(Serialize)]
pub struct InstallResult {
    pub installed: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentFile {
    pub file: String,
    pub size: u64,
    pub enabled: bool,
    pub is_dir: bool,
}

pub(crate) fn str_of(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

// ---------- typy treści i ścieżki ----------

pub(crate) fn install_subdir(kind: &str) -> Result<&'static str> {
    match kind {
        "mod" => Ok("mods"),
        "shader" => Ok("shaderpacks"),
        "resourcepack" => Ok("resourcepacks"),
        _ => bail!("Nieobsługiwany typ treści: {kind}"),
    }
}

/// Katalogi dostępne w zarządzaniu plikami instancji.
fn managed_dir(kind: &str) -> Result<&'static str> {
    match kind {
        "mods" => Ok("mods"),
        "shaderpacks" => Ok("shaderpacks"),
        "resourcepacks" => Ok("resourcepacks"),
        "saves" => Ok("saves"),
        _ => bail!("Nieznany katalog: {kind}"),
    }
}

/// Nazwa pliku z API jest niezaufana: tylko ostatni człon, bez ukrytych plików, właściwe rozszerzenie.
pub(crate) fn safe_filename(kind: &str, name: &str) -> Result<String> {
    let f = Path::new(name)
        .file_name()
        .and_then(|f| f.to_str())
        .ok_or_else(|| anyhow!("niepoprawna nazwa pliku"))?
        .to_string();
    let lower = f.to_lowercase();
    let ok = if kind == "mod" {
        lower.ends_with(".jar")
    } else {
        lower.ends_with(".zip") || lower.ends_with(".jar")
    };
    if !ok || f.starts_with('.') {
        bail!("plik {f} ma nieoczekiwane rozszerzenie");
    }
    Ok(f)
}

/// Ścieżka względna z paczki: tylko zwykłe człony (bez `..` i ścieżek bezwzględnych).
pub(crate) fn sanitize_rel(p: &str) -> Result<PathBuf> {
    let path = Path::new(p);
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => bail!("niebezpieczna ścieżka w paczce: {p}"),
        }
    }
    if out.as_os_str().is_empty() {
        bail!("pusta ścieżka w paczce");
    }
    Ok(out)
}

pub(crate) fn target_dir(inst: &Instance, kind: &str) -> Result<PathBuf> {
    let d = instances::dir(&inst.id)?.join(install_subdir(kind)?);
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

pub(crate) fn require_modded(inst: &Instance, kind: &str) -> Result<()> {
    if kind == "mod" && inst.loader == "vanilla" {
        bail!("Profil Vanilla nie obsługuje modów – wybierz profil Fabric, Forge lub NeoForge");
    }
    Ok(())
}

// ---------- zarządzanie plikami instancji ----------

pub(crate) fn plain_name(file: &str) -> Result<&str> {
    if file.is_empty() || file.contains('/') || file.contains('\\') || file.starts_with("..") {
        bail!("niepoprawna nazwa pliku");
    }
    Ok(file)
}

pub fn list_content(id: &str, kind: &str) -> Result<Vec<ContentFile>> {
    let d = instances::dir(id)?.join(managed_dir(kind)?);
    let mut out: Vec<ContentFile> = std::fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            if file.starts_with('.') {
                return None;
            }
            let md = e.metadata().ok()?;
            let lower = file.to_lowercase();
            if kind == "mods" && !(lower.ends_with(".jar") || lower.ends_with(".jar.disabled")) {
                return None;
            }
            Some(ContentFile {
                enabled: !lower.ends_with(".disabled"),
                size: if md.is_file() { md.len() } else { 0 },
                is_dir: md.is_dir(),
                file,
            })
        })
        .collect();
    out.sort_by(|a, b| a.file.to_lowercase().cmp(&b.file.to_lowercase()));
    Ok(out)
}

/// Włącza/wyłącza plik przez dodanie lub zdjęcie rozszerzenia `.disabled`. Zwraca nową nazwę.
pub fn toggle_content(id: &str, kind: &str, file: &str) -> Result<String> {
    if kind == "saves" {
        bail!("Światów nie można wyłączać");
    }
    let dir = instances::dir(id)?.join(managed_dir(kind)?);
    let file = plain_name(file)?;
    let new = match file.strip_suffix(".disabled") {
        Some(base) => base.to_string(),
        None => format!("{file}.disabled"),
    };
    std::fs::rename(dir.join(file), dir.join(&new))?;
    Ok(new)
}

pub fn remove_content(id: &str, kind: &str, file: &str) -> Result<()> {
    if kind == "saves" {
        bail!("Usuwanie światów z launchera jest wyłączone – zrób to ręcznie w folderze instancji");
    }
    let p = instances::dir(id)?.join(managed_dir(kind)?).join(plain_name(file)?);
    if p.is_file() {
        std::fs::remove_file(p)?;
    }
    Ok(())
}

pub fn count_mods(id: &str) -> usize {
    list_content(id, "mods")
        .map(|l| l.iter().filter(|f| f.enabled).count())
        .unwrap_or(0)
}

// ---------- wyszukiwanie ----------

#[allow(clippy::too_many_arguments)]
pub async fn search(
    client: &reqwest::Client,
    source: &str,
    kind: &str,
    query: &str,
    mc: &str,
    loader: &str,
    categories: &[String],
    sort: &str,
    offset: u32,
    limit: u32,
) -> Result<Vec<ModHit>> {
    match source {
        "modrinth" => modrinth_search(client, kind, query, mc, loader, categories, sort, offset, limit.min(100)).await,
        "curseforge" => curseforge_search(client, kind, query, mc, loader, sort, offset, limit.min(50)).await,
        "ftb" if !mc.is_empty() || !loader.is_empty() => bail!("FTB nie obsługuje filtrów wersji Minecrafta i loadera"),
        "ftb" if kind == "modpack" => crate::ftb::search(client, query, sort, offset, limit as usize).await,
        _ => bail!("Nieznane źródło: {source}"),
    }
}

/// Czy dla danego typu treści filtr loadera ma sens (mody i modpacki; shadery/paczki zasobów nie mają loadera Minecrafta).
fn loader_applies(kind: &str, loader: &str) -> bool {
    (kind == "mod" || kind == "modpack") && !loader.is_empty() && loader != "vanilla"
}

/// Fasety wyszukiwania Modrinth: typ projektu oraz twarde ograniczenia wersji i loadera.
pub(crate) fn mr_facets(kind: &str, mc: &str, loader: &str, categories: &[String]) -> Vec<Value> {
    let mut facets: Vec<Value> = vec![json!([format!("project_type:{kind}")])];
    if !mc.is_empty() {
        facets.push(json!([format!("versions:{mc}")]));
    }
    if loader_applies(kind, loader) {
        facets.push(json!([format!("categories:{loader}")]));
    }
    for c in categories {
        facets.push(json!([format!("categories:{c}")]));
    }
    facets
}

/// Weryfikacja po pobraniu: odrzuca wyniki, których zgłoszone wersje lub loadery przeczą filtrom.
/// Brak danych w odpowiedzi nie jest powodem odrzucenia (ufamy fasetom serwera).
pub(crate) fn mr_hit_matches(h: &Value, kind: &str, mc: &str, loader: &str) -> bool {
    let has = |key: &str, want: &str| h[key].as_array().map(|a| a.iter().any(|x| x.as_str() == Some(want)));
    if !mc.is_empty() && has("versions", mc) == Some(false) {
        return false;
    }
    if loader_applies(kind, loader) {
        let in_cats = has("categories", loader);
        let in_display = has("display_categories", loader);
        let in_loaders = has("loaders", loader);
        let known = [in_cats, in_display, in_loaders];
        if known.iter().any(|k| k.is_some()) && !known.iter().any(|k| *k == Some(true)) {
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
async fn modrinth_search(
    client: &reqwest::Client,
    kind: &str,
    query: &str,
    mc: &str,
    loader: &str,
    categories: &[String],
    sort: &str,
    offset: u32,
    limit: u32,
) -> Result<Vec<ModHit>> {
    let facets = mr_facets(kind, mc, loader, categories);
    let index = match sort {
        "newest" | "updated" | "downloads" | "relevance" => sort,
        _ => "downloads",
    };
    let facets = Value::Array(facets).to_string();
    let offset = offset.to_string();
    let limit = limit.to_string();
    let v: Value = client
        .get(format!("{MR}/search"))
        .query(&[
            ("query", query),
            ("facets", facets.as_str()),
            ("limit", limit.as_str()),
            ("offset", offset.as_str()),
            ("index", index),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(v["hits"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|h| mr_hit_matches(h, kind, mc, loader))
                .map(|h| ModHit {
                    source: "modrinth",
                    project_id: str_of(h, "project_id"),
                    title: str_of(h, "title"),
                    description: str_of(h, "description"),
                    icon_url: h["icon_url"].as_str().filter(|s| !s.is_empty()).map(String::from),
                    downloads: h["downloads"].as_u64().unwrap_or(0),
                    author: str_of(h, "author"),
                    updated: str_of(h, "date_modified"),
                    loaders: mr_loaders(h),
                    game_versions: strs(&h["versions"]),
                    categories: strs(&h["display_categories"]).into_iter().filter(|c| !is_loader_name(c)).collect(),
                })
                .collect()
        })
        .unwrap_or_default())
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

fn is_loader_name(c: &str) -> bool {
    matches!(c, "fabric" | "forge" | "neoforge" | "quilt")
}

/// Loadery trafienia Modrinth: pole `loaders` albo kategorie o nazwach loaderów.
fn mr_loaders(h: &Value) -> Vec<String> {
    let mut l: Vec<String> = strs(&h["loaders"]);
    if l.is_empty() {
        l = strs(&h["categories"]);
    }
    l.retain(|c| is_loader_name(c));
    l.sort();
    l.dedup();
    l
}

fn cf_loaders(m: &Value) -> Vec<String> {
    let mut l: Vec<String> = m["latestFilesIndexes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| i["modLoader"].as_u64())
        .filter_map(|id| match id {
            1 => Some("forge"),
            4 => Some("fabric"),
            5 => Some("quilt"),
            6 => Some("neoforge"),
            _ => None,
        })
        .map(String::from)
        .collect();
    l.sort();
    l.dedup();
    l
}

fn cf_game_versions(m: &Value) -> Vec<String> {
    let mut v: Vec<String> = m["latestFilesIndexes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| i["gameVersion"].as_str().map(String::from))
        .collect();
    v.sort();
    v.dedup();
    v
}

pub(crate) async fn mr_get(client: &reqwest::Client, path: &str, query: &[(&str, String)]) -> Result<Value> {
    Ok(client
        .get(format!("{MR}{path}"))
        .query(query)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

/// Klucz wbudowany przy kompilacji (build.rs: zmienna środowiskowa lub `../.env`).
const BUILTIN_CF_KEY: Option<&str> = option_env!("CURSEFORGE_API_KEY");

pub(crate) fn builtin_cf_key() -> Option<&'static str> {
    BUILTIN_CF_KEY.map(|k| k.trim().trim_matches('"').trim_matches('\'').trim()).filter(|k| !k.is_empty())
}

/// Kolejność: klucz wpisany w Ustawieniach, potem klucz wbudowany.
pub(crate) fn cf_key() -> Result<String> {
    let k = config::load().curseforge_key;
    let k = k.trim().trim_matches('"').trim_matches('\'').trim();
    if !k.is_empty() {
        return Ok(k.to_string());
    }
    match builtin_cf_key() {
        Some(k) => Ok(k.to_string()),
        None => bail!("Brak klucza API CurseForge – wpisz go w Ustawieniach (Integracje i API)"),
    }
}

pub(crate) fn cf_class(kind: &str) -> Result<&'static str> {
    match kind {
        "mod" => Ok("6"),
        "modpack" => Ok("4471"),
        "resourcepack" => Ok("12"),
        "shader" => Ok("6552"),
        _ => bail!("Nieobsługiwany typ treści: {kind}"),
    }
}

pub(crate) fn cf_loader_id(loader: &str) -> Result<&'static str> {
    match loader {
        "forge" => Ok("1"),
        "fabric" => Ok("4"),
        "quilt" => Ok("5"),
        "neoforge" => Ok("6"),
        _ => bail!("CurseForge: nieobsługiwany loader {loader}"),
    }
}

pub(crate) async fn cf_get(client: &reqwest::Client, path: &str, query: &[(&str, String)]) -> Result<Value> {
    let resp = client
        .get(format!("{CF}{path}"))
        .header("x-api-key", cf_key()?)
        .header("Accept", "application/json")
        .header("User-Agent", CF_UA)
        .query(query)
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::FORBIDDEN {
        bail!("CurseForge odrzucił klucz API (403 Forbidden) dla zapytania {path} – sprawdź klucz w Ustawieniach lub w pliku .env");
    }
    Ok(resp.error_for_status().map_err(|e| anyhow!("CurseForge: {e}"))?.json().await?)
}

/// Parametry zapytania CurseForge `/mods/search` z twardymi ograniczeniami `gameVersion` i `modLoaderType`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cf_query(kind: &str, query: &str, mc: &str, loader: &str, sort: &str, offset: u32, limit: u32) -> Result<Vec<(&'static str, String)>> {
    let mut q: Vec<(&str, String)> = vec![
        ("gameId", CF_GAME_MINECRAFT.into()),
        ("classId", cf_class(kind)?.into()),
        ("searchFilter", query.to_string()),
        (
            "sortField",
            match sort {
                "newest" => "11",
                "updated" => "3",
                "relevance" => "1",
                _ => "6",
            }
            .into(),
        ),
        ("sortOrder", "desc".into()),
        ("pageSize", limit.to_string()),
        ("index", offset.to_string()),
    ];
    if !mc.is_empty() {
        q.push(("gameVersion", mc.to_string()));
    }
    if loader_applies(kind, loader) {
        q.push(("modLoaderType", cf_loader_id(loader)?.into()));
    }
    Ok(q)
}

/// Weryfikacja wyniku CurseForge po `latestFilesIndexes` (wersja gry + loader najnowszych plików).
pub(crate) fn cf_hit_matches(m: &Value, kind: &str, mc: &str, loader: &str) -> bool {
    let Some(idx) = m["latestFilesIndexes"].as_array().filter(|a| !a.is_empty()) else {
        return true;
    };
    if !mc.is_empty() && !idx.iter().any(|i| i["gameVersion"].as_str() == Some(mc)) {
        return false;
    }
    if loader_applies(kind, loader) {
        let Ok(id) = cf_loader_id(loader) else { return false };
        let id: u64 = id.parse().unwrap_or(0);
        // jeśli wpisy w ogóle nie podają loadera (np. część modpacków), nie mamy podstaw do odrzucenia
        if idx.iter().any(|i| i["modLoader"].as_u64().is_some()) {
            return idx
                .iter()
                .any(|i| i["modLoader"].as_u64() == Some(id) && (mc.is_empty() || i["gameVersion"].as_str() == Some(mc)));
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
async fn curseforge_search(
    client: &reqwest::Client,
    kind: &str,
    query: &str,
    mc: &str,
    loader: &str,
    sort: &str,
    offset: u32,
    limit: u32,
) -> Result<Vec<ModHit>> {
    let q = cf_query(kind, query, mc, loader, sort, offset, limit)?;
    let v = cf_get(client, "/mods/search", &q).await?;
    Ok(v["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|m| cf_hit_matches(m, kind, mc, loader))
                .map(|m| ModHit {
                    source: "curseforge",
                    project_id: m["id"].as_u64().unwrap_or(0).to_string(),
                    title: str_of(m, "name"),
                    description: str_of(m, "summary"),
                    icon_url: m["logo"]["thumbnailUrl"].as_str().filter(|s| !s.is_empty()).map(String::from),
                    downloads: m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
                    author: m["authors"][0]["name"].as_str().unwrap_or_default().to_string(),
                    updated: str_of(m, "dateModified"),
                    loaders: cf_loaders(m),
                    game_versions: cf_game_versions(m),
                    categories: m["categories"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|c| c["name"].as_str().map(String::from))
                        .collect(),
                })
                .collect()
        })
        .unwrap_or_default())
}

// ---------- instalacja pojedynczej treści ----------

pub async fn install_content(
    client: &reqwest::Client,
    source: &str,
    kind: &str,
    inst: &Instance,
    project: &str,
    version_id: Option<&str>,
) -> Result<InstallResult> {
    require_modded(inst, kind)?;
    match source {
        "modrinth" => modrinth_install(client, kind, inst, project, version_id).await,
        "curseforge" => curseforge_install(client, kind, inst, project, version_id).await,
        _ => bail!("Nieznane źródło: {source}"),
    }
}

async fn modrinth_install(
    client: &reqwest::Client,
    kind: &str,
    inst: &Instance,
    project: &str,
    version_id: Option<&str>,
) -> Result<InstallResult> {
    let dir = target_dir(inst, kind)?;
    let mut res = InstallResult { installed: vec![], skipped: vec![] };
    let mut visited = HashSet::new();
    let mut stack = vec![(project.to_string(), true)];

    while let Some((pid, top)) = stack.pop() {
        if !visited.insert(pid.clone()) || visited.len() > 40 {
            continue;
        }
        let picked;
        let versions;
        let ver_opt = match version_id.filter(|_| top) {
            Some(vid) => {
                picked = mr_get(client, &format!("/version/{vid}"), &[]).await?;
                Some(&picked)
            }
            None => {
                let mut q = vec![("game_versions", json!([inst.mc_version]).to_string())];
                if kind == "mod" {
                    q.push(("loaders", json!([inst.loader]).to_string()));
                }
                versions = mr_get(client, &format!("/project/{pid}/version"), &q).await?;
                versions.as_array().and_then(|a| a.first())
            }
        };
        let Some(ver) = ver_opt else {
            if top {
                bail!("Brak wersji zgodnej z Minecraftem {} ({})", inst.mc_version, inst.loader);
            }
            res.skipped.push(format!("{pid} (brak zgodnej wersji)"));
            continue;
        };
        let files = ver["files"].as_array().cloned().unwrap_or_default();
        let Some(file) = files.iter().find(|f| f["primary"].as_bool() == Some(true)).or(files.first()) else {
            res.skipped.push(format!("{pid} (brak plików)"));
            continue;
        };
        let name = safe_filename(kind, file["filename"].as_str().unwrap_or_default())?;
        download(
            client,
            &Job {
                url: str_of(file, "url"),
                path: dir.join(&name),
                sha1: file["hashes"]["sha1"].as_str().map(String::from),
                size: file["size"].as_u64(),
            },
        )
        .await?;
        res.installed.push(name);

        if kind != "mod" {
            continue;
        }
        for dep in ver["dependencies"].as_array().into_iter().flatten() {
            if dep["dependency_type"].as_str() != Some("required") {
                continue;
            }
            let dep_pid = match (dep["project_id"].as_str(), dep["version_id"].as_str()) {
                (Some(p), _) => Some(p.to_string()),
                (None, Some(v)) => mr_get(client, &format!("/version/{v}"), &[])
                    .await
                    .ok()
                    .and_then(|x| x["project_id"].as_str().map(String::from)),
                _ => None,
            };
            if let Some(p) = dep_pid {
                stack.push((p, false));
            }
        }
    }
    Ok(res)
}

async fn curseforge_install(
    client: &reqwest::Client,
    kind: &str,
    inst: &Instance,
    project: &str,
    version_id: Option<&str>,
) -> Result<InstallResult> {
    let dir = target_dir(inst, kind)?;
    let mut res = InstallResult { installed: vec![], skipped: vec![] };
    let mut visited = HashSet::new();
    let mut stack = vec![(project.to_string(), true)];

    while let Some((pid, top)) = stack.pop() {
        if !visited.insert(pid.clone()) || visited.len() > 40 {
            continue;
        }
        let files = match version_id.filter(|_| top) {
            Some(fid) => {
                let v = cf_get(client, &format!("/mods/{pid}/files/{fid}"), &[]).await?;
                vec![v["data"].clone()]
            }
            None => {
                let mut q = vec![("gameVersion", inst.mc_version.clone()), ("pageSize", "10".into())];
                if kind == "mod" {
                    q.push(("modLoaderType", cf_loader_id(&inst.loader)?.into()));
                }
                let v = cf_get(client, &format!("/mods/{pid}/files"), &q).await?;
                v["data"].as_array().cloned().unwrap_or_default()
            }
        };
        let Some(file) = files.iter().find(|f| f["downloadUrl"].as_str().is_some_and(|u| !u.is_empty())) else {
            let msg = if files.is_empty() {
                "brak zgodnej wersji"
            } else {
                "autor zablokował pobieranie przez API – pobierz ręcznie ze strony CurseForge"
            };
            if top {
                bail!("{msg}");
            }
            res.skipped.push(format!("{pid} ({msg})"));
            continue;
        };
        let name = safe_filename(kind, file["fileName"].as_str().unwrap_or_default())?;
        let sha1 = file["hashes"]
            .as_array()
            .and_then(|h| h.iter().find(|x| x["algo"].as_u64() == Some(1)))
            .and_then(|x| x["value"].as_str())
            .map(String::from);
        download(
            client,
            &Job {
                url: str_of(file, "downloadUrl"),
                path: dir.join(&name),
                sha1,
                size: file["fileLength"].as_u64(),
            },
        )
        .await?;
        res.installed.push(name);

        if kind != "mod" {
            continue;
        }
        for dep in file["dependencies"].as_array().into_iter().flatten() {
            if dep["relationType"].as_u64() == Some(3) {
                if let Some(id) = dep["modId"].as_u64() {
                    stack.push((id.to_string(), false));
                }
            }
        }
    }
    Ok(res)
}

// ---------- modpacki ----------

pub(crate) const PACK_COLORS: [&str; 6] = ["#3b82f6", "#a855f7", "#22c55e", "#f97316", "#06b6d4", "#ec4899"];

fn loader_from_id(id: &str) -> Result<&'static str> {
    if id.starts_with("fabric") {
        Ok("fabric")
    } else if id.starts_with("neoforge") {
        Ok("neoforge")
    } else if id.starts_with("forge") {
        Ok("forge")
    } else {
        bail!("Loader modpacka ({id}) nie jest obsługiwany – wspierane: Fabric, Forge i NeoForge")
    }
}

fn read_zip_text(zip_path: &Path, name: &str) -> Result<String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(zip_path)?)?;
    let mut f = zip.by_name(name).with_context(|| format!("w paczce brak pliku {name}"))?;
    let mut s = String::new();
    f.read_to_string(&mut s)?;
    Ok(s)
}

/// Kopiuje pliki z podkatalogów `prefixes` archiwum do katalogu instancji.
fn extract_overrides(zip_path: &Path, dest: &Path, prefixes: &[String]) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(zip_path)?)?;
    let mut budget = crate::net::Budget::new(50_000, 4 * 1024 * 1024 * 1024);
    for i in 0..zip.len() {
        let mut e = zip.by_index(i)?;
        if e.is_dir() || e.is_symlink() {
            continue;
        }
        budget.entry()?;
        let Ok(name) = e.name().map(|n| n.into_owned()) else { continue };
        let Some(rest) = prefixes.iter().find_map(|p| name.strip_prefix(p.as_str())) else {
            continue;
        };
        let Ok(rel) = sanitize_rel(rest) else { continue };
        std::fs::create_dir_all(dest)?;
        let out = crate::fsutil::safe_join_create(dest, &rel)?;
        budget.copy(&mut e, &mut crate::fsutil::create_regular(&out)?)?;
    }
    Ok(())
}

pub async fn install_modpack(
    app: &AppHandle,
    client: &reqwest::Client,
    source: &str,
    project: &str,
    version_id: Option<&str>,
) -> Result<Instance> {
    let tmp = paths::tmp_dir();
    tokio::fs::create_dir_all(&tmp).await?;
    let pack_path = tmp.join(format!("pack-{}.zip", project.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>()));

    let result = match source {
        "modrinth" => modrinth_modpack(app, client, project, version_id, &pack_path).await,
        "curseforge" => curseforge_modpack(app, client, project, version_id, &pack_path).await,
        "ftb" => crate::ftb::install_modpack(app, client, project, version_id).await,
        _ => Err(anyhow!("Nieznane źródło: {source}")),
    };
    let _ = tokio::fs::remove_file(&pack_path).await;
    result
}

async fn modrinth_modpack(
    app: &AppHandle,
    client: &reqwest::Client,
    project: &str,
    version_id: Option<&str>,
    pack: &Path,
) -> Result<Instance> {
    let versions;
    let picked;
    let ver = match version_id {
        Some(vid) => {
            picked = mr_get(client, &format!("/version/{vid}"), &[]).await?;
            &picked
        }
        None => {
            versions = mr_get(client, &format!("/project/{project}/version"), &[]).await?;
            versions.as_array().and_then(|a| a.first()).ok_or_else(|| anyhow!("Modpack nie ma żadnej wersji"))?
        }
    };
    let files = ver["files"].as_array().cloned().unwrap_or_default();
    let file = files
        .iter()
        .find(|f| f["filename"].as_str().is_some_and(|n| n.ends_with(".mrpack")))
        .or(files.first())
        .ok_or_else(|| anyhow!("Brak pliku .mrpack"))?;
    log(app, "launcher", format!("Modpack: pobieram {}", str_of(file, "filename")));
    let _ = tokio::fs::remove_file(pack).await;
    download(
        client,
        &Job {
            url: str_of(file, "url"),
            path: pack.to_path_buf(),
            sha1: file["hashes"]["sha1"].as_str().map(String::from),
            size: None,
        },
    )
    .await?;

    let p = pack.to_path_buf();
    let index: Value = serde_json::from_str(
        &tauri::async_runtime::spawn_blocking(move || read_zip_text(&p, "modrinth.index.json"))
            .await
            .map_err(|e| anyhow!("{e}"))??,
    )?;

    let deps = &index["dependencies"];
    let mc = deps["minecraft"].as_str().ok_or_else(|| anyhow!("Brak wersji Minecrafta w modpacku"))?.to_string();
    let (loader, loader_version) = if let Some(v) = deps.get("fabric-loader") {
        ("fabric", v.as_str().map(String::from))
    } else if let Some(v) = deps.get("neoforge") {
        ("neoforge", v.as_str().map(String::from))
    } else if let Some(v) = deps.get("forge") {
        ("forge", v.as_str().map(String::from))
    } else {
        bail!("Loader modpacka nie jest obsługiwany – wspierane: Fabric, Forge i NeoForge");
    };
    let name = index["name"].as_str().unwrap_or("Modpack").to_string();
    let inst = instances::create(NewInstance {
        name: name.chars().take(40).collect(),
        mc_version: mc,
        loader: loader.into(),
        loader_version,
        color: PACK_COLORS[project.len() % PACK_COLORS.len()].into(),
        icon: "package".into(),
    })?;

    let work = async {
        let root = instances::dir(&inst.id)?;
        let mut jobs = Vec::new();
        for f in index["files"].as_array().into_iter().flatten() {
            if f["env"]["client"].as_str() == Some("unsupported") {
                continue;
            }
            let rel = sanitize_rel(f["path"].as_str().unwrap_or_default())?;
            let Some(url) = f["downloads"][0].as_str() else { continue };
            crate::net::check_mrpack_url(url).with_context(|| format!("plik {} w paczce", rel.display()))?;
            jobs.push(Job {
                url: url.to_string(),
                path: root.join(rel),
                sha1: f["hashes"]["sha1"].as_str().map(String::from),
                size: f["fileSize"].as_u64(),
            });
        }
        // Pliki, których nie da się pobrać (404/403, zablokowany host), nie przerywają instalacji.
        let failed = run_jobs_lenient(app, client, "Modpack: pliki", jobs).await;
        let (p, dest) = (pack.to_path_buf(), root.clone());
        if !failed.is_empty() {
            let shas: Vec<String> = failed.iter().filter_map(|(j, _)| j.sha1.clone()).collect();
            let names = modrinth_names(client, &shas).await;
            let list: Vec<MissingFile> = failed
                .iter()
                .enumerate()
                .map(|(i, (j, e))| {
                    let rel = j.path.strip_prefix(&root).unwrap_or(&j.path).to_string_lossy().replace('\\', "/");
                    let fname = rel.rsplit('/').next().unwrap_or(&rel).to_string();
                    log(app, "launcher", format!("⚠ nie udało się pobrać {fname}: {e}"));
                    let known = j.sha1.as_ref().and_then(|h| names.get(h));
                    MissingFile {
                        mod_id: 0,
                        file_id: i as u64 + 1,
                        mod_name: known.map(|k| k.0.clone()).unwrap_or_else(|| fname.clone()),
                        slug: known.map(|k| k.1.clone()),
                        file_name: fname,
                        url: j.url.clone(),
                        sha1: j.sha1.clone(),
                        origin: "modrinth".into(),
                        rel_path: Some(rel),
                    }
                })
                .collect();
            write_missing(&inst.id, &list)?;
        }
        tauri::async_runtime::spawn_blocking(move || {
            extract_overrides(&p, &dest, &["overrides/".into(), "client-overrides/".into()])
        })
        .await
        .map_err(|e| anyhow!("{e}"))??;
        anyhow::Ok(())
    }
    .await;
    if let Err(e) = work {
        let _ = instances::delete(&inst.id);
        return Err(e);
    }
    log(app, "launcher", format!("Modpack „{}” zainstalowany jako nowy profil", inst.name));
    Ok(inst)
}

async fn curseforge_modpack(
    app: &AppHandle,
    client: &reqwest::Client,
    project: &str,
    version_id: Option<&str>,
    pack: &Path,
) -> Result<Instance> {
    let main = match version_id.and_then(|v| v.parse::<u64>().ok()) {
        Some(v) => v,
        None => {
            let m = cf_get(client, &format!("/mods/{project}"), &[]).await?;
            m["data"]["mainFileId"].as_u64().ok_or_else(|| anyhow!("Modpack nie ma pliku głównego"))?
        }
    };
    let f = cf_get(client, &format!("/mods/{project}/files/{main}"), &[]).await?;
    let url = f["data"]["downloadUrl"]
        .as_str()
        .filter(|u| !u.is_empty())
        .ok_or_else(|| anyhow!("Autor zablokował pobieranie tego modpacka przez API – pobierz go ręcznie"))?;
    log(app, "launcher", format!("Modpack: pobieram {}", str_of(&f["data"], "fileName")));
    let _ = tokio::fs::remove_file(pack).await;
    download(client, &Job { url: url.to_string(), path: pack.to_path_buf(), sha1: None, size: None }).await?;
    curseforge_from_zip(app, client, pack, project).await
}

/// Plik modpacka, którego API nie pozwala pobrać automatycznie.
#[derive(Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MissingFile {
    pub mod_id: u64,
    pub file_id: u64,
    pub file_name: String,
    /// Strona pliku na CurseForge (do ręcznego pobrania).
    pub url: String,
    pub mod_name: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    /// Źródło paczki: "curseforge" | "modrinth".
    #[serde(default = "origin_cf")]
    pub origin: String,
    /// Ścieżka docelowa względem katalogu instancji (domyślnie `mods/<file_name>`).
    #[serde(default)]
    pub rel_path: Option<String>,
}

fn origin_cf() -> String {
    "curseforge".into()
}

impl MissingFile {
    fn target(&self, root: &Path, file_name: &str) -> PathBuf {
        match self.rel_path.as_deref().and_then(|p| sanitize_rel(p).ok()) {
            Some(rel) => root.join(rel),
            None => root.join("mods").join(file_name),
        }
    }
}

const MISSING_FILE: &str = "missing-files.json";

pub fn read_missing(inst_id: &str) -> Vec<MissingFile> {
    instances::dir(inst_id)
        .ok()
        .and_then(|d| std::fs::read(d.join(MISSING_FILE)).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn write_missing(inst_id: &str, list: &[MissingFile]) -> Result<()> {
    let p = instances::dir(inst_id)?.join(MISSING_FILE);
    if list.is_empty() {
        let _ = std::fs::remove_file(p);
    } else {
        crate::fsutil::write_atomic(&p, serde_json::to_vec_pretty(list)?)?;
    }
    Ok(())
}

/// Szuka brakujących plików w katalogu Pobrane (także `nazwa (1).jar`), kopiuje je do `mods/`
/// i zwraca listę, która nadal czeka na ręczne pobranie.
pub fn scan_downloads(inst_id: &str) -> Result<Vec<MissingFile>> {
    let mut list = read_missing(inst_id);
    if list.is_empty() {
        return Ok(list);
    }
    let Some(dl) = dirs::download_dir() else { return Ok(list) };
    let root = instances::dir(inst_id)?;
    let entries: Vec<String> = std::fs::read_dir(&dl)
        .map(|r| r.flatten().filter_map(|e| e.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    list.retain(|m| {
        let Ok(safe) = safe_filename("mod", m.file_name.rsplit('/').next().unwrap_or(&m.file_name)) else { return false };
        let (stem, ext) = safe.rsplit_once('.').unwrap_or((safe.as_str(), "jar"));
        let found = entries.iter().find(|n| {
            **n == safe
                || (n.starts_with(&format!("{stem} (")) && n.ends_with(&format!(").{ext}")))
        });
        match found {
            Some(n) if copy_into(&dl.join(n), &m.target(&root, &safe)) => false,
            _ => true,
        }
    });
    write_missing(inst_id, &list)?;
    Ok(list)
}

/// SHA-1 pliku → (tytuł, slug) projektu na Modrinth (best effort).
async fn modrinth_names(client: &reqwest::Client, shas: &[String]) -> std::collections::HashMap<String, (String, String)> {
    let mut out = std::collections::HashMap::new();
    if shas.is_empty() {
        return out;
    }
    let Ok(r) = client.post(format!("{MR}/version_files")).json(&json!({ "hashes": shas, "algorithm": "sha1" })).send().await else { return out };
    let vf: Value = r.json().await.unwrap_or(Value::Null);
    let pids: Vec<String> = vf.as_object().into_iter().flatten().filter_map(|(_, v)| v["project_id"].as_str().map(String::from)).collect::<HashSet<_>>().into_iter().collect();
    if pids.is_empty() {
        return out;
    }
    let Ok(projects) = mr_get(client, "/projects", &[("ids", json!(pids).to_string())]).await else { return out };
    for sha in shas {
        let pid = vf[sha]["project_id"].as_str();
        let p = projects.as_array().and_then(|a| a.iter().find(|p| p["id"].as_str() == pid));
        if let Some(p) = p {
            out.insert(sha.clone(), (str_of(p, "title"), str_of(p, "slug")));
        }
    }
    out
}

/// Dopełnia brakujące pliki wyszukując je na CurseForge (slug lub dokładna nazwa, wersja MC i loader
/// instancji). Gdy autor zablokował pobieranie, zostawia link do strony pliku (z wykrywaniem w Pobranych).
pub async fn fill_from_curseforge(app: &AppHandle, client: &reqwest::Client, inst_id: &str) -> Result<Vec<MissingFile>> {
    let inst = instances::get(inst_id)?;
    let mut list = read_missing(inst_id);
    if list.is_empty() {
        return Ok(list);
    }
    let root = instances::dir(inst_id)?;
    let loader_id = cf_loader_id(&inst.loader).ok();
    let mut jobs = Vec::new();
    let mut done: HashSet<u64> = HashSet::new();
    let mut job_ids: Vec<(PathBuf, u64)> = Vec::new();
    let mut updates: Vec<(u64, String, String)> = Vec::new(); // (file_id, nowa nazwa pliku, nowy url)

    for m in &list {
        let class = match m.rel_path.as_deref() {
            Some(p) if p.starts_with("resourcepacks/") => "12",
            Some(p) if p.starts_with("shaderpacks/") => "6552",
            _ => "6",
        };
        let mut base: Vec<(&str, String)> = vec![("gameId", CF_GAME_MINECRAFT.into()), ("classId", class.into()), ("pageSize", "10".into())];
        if class == "6" {
            if let Some(l) = loader_id {
                base.push(("modLoaderType", l.into()));
            }
        }
        // 1) dokładny slug, 2) wyszukiwanie po nazwie z dokładnym dopasowaniem tytułu
        let mut hit: Option<Value> = None;
        if let Some(slug) = m.slug.as_ref().filter(|s| !s.is_empty()) {
            let mut q = base.clone();
            q.push(("slug", slug.clone()));
            hit = cf_get(client, "/mods/search", &q).await?["data"].as_array().and_then(|a| a.first().cloned());
        }
        if hit.is_none() {
            let mut q = base.clone();
            q.push(("searchFilter", m.mod_name.clone()));
            let found = cf_get(client, "/mods/search", &q).await?;
            let want = norm(&m.mod_name);
            hit = found["data"].as_array().and_then(|a| {
                a.iter().find(|h| norm(h["name"].as_str().unwrap_or("")) == want || (!want.is_empty() && norm(h["slug"].as_str().unwrap_or("")) == want)).cloned()
            });
        }
        let Some(hit) = hit else { continue };
        // najlepszy plik dla wersji MC i loadera (release > beta > alpha)
        let idx = hit["latestFilesIndexes"].as_array().and_then(|a| {
            a.iter()
                .filter(|i| i["gameVersion"].as_str() == Some(inst.mc_version.as_str()))
                .filter(|i| class != "6" || loader_id.is_none() || i["modLoader"].as_u64().map(|x| x.to_string()).as_deref() == loader_id)
                .min_by_key(|i| i["releaseType"].as_u64().unwrap_or(9))
                .cloned()
        });
        let (Some(idx), Some(mod_id)) = (idx, hit["id"].as_u64()) else { continue };
        let Some(file_id) = idx["fileId"].as_u64() else { continue };
        let file = cf_get(client, &format!("/mods/{mod_id}/files/{file_id}"), &[]).await?;
        let f = &file["data"];
        let fname = str_of(f, "fileName");
        match f["downloadUrl"].as_str().filter(|u| !u.is_empty()) {
            Some(url) => {
                let Ok(safe) = safe_filename("mod", &fname) else { continue };
                let path = m.target(&root, &safe);
                job_ids.push((path.clone(), m.file_id));
                jobs.push(Job {
                    url: url.into(),
                    path,
                    sha1: f["hashes"].as_array().and_then(|h| h.iter().find(|x| x["algo"].as_u64() == Some(1))).and_then(|x| x["value"].as_str()).map(String::from),
                    size: f["fileLength"].as_u64(),
                });
                done.insert(m.file_id);
            }
            None => {
                // zablokowane przez autora: link do ręcznego pobrania + wykrywanie w Pobranych
                let site = hit["links"]["websiteUrl"].as_str().filter(|u| u.starts_with("https://www.curseforge.com/")).map(|u| format!("{}/files/{file_id}", u.trim_end_matches('/')));
                updates.push((m.file_id, fname, site.unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/mc-mods/{mod_id}"))));
            }
        }
    }

    if !jobs.is_empty() {
        log(app, "launcher", format!("CurseForge: pobieram {} brakujących plików", jobs.len()));
        for (j, e) in run_jobs_lenient(app, client, "CurseForge: brakujące pliki", jobs).await {
            log(app, "launcher", format!("⚠ {}: {e}", j.url));
            // nieudane zostają na liście
            if let Some((_, id)) = job_ids.iter().find(|(p, _)| *p == j.path) {
                done.remove(id);
            }
        }
    }
    for m in list.iter_mut() {
        if let Some((_, name, url)) = updates.iter().find(|u| u.0 == m.file_id) {
            m.file_name = name.clone();
            m.url = url.clone();
            m.origin = "curseforge".into();
            if let Some(rel) = m.rel_path.as_mut() {
                if let Some((dir, _)) = rel.rsplit_once('/') {
                    *rel = format!("{dir}/{name}");
                }
            }
        }
    }
    list.retain(|m| !done.contains(&m.file_id));
    write_missing(inst_id, &list)?;
    Ok(list)
}

fn copy_into(from: &Path, to: &Path) -> bool {
    if let Some(p) = to.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::copy(from, to).is_ok()
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// Szuka brakujących plików modpacka na Modrinth (najpierw po skrócie SHA-1 dokładnego pliku,
/// potem po nazwie/slugu z zgodną wersją MC i loaderem) i pobiera je do `mods/`.
/// Zwraca listę, której nie udało się znaleźć.
pub async fn fill_from_modrinth(app: &AppHandle, client: &reqwest::Client, inst_id: &str) -> Result<Vec<MissingFile>> {
    let inst = instances::get(inst_id)?;
    let mut list = read_missing(inst_id);
    if list.is_empty() {
        return Ok(list);
    }
    let root = instances::dir(inst_id)?;
    let mods = root.join("mods");
    let loader = inst.loader.as_str();
    let mut jobs = Vec::new();
    let mut done: HashSet<u64> = HashSet::new();

    // 1) dokładne dopasowanie po SHA-1
    let hashes: Vec<&String> = list.iter().filter_map(|m| m.sha1.as_ref()).collect();
    let mut by_hash = Value::Null;
    if !hashes.is_empty() {
        if let Ok(r) = client.post(format!("{MR}/version_files")).json(&json!({ "hashes": hashes, "algorithm": "sha1" })).send().await {
            by_hash = r.json().await.unwrap_or(Value::Null);
        }
    }
    for m in &list {
        let ver = m.sha1.as_ref().and_then(|h| by_hash.get(h));
        let file = ver.and_then(|v| v["files"].as_array()).and_then(|fs| {
            fs.iter().find(|f| f["hashes"]["sha1"].as_str() == m.sha1.as_deref()).or(fs.first())
        });
        if let Some(f) = file {
            if let (Some(url), Ok(name)) = (f["url"].as_str(), safe_filename("mod", f["filename"].as_str().unwrap_or(&m.file_name))) {
                jobs.push(Job { url: url.into(), path: m.target(&root, &name), sha1: f["hashes"]["sha1"].as_str().map(String::from), size: f["size"].as_u64() });
                done.insert(m.file_id);
            }
        }
    }

    // 2) wyszukiwanie po nazwie/slugu
    for m in &list {
        if done.contains(&m.file_id) {
            continue;
        }
        let facets = json!([["project_type:mod"], [format!("versions:{}", inst.mc_version)], [format!("categories:{loader}")]]).to_string();
        let found = match mr_get(client, "/search", &[("query", m.mod_name.clone()), ("facets", facets), ("limit", "8".into())]).await {
            Ok(v) => v,
            Err(_) => continue,
        };
        let want = [norm(&m.mod_name), m.slug.as_deref().map(norm).unwrap_or_default()];
        let hit = found["hits"].as_array().and_then(|a| {
            a.iter().find(|h| {
                let (t, s) = (norm(h["title"].as_str().unwrap_or("")), norm(h["slug"].as_str().unwrap_or("")));
                want.iter().any(|w| !w.is_empty() && (*w == t || *w == s))
            })
        });
        let Some(pid) = hit.and_then(|h| h["project_id"].as_str()) else { continue };
        let Ok(vs) = mr_get(
            client,
            &format!("/project/{pid}/version"),
            &[("game_versions", json!([inst.mc_version]).to_string()), ("loaders", json!([loader]).to_string())],
        )
        .await
        else {
            continue;
        };
        let ver = vs.as_array().and_then(|a| a.iter().find(|v| v["version_type"] == "release").or(a.first()));
        let file = ver
            .and_then(|v| v["files"].as_array())
            .and_then(|fs| fs.iter().find(|f| f["primary"].as_bool() == Some(true)).or(fs.first()));
        if let Some(f) = file {
            if let (Some(url), Ok(name)) = (f["url"].as_str(), safe_filename("mod", f["filename"].as_str().unwrap_or(&m.file_name))) {
                jobs.push(Job { url: url.into(), path: m.target(&root, &name), sha1: f["hashes"]["sha1"].as_str().map(String::from), size: f["size"].as_u64() });
                done.insert(m.file_id);
            }
        }
    }

    if !jobs.is_empty() {
        std::fs::create_dir_all(&mods)?;
        log(app, "launcher", format!("Modrinth: pobieram {} brakujących modów", jobs.len()));
        run_jobs(app, client, "Modrinth: brakujące mody", jobs).await?;
    }
    list.retain(|m| !done.contains(&m.file_id));
    write_missing(inst_id, &list)?;
    Ok(list)
}

/// Instaluje modpack CurseForge z lokalnego archiwum `.zip` (manifest.json + overrides/).
pub async fn install_curseforge_zip(app: &AppHandle, client: &reqwest::Client, path: &Path) -> Result<Instance> {
    let key = path.file_stem().and_then(|s| s.to_str()).unwrap_or("local").to_string();
    curseforge_from_zip(app, client, path, &key).await
}

async fn curseforge_from_zip(app: &AppHandle, client: &reqwest::Client, pack: &Path, project: &str) -> Result<Instance> {
    let p = pack.to_path_buf();
    let manifest: Value = serde_json::from_str(
        &tauri::async_runtime::spawn_blocking(move || read_zip_text(&p, "manifest.json"))
            .await
            .map_err(|e| anyhow!("{e}"))?
            .context("To nie jest modpack CurseForge (brak manifest.json)")?,
    )?;
    let mc = manifest["minecraft"]["version"].as_str().ok_or_else(|| anyhow!("Brak wersji Minecrafta"))?.to_string();
    let loaders = manifest["minecraft"]["modLoaders"].as_array().cloned().unwrap_or_default();
    let primary = loaders
        .iter()
        .find(|l| l["primary"].as_bool() == Some(true))
        .or(loaders.first())
        .and_then(|l| l["id"].as_str())
        .ok_or_else(|| anyhow!("Brak loadera w modpacku"))?;
    let loader = loader_from_id(primary)?;
    let loader_version = primary
        .split_once('-')
        .map(|x| x.1.to_string())
        .filter(|v| v.chars().next().is_some_and(|c| c.is_ascii_digit()));
    let name = manifest["name"].as_str().unwrap_or("Modpack").to_string();
    let overrides = format!("{}/", manifest["overrides"].as_str().unwrap_or("overrides"));

    let inst = instances::create(NewInstance {
        name: name.chars().take(40).collect(),
        mc_version: mc,
        loader: loader.into(),
        loader_version,
        color: PACK_COLORS[project.len() % PACK_COLORS.len()].into(),
        icon: "package".into(),
    })?;

    let work = async {
        let root = instances::dir(&inst.id)?;
        let ids: Vec<u64> = manifest["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["fileID"].as_u64())
            .collect();
        let mut jobs = Vec::new();
        let mut missing: Vec<(u64, u64, String, Option<String>)> = Vec::new();
        for chunk in ids.chunks(100) {
            let v: Value = client
                .post(format!("{CF}/mods/files"))
                .header("x-api-key", cf_key()?)
                .header("User-Agent", CF_UA)
                .header("Accept", "application/json")
                .json(&json!({ "fileIds": chunk }))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            for f in v["data"].as_array().into_iter().flatten() {
                let (Some(url), Some(fname)) = (f["downloadUrl"].as_str().filter(|u| !u.is_empty()), f["fileName"].as_str()) else {
                    log(app, "launcher", format!("⚠ plik {} wymaga ręcznego pobrania (zablokowany przez autora)", str_of(f, "fileName")));
                    let sha1 = f["hashes"]
                        .as_array()
                        .and_then(|h| h.iter().find(|x| x["algo"].as_u64() == Some(1)))
                        .and_then(|x| x["value"].as_str())
                        .map(String::from);
                    missing.push((f["modId"].as_u64().unwrap_or(0), f["id"].as_u64().unwrap_or(0), str_of(f, "fileName"), sha1));
                    continue;
                };
                let Ok(name) = safe_filename("mod", fname) else { continue };
                jobs.push(Job {
                    url: url.to_string(),
                    path: root.join("mods").join(name),
                    sha1: f["hashes"]
                        .as_array()
                        .and_then(|h| h.iter().find(|x| x["algo"].as_u64() == Some(1)))
                        .and_then(|x| x["value"].as_str())
                        .map(String::from),
                    size: f["fileLength"].as_u64(),
                });
            }
        }
        run_jobs(app, client, "Modpack: pliki", jobs).await?;
        if !missing.is_empty() {
            // nazwy i adresy stron brakujących modów (best effort)
            let mod_ids: Vec<u64> = missing.iter().map(|m| m.0).collect::<HashSet<_>>().into_iter().collect();
            let mut info = Value::Null;
            if let Ok(r) = client
                .post(format!("{CF}/mods"))
                .header("x-api-key", cf_key()?)
                .header("User-Agent", CF_UA)
                .header("Accept", "application/json")
                .json(&json!({ "modIds": mod_ids }))
                .send()
                .await
            {
                info = r.json().await.unwrap_or(Value::Null);
            }
            let find = |id: u64| info["data"].as_array().and_then(|a| a.iter().find(|m| m["id"].as_u64() == Some(id))).cloned();
            let list: Vec<MissingFile> = missing
                .iter()
                .map(|(mod_id, file_id, file_name, sha1)| {
                    let m = find(*mod_id);
                    let site = m
                        .as_ref()
                        .and_then(|m| m["links"]["websiteUrl"].as_str())
                        .filter(|u| u.starts_with("https://www.curseforge.com/"))
                        .map(|u| format!("{}/files/{file_id}", u.trim_end_matches('/')))
                        .unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/mc-mods/{mod_id}"));
                    MissingFile {
                        mod_id: *mod_id,
                        file_id: *file_id,
                        file_name: file_name.clone(),
                        url: site,
                        mod_name: m.as_ref().map(|m| str_of(m, "name")).filter(|n| !n.is_empty()).unwrap_or_else(|| file_name.clone()),
                        slug: m.as_ref().map(|m| str_of(m, "slug")).filter(|n| !n.is_empty()),
                        sha1: sha1.clone(),
                        origin: "curseforge".into(),
                        rel_path: None,
                    }
                })
                .collect();
            write_missing(&inst.id, &list)?;
        }
        let (p, dest) = (pack.to_path_buf(), root);
        tauri::async_runtime::spawn_blocking(move || extract_overrides(&p, &dest, &[overrides]))
            .await
            .map_err(|e| anyhow!("{e}"))??;
        anyhow::Ok(())
    }
    .await;
    if let Err(e) = work {
        let _ = instances::delete(&inst.id);
        return Err(e);
    }
    log(app, "launcher", format!("Modpack „{}” zainstalowany jako nowy profil", inst.name));
    Ok(inst)
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    fn has_facet(f: &[Value], needle: &str) -> bool {
        f.iter().any(|v| v[0].as_str() == Some(needle))
    }

    #[test]
    fn modrinth_query_has_version_and_loader() {
        for kind in ["mod", "modpack"] {
            let f = mr_facets(kind, "1.20.1", "neoforge", &[]);
            assert!(has_facet(&f, "versions:1.20.1"), "{kind}");
            assert!(has_facet(&f, "categories:neoforge"), "{kind}");
        }
        // shadery i paczki zasobów: tylko wersja
        let f = mr_facets("shader", "1.20.1", "fabric", &[]);
        assert!(has_facet(&f, "versions:1.20.1"));
        assert!(!has_facet(&f, "categories:fabric"));
        let f = mr_facets("mod", "", "", &["technology".to_string()]);
        assert!(!f.iter().any(|v| v[0].as_str().is_some_and(|s| s.starts_with("versions:"))));
        assert!(has_facet(&f, "categories:technology"));
    }

    #[test]
    fn curseforge_query_has_version_and_numeric_loader() {
        let get = |q: &[(&str, String)], k: &str| q.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        for (loader, id) in [("forge", "1"), ("fabric", "4"), ("quilt", "5"), ("neoforge", "6")] {
            let q = cf_query("mod", "x", "1.21.1", loader, "downloads", 0, 20).unwrap();
            assert_eq!(get(&q, "gameVersion").as_deref(), Some("1.21.1"));
            assert_eq!(get(&q, "modLoaderType").as_deref(), Some(id));
        }
        // modpacki także dostają oba ograniczenia
        let q = cf_query("modpack", "", "1.20.1", "fabric", "downloads", 40, 20).unwrap();
        assert_eq!(get(&q, "gameVersion").as_deref(), Some("1.20.1"));
        assert_eq!(get(&q, "modLoaderType").as_deref(), Some("4"));
        assert_eq!(get(&q, "index").as_deref(), Some("40"));
        // brak filtrów = brak parametrów
        let q = cf_query("mod", "", "", "", "downloads", 0, 20).unwrap();
        assert!(get(&q, "gameVersion").is_none() && get(&q, "modLoaderType").is_none());
    }

    #[test]
    fn modrinth_mismatches_are_dropped() {
        let ok = json!({"versions": ["1.20.1", "1.20.2"], "categories": ["fabric", "technology"]});
        assert!(mr_hit_matches(&ok, "mod", "1.20.1", "fabric"));
        assert!(!mr_hit_matches(&ok, "mod", "1.19.2", "fabric"));
        assert!(!mr_hit_matches(&ok, "mod", "1.20.1", "neoforge"));
        assert!(!mr_hit_matches(&ok, "modpack", "1.20.1", "forge"));
        // shadery nie podlegają filtrowi loadera
        assert!(mr_hit_matches(&json!({"versions": ["1.20.1"], "categories": ["iris"]}), "shader", "1.20.1", "fabric"));
        // brak danych w odpowiedzi nie odrzuca
        assert!(mr_hit_matches(&json!({}), "mod", "1.20.1", "fabric"));
    }

    #[test]
    fn curseforge_mismatches_are_dropped() {
        let m = json!({"latestFilesIndexes": [
            {"gameVersion": "1.20.1", "modLoader": 4},
            {"gameVersion": "1.19.2", "modLoader": 1}
        ]});
        assert!(cf_hit_matches(&m, "mod", "1.20.1", "fabric"));
        assert!(!cf_hit_matches(&m, "mod", "1.20.1", "forge")); // forge tylko dla 1.19.2
        assert!(cf_hit_matches(&m, "mod", "1.19.2", "forge"));
        assert!(!cf_hit_matches(&m, "mod", "1.18.2", ""));
        assert!(!cf_hit_matches(&m, "mod", "", "neoforge"));
        // modpack bez informacji o loaderze nie jest odrzucany z powodu loadera
        let pack = json!({"latestFilesIndexes": [{"gameVersion": "1.20.1"}]});
        assert!(cf_hit_matches(&pack, "modpack", "1.20.1", "fabric"));
        assert!(!cf_hit_matches(&pack, "modpack", "1.2.1", ""));
    }
}
