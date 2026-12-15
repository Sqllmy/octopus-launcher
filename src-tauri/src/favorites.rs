//! Globalna biblioteka ulubionych (mody, shadery, resource packi): `custom/favorites/`.
//! Pozycja to albo skopiowany plik (`favorites/<typ>/<plik>`), albo odwołanie do projektu
//! (źródło + id), które przy zastosowaniu jest instalowane dla wersji i loadera instancji.

use std::path::Path;

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};

use crate::instances::{self, Instance};
use crate::mods;
use crate::paths;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Favorite {
    pub id: String,
    /// "mod" | "shader" | "resourcepack"
    pub kind: String,
    pub name: String,
    /// Plik w bibliotece (dla ulubionych z dysku/instancji).
    #[serde(default)]
    pub file: Option<String>,
    /// Źródło projektu: "modrinth" | "curseforge" | "local".
    pub source: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    /// Obsługiwane wersje Minecrafta (puste = wszystkie).
    #[serde(default)]
    pub mc_versions: Vec<String>,
    /// "fabric" | "forge" | "neoforge" | "quilt" | "any".
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub added: u64,
}

fn index_path() -> std::path::PathBuf {
    paths::favorites_dir().join("library.json")
}

pub fn list() -> Vec<Favorite> {
    std::fs::read(index_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save(l: &[Favorite]) -> Result<()> {
    std::fs::create_dir_all(paths::favorites_dir())?;
    crate::fsutil::write_atomic(&index_path(), serde_json::to_vec_pretty(l)?)?;
    Ok(())
}

fn clean(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in list.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s.len() < 40) {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

fn new_id() -> String {
    format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))
}

fn check_kind(kind: &str) -> Result<&'static str> {
    mods::install_subdir(kind)
}

/// Czy pozycja pasuje do wersji MC i loadera instancji.
pub fn matches(f: &Favorite, inst: &Instance) -> bool {
    let mc_ok = f.mc_versions.is_empty() || f.mc_versions.iter().any(|v| v == &inst.mc_version);
    let loader_ok = f.loaders.is_empty() || f.loaders.iter().any(|l| l == "any" || *l == inst.loader);
    let modded_ok = f.kind != "mod" || inst.loader != "vanilla";
    mc_ok && loader_ok && modded_ok
}

/// Dodaje do ulubionych plik z katalogu instancji (kopiuje do biblioteki).
pub fn add_from_file(instance_id: &str, kind: &str, file: &str, name: &str, mc_versions: Vec<String>, loaders: Vec<String>) -> Result<Favorite> {
    let sub = check_kind(kind)?;
    let plain = mods::plain_name(file)?;
    let src = instances::dir(instance_id)?.join(sub).join(plain);
    if !src.is_file() {
        bail!("Plik nie istnieje (foldery nie mogą być ulubionymi)");
    }
    let stored = plain.trim_end_matches(".disabled").to_string();
    let dest_dir = paths::favorites_dir().join(sub);
    std::fs::create_dir_all(&dest_dir)?;
    let dest = dest_dir.join(&stored);
    if !dest.exists() {
        std::fs::copy(&src, &dest)?;
    }
    let mut l = list();
    if let Some(e) = l.iter_mut().find(|f| f.file.as_deref() == Some(stored.as_str()) && f.kind == kind) {
        e.mc_versions = clean(mc_versions);
        e.loaders = clean(loaders);
        let r = e.clone();
        save(&l)?;
        return Ok(r);
    }
    let fav = Favorite {
        id: new_id(),
        kind: kind.into(),
        name: if name.trim().is_empty() { stored.clone() } else { name.trim().chars().take(80).collect() },
        file: Some(stored),
        source: "local".into(),
        project_id: None,
        icon_url: None,
        mc_versions: clean(mc_versions),
        loaders: clean(loaders),
        added: now(),
    };
    l.push(fav.clone());
    save(&l)?;
    Ok(fav)
}

#[allow(clippy::too_many_arguments)]
pub fn add_project(source: &str, kind: &str, project_id: &str, name: &str, icon_url: Option<String>, mc_versions: Vec<String>, loaders: Vec<String>) -> Result<Favorite> {
    check_kind(kind)?;
    if source != "modrinth" && source != "curseforge" {
        bail!("Nieobsługiwane źródło: {source}");
    }
    let mut l = list();
    if let Some(e) = l.iter_mut().find(|f| f.source == source && f.kind == kind && f.project_id.as_deref() == Some(project_id)) {
        e.mc_versions = clean(mc_versions);
        e.loaders = clean(loaders);
        let r = e.clone();
        save(&l)?;
        return Ok(r);
    }
    let fav = Favorite {
        id: new_id(),
        kind: kind.into(),
        name: name.trim().chars().take(80).collect(),
        file: None,
        source: source.into(),
        project_id: Some(project_id.into()),
        icon_url,
        mc_versions: clean(mc_versions),
        loaders: clean(loaders),
        added: now(),
    };
    l.push(fav.clone());
    save(&l)?;
    Ok(fav)
}

pub fn update(id: &str, name: &str, mc_versions: Vec<String>, loaders: Vec<String>) -> Result<()> {
    let mut l = list();
    let e = l.iter_mut().find(|f| f.id == id).ok_or_else(|| anyhow!("Nie znaleziono ulubionej pozycji"))?;
    if !name.trim().is_empty() {
        e.name = name.trim().chars().take(80).collect();
    }
    e.mc_versions = clean(mc_versions);
    e.loaders = clean(loaders);
    save(&l)
}

pub fn remove(id: &str) -> Result<()> {
    let mut l = list();
    let Some(pos) = l.iter().position(|f| f.id == id) else { return Ok(()) };
    let f = l.remove(pos);
    if let (Some(file), Ok(sub)) = (&f.file, check_kind(&f.kind)) {
        // plik usuwamy, tylko jeśli nie używa go inna pozycja
        if !l.iter().any(|o| o.file.as_ref() == Some(file) && o.kind == f.kind) {
            let _ = std::fs::remove_file(paths::favorites_dir().join(sub).join(file));
        }
    }
    save(&l)
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Serialize, Default)]
pub struct ApplyResult {
    pub copied: Vec<String>,
    pub installed: Vec<String>,
    pub skipped: Vec<String>,
    pub failed: Vec<String>,
}

fn matches_for(f: &Favorite, mc: &str, loader: &str) -> bool {
    let mc_ok = f.mc_versions.is_empty() || f.mc_versions.iter().any(|v| v == mc);
    let loader_ok = f.loaders.is_empty() || f.loaders.iter().any(|l| l == "any" || l == loader);
    mc_ok && loader_ok && (f.kind != "mod" || loader != "vanilla")
}

/// Rejestr zastosowanych ulubionych w instancji (id → pliki `podkatalog/nazwa`), by pomijać duplikaty.
fn applied_path(inst: &Instance) -> Result<std::path::PathBuf> {
    Ok(instances::dir(&inst.id)?.join("applied-favorites.json"))
}

fn load_applied(inst: &Instance) -> std::collections::HashMap<String, Vec<String>> {
    applied_path(inst).ok().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn still_there(inst: &Instance, rel: &str) -> bool {
    let Ok(d) = instances::dir(&inst.id) else { return false };
    let p = d.join(rel);
    p.exists() || std::path::PathBuf::from(format!("{}.disabled", p.display())).exists()
}

/// Kopiuje/instaluje do instancji tylko pasujące ulubione; istniejących plików nie nadpisuje.
pub async fn apply(client: &reqwest::Client, instance_id: &str, kinds: Option<&[String]>) -> Result<ApplyResult> {
    let inst = instances::get(instance_id)?;
    let favs: Vec<Favorite> = list()
        .into_iter()
        .filter(|f| kinds.is_none_or(|k| k.iter().any(|x| x == &f.kind)))
        .collect();
    apply_list(client, &inst, favs).await
}

pub async fn apply_list(client: &reqwest::Client, inst: &Instance, favs: Vec<Favorite>) -> Result<ApplyResult> {
    let mut res = ApplyResult::default();
    let mut applied = load_applied(inst);
    for f in favs.into_iter().filter(|f| matches(f, inst)) {
        if applied.get(&f.id).is_some_and(|files| !files.is_empty() && files.iter().all(|r| still_there(inst, r))) {
            res.skipped.push(f.name.clone());
            continue;
        }
        let sub = check_kind(&f.kind)?;
        match &f.file {
            Some(file) => {
                let src = paths::favorites_dir().join(sub).join(file);
                let dir = mods::target_dir(inst, &f.kind)?;
                let dest = dir.join(file);
                let disabled = dir.join(format!("{file}.disabled"));
                if dest.exists() || disabled.exists() {
                    res.skipped.push(f.name.clone());
                } else if copy(&src, &dest).is_ok() {
                    applied.insert(f.id.clone(), vec![format!("{sub}/{file}")]);
                    res.copied.push(f.name.clone());
                } else {
                    res.failed.push(f.name.clone());
                }
            }
            None => {
                let Some(pid) = f.project_id.as_deref() else { continue };
                match mods::install_content(client, &f.source, &f.kind, inst, pid, None).await {
                    Ok(r) => {
                        applied.insert(f.id.clone(), r.installed.iter().map(|n| format!("{sub}/{n}")).collect());
                        res.installed.extend(r.installed);
                    }
                    Err(_) => res.failed.push(f.name.clone()),
                }
            }
        }
    }
    if let Ok(p) = applied_path(inst) {
        let _ = crate::fsutil::write_atomic(&p, serde_json::to_vec_pretty(&applied)?);
    }
    Ok(res)
}

// ---------- zestawy ulubionych ----------

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FavPack {
    pub id: String,
    pub name: String,
    /// Identyfikatory pozycji z biblioteki ulubionych.
    pub items: Vec<String>,
    #[serde(default)]
    pub created: u64,
}

fn packs_path() -> std::path::PathBuf {
    paths::favorites_dir().join("packs.json")
}

pub fn list_packs() -> Vec<FavPack> {
    std::fs::read(packs_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_packs(l: &[FavPack]) -> Result<()> {
    std::fs::create_dir_all(paths::favorites_dir())?;
    crate::fsutil::write_atomic(&packs_path(), serde_json::to_vec_pretty(l)?)?;
    Ok(())
}

pub fn save_pack(id: Option<String>, name: &str, items: Vec<String>) -> Result<FavPack> {
    let name: String = name.trim().chars().take(60).collect();
    if name.is_empty() {
        bail!("Podaj nazwę zestawu");
    }
    let known: std::collections::HashSet<String> = list().into_iter().map(|f| f.id).collect();
    let mut items: Vec<String> = items.into_iter().filter(|i| known.contains(i)).collect();
    items.dedup();
    let mut l = list_packs();
    let pack = match id.as_deref().and_then(|i| l.iter().position(|p| p.id == i)) {
        Some(pos) => {
            l[pos].name = name;
            l[pos].items = items;
            l[pos].clone()
        }
        None => {
            let p = FavPack { id: new_id(), name, items, created: now() };
            l.push(p.clone());
            p
        }
    };
    save_packs(&l)?;
    Ok(pack)
}

pub fn remove_pack(id: &str) -> Result<()> {
    let mut l = list_packs();
    l.retain(|p| p.id != id);
    save_packs(&l)
}

fn pack_favs(pack_id: &str) -> Result<Vec<Favorite>> {
    let pack = list_packs().into_iter().find(|p| p.id == pack_id).ok_or_else(|| anyhow!("Nie znaleziono zestawu"))?;
    let all = list();
    Ok(pack.items.iter().filter_map(|i| all.iter().find(|f| &f.id == i).cloned()).collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackItem {
    pub fav_id: String,
    pub name: String,
    pub kind: String,
    /// "compatible" (mod) | "universal" (shader / resource pack) | "unsupported"
    pub status: &'static str,
}

/// Zgodność składników zestawu z docelową wersją MC i loaderem.
pub fn preview_pack(pack_id: &str, mc: &str, loader: &str) -> Result<Vec<PackItem>> {
    Ok(pack_favs(pack_id)?
        .into_iter()
        .map(|f| PackItem {
            status: if !matches_for(&f, mc, loader) {
                "unsupported"
            } else if f.kind == "mod" {
                "compatible"
            } else {
                "universal"
            },
            fav_id: f.id,
            name: f.name,
            kind: f.kind,
        })
        .collect())
}

pub async fn apply_pack(client: &reqwest::Client, instance_id: &str, pack_id: &str) -> Result<ApplyResult> {
    let inst = instances::get(instance_id)?;
    apply_list(client, &inst, pack_favs(pack_id)?).await
}

pub async fn create_from_pack(client: &reqwest::Client, pack_id: &str, new: instances::NewInstance) -> Result<(Instance, ApplyResult)> {
    let favs = pack_favs(pack_id)?;
    let inst = instances::create(new)?;
    let r = apply_list(client, &inst, favs).await?;
    Ok((inst, r))
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(p) = to.parent() {
        std::fs::create_dir_all(p)?;
    }
    std::fs::copy(from, to).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inst(mc: &str, loader: &str) -> Instance {
        serde_json::from_value(serde_json::json!({"id":"x","name":"x","mcVersion":mc,"loader":loader})).unwrap()
    }
    fn fav(kind: &str, mc: &[&str], l: &[&str]) -> Favorite {
        Favorite { id: "1".into(), kind: kind.into(), name: "n".into(), file: None, source: "local".into(), project_id: None, icon_url: None, mc_versions: mc.iter().map(|s| s.to_string()).collect(), loaders: l.iter().map(|s| s.to_string()).collect(), added: 0 }
    }

    #[test]
    fn matching_rules() {
        let i = inst("1.20.1", "fabric");
        assert!(matches(&fav("mod", &["1.20.1"], &["fabric"]), &i));
        assert!(!matches(&fav("mod", &["1.20.1"], &["forge"]), &i));
        assert!(!matches(&fav("mod", &["1.19.4"], &["fabric"]), &i));
        assert!(matches(&fav("shader", &[], &["any"]), &i));
        assert!(matches(&fav("resourcepack", &["1.20.1"], &["any"]), &i));
        assert!(!matches(&fav("mod", &[], &["any"]), &inst("1.20.1", "vanilla")));
        assert!(matches(&fav("shader", &[], &["any"]), &inst("1.20.1", "vanilla")));
    }
}
