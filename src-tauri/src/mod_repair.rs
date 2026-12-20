//! Bezpieczna naprawa brakujących / przestarzałych modów wskazanych przez analizator logów.
//! Szukamy wyłącznie dokładnego `mod_id` (slug) dla wersji MC i loadera instancji, filtrujemy po wymaganym zakresie
//! wersji, a przed zapisem weryfikujemy, że pobrany JAR naprawdę deklaruje ten `mod_id`. Zmieniamy jeden plik.

use std::path::Path;
use std::sync::OnceLock;

use anyhow::{anyhow, bail, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::installer::{download, Job};
use crate::instances::{self, Instance};
use crate::log_analyzer::scan_mods;
use crate::mods::{self, cf_get, cf_loader_id, mr_get, safe_filename, str_of};
use crate::updates::trusted_url;

macro_rules! re {
    ($pat:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($pat).expect("poprawny regex"))
    }};
}

// ---------- wersje i zakresy ----------

/// Składowe liczbowe wersji (bez metadanych `+build`, prefiksu `v` i prefiksu wersji MC, np. `mc1.20.1-0.5.3`).
pub fn parse_ver(v: &str, mc: &str) -> Vec<u64> {
    let mut s = v.trim().trim_start_matches(['v', 'V']);
    s = s.split('+').next().unwrap_or(s);
    let mc_dash = format!("{mc}-");
    if let Some(r) = s.strip_prefix(&mc_dash) {
        s = r;
    } else if let Some(m) = re!(r"^mc[\d.]+[-_]").find(s) {
        s = &s[m.end()..];
    }
    re!(r"\d+(?:\.\d+)*")
        .find(s)
        .map(|m| m.as_str().split('.').filter_map(|p| p.parse().ok()).collect())
        .unwrap_or_default()
}

pub fn cmp_ver(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let n = a.len().max(b.len());
    for i in 0..n {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
}

fn pred(op: &str, ver: &[u64], bound: &[u64]) -> bool {
    use std::cmp::Ordering::*;
    let c = cmp_ver(ver, bound);
    match op {
        ">=" => c != Less,
        ">" => c == Greater,
        "<=" => c != Greater,
        "<" => c == Less,
        _ => c == Equal,
    }
}

/// Czy `version` spełnia wymagany zakres (Fabric: `0.5.0 or later`, `>=1.0 <2.0`, `1.2.x`; Maven: `[1.0,2.0)`).
/// Brak zakresu / „any” → prawda. Nierozpoznany zapis → fałsz (nie zgadujemy).
pub fn satisfies(version: &str, range: Option<&str>, mc: &str) -> bool {
    let ver = parse_ver(version, mc);
    let Some(r) = range.map(str::trim).filter(|r| !r.is_empty()) else { return true };
    let rl = r.to_lowercase();
    if matches!(rl.as_str(), "any" | "*" | "any version") {
        return true;
    }
    if ver.is_empty() {
        return false;
    }
    // przedziały Maven: [a,b) (a,b] [a,) [a]
    if r.starts_with('[') || r.starts_with('(') {
        let mut any = false;
        for c in re!(r"([\[(])\s*([^,\]\)]*?)\s*(?:(,)\s*([^\]\)]*?))?\s*([\])])").captures_iter(r) {
            any = true;
            let (lo_inc, hi_inc) = (&c[1] == "[", &c[5] == "]");
            let lo = parse_ver(&c[2], mc);
            let has_comma = c.get(3).is_some();
            let hi = c.get(4).map(|m| parse_ver(m.as_str(), mc)).unwrap_or_default();
            let ok = if !has_comma {
                cmp_ver(&ver, &lo) == std::cmp::Ordering::Equal
            } else {
                let lo_ok = c[2].trim().is_empty() || if lo_inc { cmp_ver(&ver, &lo) != std::cmp::Ordering::Less } else { cmp_ver(&ver, &lo) == std::cmp::Ordering::Greater };
                let hi_ok = c.get(4).is_none_or(|m| m.as_str().trim().is_empty()) || if hi_inc { cmp_ver(&ver, &hi) != std::cmp::Ordering::Greater } else { cmp_ver(&ver, &hi) == std::cmp::Ordering::Less };
                lo_ok && hi_ok
            };
            if ok {
                return true;
            }
        }
        return !any && false;
    }
    // alternatywy `||`; w każdej koniunkcja predykatów rozdzielonych spacją / przecinkiem
    r.split("||").any(|alt| {
        let alt = alt.trim();
        let lower = alt.to_lowercase();
        if let Some(b) = ["or later", "or newer", "or above"].iter().find_map(|s| lower.strip_suffix(s)) {
            return pred(">=", &ver, &parse_ver(b, mc));
        }
        if let Some(b) = ["or earlier", "or older", "or below"].iter().find_map(|s| lower.strip_suffix(s)) {
            return pred("<=", &ver, &parse_ver(b, mc));
        }
        let toks: Vec<&str> = alt.split([' ', ',']).filter(|t| !t.is_empty()).collect();
        !toks.is_empty()
            && toks.iter().all(|t| {
                let (op, rest) = ["<=", ">=", "<", ">", "=", "^", "~"].iter().find_map(|o| t.strip_prefix(o).map(|r| (*o, r))).unwrap_or(("=", t));
                if rest.contains(['x', 'X', '*']) {
                    let prefix: Vec<u64> = rest.split('.').take_while(|p| p.parse::<u64>().is_ok()).filter_map(|p| p.parse().ok()).collect();
                    return ver.len() >= prefix.len() && ver[..prefix.len()] == prefix[..];
                }
                let op = if op == "^" || op == "~" { ">=" } else { op };
                pred(op, &ver, &parse_ver(rest, mc))
            })
    })
}

// ---------- wyszukiwanie kandydata ----------

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RepairCandidate {
    /// "modrinth" | "curseforge"
    pub source: String,
    pub project_id: String,
    pub project_title: String,
    pub mod_id: String,
    /// "install" | "update"
    pub kind: String,
    /// Wymieniany plik (tylko `update`).
    pub old_file: Option<String>,
    pub old_version: Option<String>,
    pub new_version: String,
    pub new_file: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RepairPlan {
    pub candidate: Option<RepairCandidate>,
    /// Link do ręcznego wyszukania (gdy brak pewnego dopasowania).
    pub manual_url: String,
    pub note: Option<String>,
}

fn valid_mod_id(id: &str) -> bool {
    (2..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn manual_link(mod_id: &str) -> String {
    format!("https://modrinth.com/mods?q={}", mod_id.replace(['_', '.'], "+"))
}

async fn modrinth_candidate(client: &reqwest::Client, inst: &Instance, mod_id: &str, range: Option<&str>, kind: &str, installed: Option<&crate::log_analyzer::InstalledMod>) -> Result<Option<RepairCandidate>> {
    let mut slugs = vec![mod_id.to_string()];
    let dashed = mod_id.replace('_', "-");
    if dashed != mod_id {
        slugs.push(dashed);
    }
    for slug in slugs {
        let Ok(p) = mr_get(client, &format!("/project/{slug}"), &[]).await else { continue };
        let has = |k: &str, v: &str| p[k].as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(v)));
        if p["project_type"].as_str() != Some("mod") || !has("loaders", &inst.loader) || !has("game_versions", &inst.mc_version) {
            continue;
        }
        let pid = str_of(&p, "id");
        let q = [("game_versions", serde_json::json!([inst.mc_version]).to_string()), ("loaders", serde_json::json!([inst.loader]).to_string())];
        let vers = mr_get(client, &format!("/project/{pid}/version"), &q).await?;
        let old = installed.map(|m| parse_ver(&m.version, &inst.mc_version));
        let pick = vers.as_array().into_iter().flatten().find(|v| {
            let vt = v["version_type"].as_str().unwrap_or("release");
            let num = v["version_number"].as_str().unwrap_or("");
            vt != "alpha"
                && satisfies(num, range, &inst.mc_version)
                && old.as_ref().is_none_or(|o| o.is_empty() || cmp_ver(&parse_ver(num, &inst.mc_version), o) == std::cmp::Ordering::Greater)
        });
        let Some(v) = pick else { continue };
        let Some(f) = v["files"].as_array().and_then(|f| f.iter().find(|f| f["primary"].as_bool() == Some(true)).or(f.first())) else { continue };
        let url = str_of(f, "url");
        let Ok(new_file) = safe_filename("mod", f["filename"].as_str().unwrap_or_default()) else { continue };
        if !trusted_url(&url) {
            continue;
        }
        return Ok(Some(RepairCandidate {
            source: "modrinth".into(),
            project_id: pid,
            project_title: str_of(&p, "title"),
            mod_id: mod_id.into(),
            kind: kind.into(),
            old_file: installed.map(|m| m.file.clone()),
            old_version: installed.map(|m| m.version.clone()),
            new_version: str_of(v, "version_number"),
            new_file,
            url,
            sha1: f["hashes"]["sha1"].as_str().map(String::from),
            size: f["size"].as_u64(),
        }));
    }
    Ok(None)
}

async fn curseforge_candidate(client: &reqwest::Client, inst: &Instance, mod_id: &str, range: Option<&str>, kind: &str, installed: Option<&crate::log_analyzer::InstalledMod>) -> Result<Option<RepairCandidate>> {
    let found = cf_get(client, "/mods/search", &[("gameId", "432".into()), ("classId", "6".into()), ("slug", mod_id.into()), ("pageSize", "5".into())]).await?;
    let Some(m) = found["data"].as_array().into_iter().flatten().find(|m| m["slug"].as_str() == Some(mod_id)) else { return Ok(None) };
    let id = m["id"].as_u64().ok_or_else(|| anyhow!("brak id"))?.to_string();
    let files = cf_get(client, &format!("/mods/{id}/files"), &[("gameVersion", inst.mc_version.clone()), ("modLoaderType", cf_loader_id(&inst.loader)?.into()), ("pageSize", "50".into())]).await?;
    let old = installed.map(|m| parse_ver(&m.version, &inst.mc_version));
    for f in files["data"].as_array().into_iter().flatten() {
        let file_name = f["fileName"].as_str().unwrap_or_default();
        let ver = re!(r"\d+(?:\.\d+)+")
            .find_iter(file_name)
            .map(|m| m.as_str().to_string())
            .find(|s| *s != inst.mc_version)
            .unwrap_or_default();
        let url = f["downloadUrl"].as_str().unwrap_or_default().to_string();
        if url.is_empty() || ver.is_empty() || !trusted_url(&url) || f["releaseType"].as_u64() == Some(3) {
            continue;
        }
        if !satisfies(&ver, range, &inst.mc_version) || old.as_ref().is_some_and(|o| !o.is_empty() && cmp_ver(&parse_ver(&ver, &inst.mc_version), o) != std::cmp::Ordering::Greater) {
            continue;
        }
        let Ok(new_file) = safe_filename("mod", file_name) else { continue };
        return Ok(Some(RepairCandidate {
            source: "curseforge".into(),
            project_id: id,
            project_title: str_of(m, "name"),
            mod_id: mod_id.into(),
            kind: kind.into(),
            old_file: installed.map(|m| m.file.clone()),
            old_version: installed.map(|m| m.version.clone()),
            new_version: ver,
            new_file,
            url,
            sha1: f["hashes"].as_array().and_then(|h| h.iter().find(|x| x["algo"].as_u64() == Some(1))).and_then(|x| x["value"].as_str()).map(String::from),
            size: f["fileLength"].as_u64(),
        }));
    }
    Ok(None)
}

/// Szuka bezpiecznego kandydata dla dokładnego `mod_id`. Bez pewnego dopasowania zwraca tylko link ręczny.
pub async fn find(client: &reqwest::Client, inst_id: &str, mod_id: &str, required: Option<&str>, kind: &str) -> Result<RepairPlan> {
    if !valid_mod_id(mod_id) {
        bail!("niepoprawny identyfikator moda");
    }
    let inst = instances::get(inst_id)?;
    if inst.loader == "vanilla" {
        bail!("Profil Vanilla nie obsługuje modów");
    }
    let kind = if kind == "update" { "update" } else { "install" };
    let installed = {
        let id = inst_id.to_string();
        tauri::async_runtime::spawn_blocking(move || scan_mods(&id)).await?.into_iter().find(|m| m.id == mod_id)
    };
    let manual_url = manual_link(mod_id);
    let installed_ref = (kind == "update").then_some(installed.as_ref()).flatten();
    let mut note = None;
    let mut cand = match modrinth_candidate(client, &inst, mod_id, required, kind, installed_ref).await {
        Ok(c) => c,
        Err(e) => {
            note = Some(format!("Modrinth: {e}"));
            None
        }
    };
    if cand.is_none() {
        match curseforge_candidate(client, &inst, mod_id, required, kind, installed_ref).await {
            Ok(c) => cand = c,
            Err(e) => note = note.or(Some(format!("CurseForge: {e}"))),
        }
    }
    Ok(RepairPlan { candidate: cand, manual_url, note })
}

// ---------- zastosowanie ----------

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RepairResult {
    pub installed: String,
    pub backup: Option<String>,
}

/// Pobiera kandydata (po potwierdzeniu użytkownika), weryfikuje `mod_id` w JAR-ze i podmienia dokładnie jeden plik.
/// Stary plik trafia do `<profil>/mods-backup/`, a nie jest usuwany bezpowrotnie.
pub async fn apply(client: &reqwest::Client, inst_id: &str, c: RepairCandidate) -> Result<RepairResult> {
    let inst = instances::get(inst_id)?;
    mods::require_modded(&inst, "mod")?;
    if !valid_mod_id(&c.mod_id) {
        bail!("niepoprawny identyfikator moda");
    }
    if !trusted_url(&c.url) {
        bail!("niezaufany adres pobierania");
    }
    let new_name = safe_filename("mod", &c.new_file)?;
    let dir = mods::target_dir(&inst, "mod")?;
    let target = dir.join(&new_name);
    let old_path = match (&c.kind[..], &c.old_file) {
        ("update", Some(f)) => {
            let p = dir.join(mods::plain_name(f)?);
            if !p.is_file() {
                bail!("brak wymienianego pliku {f}");
            }
            Some(p)
        }
        ("update", None) => bail!("brak wymienianego pliku"),
        _ => None,
    };
    if target.exists() && old_path.as_deref() != Some(target.as_path()) {
        bail!("plik {new_name} już istnieje");
    }
    let tmp = dir.join(format!(".{new_name}.octopus-part"));
    let _ = std::fs::remove_file(&tmp);
    download(client, &Job { url: c.url.clone(), path: tmp.clone(), sha1: c.sha1.clone(), size: c.size }).await?;
    let verify = {
        let tmp = tmp.clone();
        let want = c.mod_id.clone();
        tauri::async_runtime::spawn_blocking(move || crate::log_analyzer::read_mod_meta(&tmp).map(|m| m.id == want).unwrap_or(false)).await?
    };
    if !verify {
        let _ = std::fs::remove_file(&tmp);
        bail!("pobrany plik nie jest modem „{}” – przerwano bez zmian", c.mod_id);
    }
    let mut backup = None;
    if let Some(old) = &old_path {
        let bdir = instances::dir(inst_id)?.join("mods-backup");
        std::fs::create_dir_all(&bdir)?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let bname = format!("{}.{stamp}.bak", old.file_name().and_then(|n| n.to_str()).unwrap_or("mod.jar"));
        let dest = bdir.join(&bname);
        move_file(old, &dest)?;
        backup = Some(bname);
    }
    if let Err(e) = std::fs::rename(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        // przywróć stary plik, jeśli już go przeniesiono
        if let (Some(b), Some(old)) = (&backup, &old_path) {
            let _ = move_file(&instances::dir(inst_id)?.join("mods-backup").join(b), old);
        }
        return Err(e.into());
    }
    Ok(RepairResult { installed: new_name, backup })
}

fn move_file(from: &Path, to: &Path) -> Result<()> {
    if std::fs::rename(from, to).is_err() {
        std::fs::copy(from, to)?;
        std::fs::remove_file(from)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsowanie_wersji() {
        assert_eq!(parse_ver("v1.2.3", "1.20.1"), vec![1, 2, 3]);
        assert_eq!(parse_ver("0.91.0+1.20.1", "1.20.1"), vec![0, 91, 0]);
        assert_eq!(parse_ver("mc1.20.1-0.5.3", "1.20.1"), vec![0, 5, 3]);
        assert_eq!(parse_ver("1.20.1-47.2.0", "1.20.1"), vec![47, 2, 0]);
        assert!(parse_ver("snapshot", "1.20.1").is_empty());
    }

    #[test]
    fn zakresy_fabric() {
        let mc = "1.20.1";
        assert!(satisfies("0.5.3", Some("0.5.0 or later"), mc));
        assert!(!satisfies("0.4.10", Some("0.5.0 or later"), mc));
        assert!(satisfies("0.4.10", Some("0.5.0 or earlier"), mc));
        assert!(satisfies("1.5.0", Some(">=1.0 <2.0"), mc));
        assert!(!satisfies("2.0.0", Some(">=1.0 <2.0"), mc));
        assert!(satisfies("3.1", Some(">=1.0 <2.0 || >=3.0"), mc));
        assert!(satisfies("1.2.9", Some("1.2.x"), mc));
        assert!(!satisfies("1.3.0", Some("1.2.x"), mc));
        assert!(satisfies("9.9", None, mc));
        assert!(satisfies("9.9", Some("any version"), mc));
        assert!(satisfies("1.0", Some("1.0"), mc));
        assert!(!satisfies("1.1", Some("1.0"), mc));
    }

    #[test]
    fn zakresy_maven() {
        let mc = "1.20.1";
        assert!(satisfies("4.2", Some("[4.2,)"), mc));
        assert!(!satisfies("4.1.9", Some("[4.2,)"), mc));
        assert!(satisfies("1.5", Some("[1.0,2.0)"), mc));
        assert!(!satisfies("2.0", Some("[1.0,2.0)"), mc));
        assert!(satisfies("2.0", Some("[1.0,2.0]"), mc));
        assert!(!satisfies("1.0", Some("(1.0,2.0)"), mc));
        assert!(satisfies("3.5", Some("[1.0,2.0),[3.0,)"), mc));
        assert!(satisfies("1.7", Some("[1.7]"), mc));
        assert!(!satisfies("1.8", Some("[1.7]"), mc));
        // nieznana wersja przy wymaganym zakresie – nie zgadujemy
        assert!(!satisfies("snapshot", Some("[1.0,)"), mc));
    }

    #[test]
    fn walidacja_mod_id() {
        assert!(valid_mod_id("fabric-api"));
        assert!(valid_mod_id("create_aeronautics"));
        assert!(!valid_mod_id("../x"));
        assert!(!valid_mod_id("a"));
        assert!(!valid_mod_id("name with space"));
    }
}
