//! Pobieranie klienta, bibliotek, natives i assetów (równolegle, z postępem).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use futures::{stream, StreamExt};
use serde::Deserialize;
use sha1::{Digest, Sha1};
use tauri::AppHandle;

use crate::events::{log, progress};
use crate::meta::{Arguments, AssetIndex, Library, VersionMeta};
use crate::paths;
use crate::versions::VersionEntry;

const CONCURRENCY: usize = 16;

pub struct Job {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

/// Maksymalny rozmiar pojedynczego pobieranego pliku (gdy API nie podaje rozmiaru).
const MAX_DOWNLOAD: u64 = 1024 * 1024 * 1024;

/// Strumieniuje odpowiedź do pliku `.part` (bez buforowania całości w RAM), liczy SHA-1 w locie
/// i dopiero po weryfikacji podmienia plik docelowy.
pub async fn stream_to_file(client: &reqwest::Client, url: &str, dest: &Path, sha1: Option<&str>, limit: u64) -> Result<()> {
    crate::net::check_url(url)?;
    let mut resp = client.get(url).send().await?.error_for_status()?;
    if resp.content_length().is_some_and(|l| l > limit) {
        bail!("plik jest większy niż dozwolone {} MB", limit / 1_048_576);
    }
    // duże pliki (Java, paczki, instalatory): sprawdź miejsce, zanim zaczniemy zapis
    if let Some(len) = resp.content_length().filter(|l| *l >= 50 * 1024 * 1024) {
        crate::fsutil::ensure_free_space(dest, len)?;
    }
    let mut name = dest.file_name().ok_or_else(|| anyhow!("pusta nazwa pliku"))?.to_os_string();
    name.push(".part");
    let tmp = dest.with_file_name(name);
    let _ = tokio::fs::remove_file(&tmp).await;
    let res = async {
        let mut file = tokio::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).await?;
        let mut hasher = Sha1::new();
        let mut total = 0u64;
        while let Some(chunk) = resp.chunk().await? {
            total += chunk.len() as u64;
            if total > limit {
                bail!("plik przekracza dozwolone {} MB", limit / 1_048_576);
            }
            hasher.update(&chunk);
            tokio::io::AsyncWriteExt::write_all(&mut file, &chunk).await?;
        }
        tokio::io::AsyncWriteExt::flush(&mut file).await?;
        file.sync_all().await?;
        if let Some(expected) = sha1 {
            let got = hex::encode(hasher.finalize());
            if !got.eq_ignore_ascii_case(expected) {
                bail!("zła suma SHA-1 (oczekiwano {expected}, jest {got})");
            }
        }
        Ok(())
    }
    .await;
    match res {
        Ok(()) => {
            tokio::fs::rename(&tmp, dest).await?;
            Ok(())
        }
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            Err(e)
        }
    }
}

async fn try_download(client: &reqwest::Client, job: &Job) -> Result<()> {
    let limit = job.size.map_or(MAX_DOWNLOAD, |s| s.saturating_add(s / 10).saturating_add(1024 * 1024).min(MAX_DOWNLOAD));
    stream_to_file(client, &job.url, &job.path, job.sha1.as_deref(), limit).await
}

/// Pobiera plik, pomijając go, jeśli już istnieje z właściwym rozmiarem.
pub async fn download(client: &reqwest::Client, job: &Job) -> Result<()> {
    if let Ok(md) = tokio::fs::symlink_metadata(&job.path).await {
        if md.file_type().is_symlink() {
            bail!("odmowa nadpisania dowiązania symbolicznego: {}", job.path.display());
        }
        if md.is_file() && job.size.map_or(md.len() > 0, |s| s == md.len()) {
            return Ok(());
        }
    }
    if let Some(parent) = job.path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let mut last = None;
    for attempt in 1..=3u64 {
        match try_download(client, job).await {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = Some(e);
                tokio::time::sleep(Duration::from_millis(500 * attempt)).await;
            }
        }
    }
    Err(last.unwrap_or_else(|| anyhow!("brak prób pobierania"))).with_context(|| format!("pobieranie {}", job.url))
}

pub async fn run_jobs(app: &AppHandle, client: &reqwest::Client, stage: &str, jobs: Vec<Job>) -> Result<()> {
    let failed = run_jobs_lenient(app, client, stage, jobs).await;
    match failed.into_iter().next() {
        Some((_, e)) => Err(e),
        None => Ok(()),
    }
}

/// Jak `run_jobs`, ale nie przerywa przy błędach: zwraca nieudane zadania wraz z błędem.
pub async fn run_jobs_lenient(app: &AppHandle, client: &reqwest::Client, stage: &str, jobs: Vec<Job>) -> Vec<(Job, anyhow::Error)> {
    let mut seen = HashSet::new();
    let jobs: Vec<Job> = jobs.into_iter().filter(|j| seen.insert(j.path.clone())).collect();
    let total = jobs.len();
    let bytes_total: u64 = jobs.iter().map(|j| j.size.unwrap_or(0)).sum();
    log(app, "launcher", format!("{stage}: {total} plików"));
    progress(app, stage, 0, total, 0, bytes_total);

    let (mut done, mut bytes_done) = (0usize, 0u64);
    let mut failed = Vec::new();
    let mut last = Instant::now();
    let mut results = stream::iter(jobs.into_iter().map(|j| {
        let client = client.clone();
        async move {
            let r = download(&client, &j).await;
            (j, r)
        }
    }))
    .buffer_unordered(CONCURRENCY);

    while let Some((j, r)) = results.next().await {
        match r {
            Ok(()) => bytes_done += j.size.unwrap_or(0),
            Err(e) => failed.push((j, e)),
        }
        done += 1;
        if done == total || last.elapsed() >= Duration::from_millis(120) {
            progress(app, stage, done, total, bytes_done, bytes_total);
            last = Instant::now();
        }
    }
    failed
}

#[derive(Deserialize)]
struct FabricProfile {
    #[serde(rename = "mainClass")]
    main_class: String,
    libraries: Vec<Library>,
    arguments: Option<Arguments>,
    /// Stary format (MC ≤ 1.12.2, np. Forge): jeden napis z argumentami gry.
    #[serde(rename = "minecraftArguments")]
    minecraft_arguments: Option<String>,
}

/// Dokłada profil Fabric Loadera (najnowszy stabilny) do metadanych wanilii.
async fn apply_fabric(
    app: &AppHandle,
    client: &reqwest::Client,
    meta: &mut VersionMeta,
    vdir: &Path,
    wanted: Option<&str>,
) -> Result<()> {
    let mc = meta.id.clone();
    let list: serde_json::Value = client
        .get(format!("https://meta.fabricmc.net/v2/versions/loader/{mc}"))
        .send()
        .await?
        .error_for_status()
        .context("meta.fabricmc.net")?
        .json()
        .await?;
    let arr = list.as_array().cloned().unwrap_or_default();
    let ver = match wanted {
        Some(w) => w.to_string(),
        None => arr
            .iter()
            .find(|e| e["loader"]["stable"].as_bool() == Some(true))
            .or(arr.first())
            .and_then(|e| e["loader"]["version"].as_str())
            .ok_or_else(|| anyhow!("Fabric nie wspiera wersji {mc}"))?
            .to_string(),
    };
    log(app, "launcher", format!("Fabric Loader {ver}"));

    let path = vdir.join(format!("fabric-loader-{ver}.json"));
    download(
        client,
        &Job {
            url: format!("https://meta.fabricmc.net/v2/versions/loader/{mc}/{ver}/profile/json"),
            path: path.clone(),
            sha1: None,
            size: None,
        },
    )
    .await?;
    let fp: FabricProfile = serde_json::from_slice(&tokio::fs::read(&path).await?).context("profil Fabric")?;

    merge_loader(meta, fp);
    Ok(())
}

fn lib_key(name: &str) -> String {
    let p: Vec<&str> = name.split(':').collect();
    format!("{}:{}:{}", p.first().unwrap_or(&""), p.get(1).unwrap_or(&""), p.get(3).unwrap_or(&""))
}

/// Scala profil loadera z wanilią; biblioteki loadera wypierają wanilijne o tym samym artefakcie.
fn merge_loader(meta: &mut VersionMeta, fp: FabricProfile) {
    let keys: HashSet<String> = fp.libraries.iter().map(|l| lib_key(&l.name)).collect();
    meta.libraries.retain(|l| !keys.contains(&lib_key(&l.name)));
    meta.libraries.splice(0..0, fp.libraries);
    meta.main_class = fp.main_class;
    if let (Some(extra), Some(args)) = (fp.arguments, meta.arguments.as_mut()) {
        args.jvm.extend(extra.jvm);
        args.game.extend(extra.game);
    }
    // Loadery ze starego formatu (Forge ≤ 1.12.2) podają pełną linię argumentów gry.
    if let (Some(old), None) = (fp.minecraft_arguments, meta.arguments.as_ref()) {
        meta.minecraft_arguments = Some(old);
    }
}

/// Wybiera najnowszą (preferując stabilną) wersję NeoForge dla danego MC (1.A.B → A.B.x).
async fn neoforge_version(client: &reqwest::Client, mc: &str) -> Result<String> {
    let parts: Vec<&str> = mc.split('.').collect();
    if parts.len() < 2 || parts[0] != "1" || !parts[1].chars().all(|c| c.is_ascii_digit()) {
        bail!("NeoForge nie wspiera wersji {mc}");
    }
    let prefix = format!("{}.{}.", parts[1], parts.get(2).copied().unwrap_or("0"));
    let xml = client
        .get("https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml")
        .send()
        .await?
        .error_for_status()
        .context("maven.neoforged.net")?
        .text()
        .await?;
    let all: Vec<&str> = xml
        .split("<version>")
        .skip(1)
        .filter_map(|s| s.split("</version>").next())
        .filter(|v| v.starts_with(&prefix))
        .collect();
    all.iter()
        .rev()
        .find(|v| !v.contains('-'))
        .or(all.last())
        .map(|v| v.to_string())
        .ok_or_else(|| anyhow!("NeoForge nie ma wydania dla Minecrafta {mc}"))
}

/// Pobiera instalator loadera do `tmp/` i zwraca ścieżkę.
async fn fetch_installer(client: &reqwest::Client, url: &str, name: &str) -> Result<PathBuf> {
    let tmp = paths::tmp_dir();
    tokio::fs::create_dir_all(&tmp).await?;
    let jar = tmp.join(name);
    let _ = tokio::fs::remove_file(&jar).await;
    // Maven publikuje sumę SHA-1 obok każdego artefaktu – weryfikujemy instalator przed uruchomieniem.
    let sha1 = match client.get(format!("{url}.sha1")).send().await {
        Ok(r) if r.status().is_success() => r
            .text()
            .await
            .ok()
            .and_then(|t| t.split_whitespace().next().map(str::to_string))
            .filter(|h| h.len() == 40 && h.chars().all(|c| c.is_ascii_hexdigit())),
        _ => None,
    };
    if sha1.is_none() {
        bail!("Nie udało się pobrać sumy kontrolnej instalatora ({name}) – przerywam z powodów bezpieczeństwa");
    }
    download(client, &Job { url: url.to_string(), path: jar.clone(), sha1, size: None }).await?;
    Ok(jar)
}

/// Uruchamia oficjalny instalator (`--installClient`) na katalogu danych launchera
/// (ma układ `.minecraft`: versions/, libraries/). Java dobierana jest automatycznie
/// do wersji Minecrafta (w razie braku pobierana jako Temurin).
async fn run_installer(
    app: &AppHandle,
    client: &reqwest::Client,
    meta: &VersionMeta,
    java_manual: Option<&str>,
    jar: &Path,
    label: &str,
) -> Result<()> {
    let profiles = paths::runtime_dir().join("launcher_profiles.json");
    if !profiles.is_file() {
        tokio::fs::create_dir_all(paths::runtime_dir()).await?;
        tokio::fs::write(&profiles, br#"{"profiles":{},"version":3}"#).await?;
    }
    let required = meta.java_version.as_ref().map_or(8, |j| j.major_version);
    let (java, warns) = crate::java::resolve_auto(app, client, java_manual, required).await?;
    for w in warns {
        log(app, "launcher", format!("⚠ {w}"));
    }
    log(app, "launcher", format!("Uruchamiam instalator {label} (Java {}) – to może potrwać kilka minut…", java.major));
    let (root, jar2) = (paths::runtime_dir(), jar.to_path_buf());
    let out = tauri::async_runtime::spawn_blocking(move || {
        let mut cmd = std::process::Command::new(java.path);
        cmd.arg("-jar").arg(jar2).arg("--installClient").arg(&root).current_dir(&root);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        cmd.output()
    })
    .await
    .map_err(|e| anyhow!("{e}"))??;
    let _ = tokio::fs::remove_file(jar).await;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = text.lines().rev().take(6).collect();
        bail!("Instalator {label} zakończył się błędem:\n{}", tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    }
    Ok(())
}

async fn apply_neoforge(
    app: &AppHandle,
    client: &reqwest::Client,
    meta: &mut VersionMeta,
    wanted: Option<&str>,
    java_manual: Option<&str>,
) -> Result<()> {
    let ver = match wanted {
        Some(w) => w.to_string(),
        None => neoforge_version(client, &meta.id).await?,
    };
    let vid = format!("neoforge-{ver}");
    let json = paths::version_dir(&vid).join(format!("{vid}.json"));
    log(app, "launcher", format!("NeoForge {ver}"));

    if !json.is_file() {
        let jar = fetch_installer(
            client,
            &format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{ver}/neoforge-{ver}-installer.jar"),
            &format!("neoforge-{ver}-installer.jar"),
        )
        .await?;
        run_installer(app, client, meta, java_manual, &jar, "NeoForge").await?;
        if !json.is_file() {
            bail!("Instalator NeoForge nie utworzył profilu {vid}");
        }
    }
    let fp: FabricProfile = serde_json::from_slice(&tokio::fs::read(&json).await?).context("profil NeoForge")?;
    merge_loader(meta, fp);
    Ok(())
}

// ---------- Forge ----------

const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";

fn ver_key(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect()
}

/// Zwraca pełny identyfikator wydania z Forge Maven (np. `1.20.1-47.3.0` albo
/// `1.7.10-10.13.4.1614-1.7.10`). Bez wskazanej wersji: recommended → latest → najnowsza z metadanych.
pub async fn forge_full_version(client: &reqwest::Client, mc: &str, wanted: Option<&str>) -> Result<String> {
    let xml = client
        .get(format!("{FORGE_MAVEN}/maven-metadata.xml"))
        .send()
        .await?
        .error_for_status()
        .context("maven.minecraftforge.net")?
        .text()
        .await?;
    let prefix = format!("{mc}-");
    let all: Vec<&str> = xml
        .split("<version>")
        .skip(1)
        .filter_map(|s| s.split("</version>").next())
        .filter(|v| v.starts_with(&prefix))
        .collect();
    if all.is_empty() {
        bail!("Forge nie ma wydania dla Minecrafta {mc}");
    }

    let promo = || async {
        let v: serde_json::Value = client
            .get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        ["recommended", "latest"]
            .iter()
            .find_map(|k| v["promos"][format!("{mc}-{k}")].as_str().map(String::from))
    };
    let want = match wanted.map(|w| w.strip_prefix(&prefix).unwrap_or(w).to_string()) {
        Some(w) => Some(w),
        None => promo().await,
    };
    if let Some(w) = want {
        let exact = format!("{mc}-{w}");
        let dashed = format!("{exact}-");
        let mut cands: Vec<&str> = all.iter().copied().filter(|v| *v == exact || v.starts_with(&dashed)).collect();
        // Dla starych wydań (1.7.10) właściwy instalator ma sufiks `-<mc>`.
        cands.sort_by_key(|v| !v.ends_with(&format!("-{mc}")));
        if let Some(v) = cands.first() {
            return Ok(v.to_string());
        }
    }
    let best = all.iter().max_by_key(|v| ver_key(&v[prefix.len()..])).ok_or_else(|| anyhow!("brak wersji loadera"))?;
    Ok(best.to_string())
}

fn read_zip_json(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<serde_json::Value> {
    use std::io::Read;
    let mut s = String::new();
    zip.by_name(name).ok()?.read_to_string(&mut s).ok()?;
    serde_json::from_str(&s).ok()
}

fn safe_version_id(id: &str) -> Result<()> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        bail!("Niepoprawny identyfikator wersji w instalatorze: {id}");
    }
    Ok(())
}

/// Identyfikator wersji, który zapisze instalator Forge, oraz informacja, czy to format klasyczny
/// (MC ≤ 1.12.x: sam `install_profile.json` z `versionInfo`, bez `version.json`).
fn forge_installer_info(jar: &Path) -> Result<(String, bool)> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar)?)?;
    if let Some(v) = read_zip_json(&mut zip, "version.json") {
        if let Some(id) = v["id"].as_str() {
            safe_version_id(id)?;
            return Ok((id.to_string(), false));
        }
    }
    if let Some(v) = read_zip_json(&mut zip, "install_profile.json") {
        if let Some(id) = v["versionInfo"]["id"].as_str() {
            safe_version_id(id)?;
            return Ok((id.to_string(), true));
        }
    }
    bail!("Nie rozpoznano profilu w instalatorze Forge")
}

/// Klasyczna instalacja Forge (1.7.10 – 1.12.x) bez uruchamiania instalatora: zapisuje
/// `versionInfo` jako `versions/<id>/<id>.json` i wypakowuje jar „universal” do `libraries/`.
/// Pozostałe biblioteki dociąga zwykły etap pobierania.
fn install_legacy_forge(jar: &Path) -> Result<String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar)?)?;
    let profile = read_zip_json(&mut zip, "install_profile.json").ok_or_else(|| anyhow!("brak install_profile.json"))?;
    let id = profile["versionInfo"]["id"].as_str().ok_or_else(|| anyhow!("brak versionInfo.id"))?.to_string();
    safe_version_id(&id)?;

    let vdir = paths::version_dir(&id);
    std::fs::create_dir_all(&vdir)?;
    crate::fsutil::write_atomic(&vdir.join(format!("{id}.json")), serde_json::to_vec_pretty(&profile["versionInfo"])?)?;

    let coord = profile["install"]["path"].as_str().ok_or_else(|| anyhow!("brak install.path"))?;
    let file = profile["install"]["filePath"].as_str().ok_or_else(|| anyhow!("brak install.filePath"))?;
    let dest = paths::libraries_dir().join(crate::meta::maven_path(coord, None));
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p)?;
    }
    let mut entry = zip.by_name(file).with_context(|| format!("w instalatorze brak pliku {file}"))?;
    crate::net::Budget::new(1, 1024 * 1024 * 1024).copy(&mut entry, &mut crate::fsutil::create_regular(&dest)?)?;
    Ok(id)
}

async fn apply_forge(
    app: &AppHandle,
    client: &reqwest::Client,
    meta: &mut VersionMeta,
    wanted: Option<&str>,
    java_manual: Option<&str>,
) -> Result<()> {
    let full = forge_full_version(client, &meta.id, wanted).await?;
    log(app, "launcher", format!("Forge {full}"));
    let marker = paths::loaders_dir().join(format!("forge-{full}.txt"));

    let cached = tokio::fs::read_to_string(&marker).await.ok().map(|s| s.trim().to_string());
    let vid = match cached.filter(|id| paths::version_dir(id).join(format!("{id}.json")).is_file()) {
        Some(id) => id,
        None => {
            let jar = fetch_installer(
                client,
                &format!("{FORGE_MAVEN}/{full}/forge-{full}-installer.jar"),
                &format!("forge-{full}-installer.jar"),
            )
            .await?;
            let jar2 = jar.clone();
            let (id, legacy) = tauri::async_runtime::spawn_blocking(move || forge_installer_info(&jar2))
                .await
                .map_err(|e| anyhow!("{e}"))??;
            if legacy {
                // Stare instalatory nie przyjmują katalogu docelowego – instalujemy format klasyczny sami.
                log(app, "launcher", "Forge: klasyczny profil instalacyjny (install_profile.json)");
                let jar3 = jar.clone();
                tauri::async_runtime::spawn_blocking(move || install_legacy_forge(&jar3))
                    .await
                    .map_err(|e| anyhow!("{e}"))??;
                let _ = tokio::fs::remove_file(&jar).await;
            } else {
                run_installer(app, client, meta, java_manual, &jar, "Forge").await?;
            }
            if !paths::version_dir(&id).join(format!("{id}.json")).is_file() {
                bail!("Instalator Forge nie utworzył profilu {id}");
            }
            if let Some(d) = marker.parent() {
                tokio::fs::create_dir_all(d).await?;
            }
            tokio::fs::write(&marker, &id).await?;
            id
        }
    };
    let json = paths::version_dir(&vid).join(format!("{vid}.json"));
    let fp: FabricProfile = serde_json::from_slice(&tokio::fs::read(&json).await?).context("profil Forge")?;
    merge_loader(meta, fp);
    Ok(())
}

fn extract_natives(jar: &Path, dest: &Path, exclude: &[String]) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar)?)?;
    let mut budget = crate::net::Budget::new(5_000, 512 * 1024 * 1024);
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() || entry.is_symlink() {
            continue;
        }
        budget.entry()?;
        let Ok(name) = entry.name().map(|n| n.into_owned()) else { continue };
        if name.starts_with("META-INF") || exclude.iter().any(|x| name.starts_with(x.as_str())) {
            continue;
        }
        let Some(rel) = entry.enclosed_name() else { continue };
        std::fs::create_dir_all(dest)?;
        let out = crate::fsutil::safe_join_create(dest, &rel)?;
        budget.copy(&mut entry, &mut crate::fsutil::create_regular(&out)?)?;
    }
    Ok(())
}

/// Instaluje wskazaną wersję i zwraca jej sparsowane metadane.
pub async fn install(
    app: &AppHandle,
    client: &reqwest::Client,
    entry: &VersionEntry,
    loader: &str,
    loader_version: Option<&str>,
    game_dir: &Path,
    java_manual: Option<&str>,
) -> Result<VersionMeta> {
    let vdir = paths::version_dir(&entry.id);
    let json_path = vdir.join(format!("{}.json", entry.id));
    log(app, "launcher", format!("Wersja {}: pobieram metadane…", entry.id));
    download(
        client,
        &Job {
            url: entry.url.clone(),
            path: json_path.clone(),
            sha1: entry.sha1.clone(),
            size: None,
        },
    )
    .await?;
    let mut meta: VersionMeta =
        serde_json::from_slice(&tokio::fs::read(&json_path).await?).context("niepoprawny JSON wersji")?;
    if loader == "fabric" {
        apply_fabric(app, client, &mut meta, &vdir, loader_version).await?;
    }

    // indeks assetów
    let idx_path = paths::assets_dir()
        .join("indexes")
        .join(format!("{}.json", meta.asset_index.id));
    download(
        client,
        &Job {
            url: meta.asset_index.url.clone(),
            path: idx_path.clone(),
            sha1: meta.asset_index.sha1.clone(),
            size: meta.asset_index.size,
        },
    )
    .await?;
    let index: AssetIndex =
        serde_json::from_slice(&tokio::fs::read(&idx_path).await?).context("niepoprawny indeks assetów")?;

    // klient + biblioteki + konfiguracja logowania
    let mut libs = meta.active_libraries();
    let c = &meta.downloads.client;
    let mut jobs = vec![Job {
        url: c.url.clone(),
        path: vdir.join(format!("{}.jar", entry.id)),
        sha1: c.sha1.clone(),
        size: c.size,
    }];
    for l in &libs {
        jobs.push(Job {
            url: l.download.url.clone(),
            path: paths::libraries_dir().join(&l.rel_path),
            sha1: l.download.sha1.clone(),
            size: l.download.size,
        });
    }
    if let Some(lc) = meta.logging.as_ref().and_then(|l| l.client.as_ref()) {
        jobs.push(Job {
            url: lc.file.url.clone(),
            path: paths::assets_dir().join("log_configs").join(&lc.file.id),
            sha1: lc.file.sha1.clone(),
            size: lc.file.size,
        });
    }
    run_jobs(app, client, "Klient i biblioteki", jobs).await?;

    if loader == "neoforge" || loader == "forge" {
        if loader == "forge" {
            apply_forge(app, client, &mut meta, loader_version, java_manual).await?;
        } else {
            apply_neoforge(app, client, &mut meta, loader_version, java_manual).await?;
        }
        libs = meta.active_libraries();
        // Instalator pobrał już większość bibliotek – dociągamy tylko brakujące.
        let jobs: Vec<Job> = libs
            .iter()
            .filter(|l| !paths::libraries_dir().join(&l.rel_path).is_file())
            .map(|l| Job {
                url: l.download.url.clone(),
                path: paths::libraries_dir().join(&l.rel_path),
                sha1: l.download.sha1.clone(),
                size: l.download.size,
            })
            .collect();
        if loader == "forge" {
            // Stare profile Forge wymieniają też biblioteki serwerowe/martwe – nie przerywamy przez nie instalacji.
            if let Err(e) = run_jobs(app, client, "Biblioteki Forge", jobs).await {
                log(app, "launcher", format!("⚠ nie wszystkie biblioteki Forge zostały pobrane: {e:#}"));
            }
        } else {
            run_jobs(app, client, "Biblioteki NeoForge", jobs).await?;
        }
    }

    // assety
    let jobs = index
        .objects
        .values()
        .map(|o| {
            let p = &o.hash[..2];
            Job {
                url: format!("https://resources.download.minecraft.net/{p}/{}", o.hash),
                path: paths::assets_dir().join("objects").join(p).join(&o.hash),
                sha1: Some(o.hash.clone()),
                size: Some(o.size),
            }
        })
        .collect();
    run_jobs(app, client, "Zasoby (assets)", jobs).await?;

    // natives + ewentualne assety w układzie legacy
    let ndir = paths::natives_dir(&entry.id);
    let native_jars: Vec<(PathBuf, Vec<String>)> = libs
        .iter()
        .filter(|l| l.native)
        .map(|l| (paths::libraries_dir().join(&l.rel_path), l.exclude.clone()))
        .collect();
    let legacy_target = if index.map_to_resources {
        Some(game_dir.join("resources"))
    } else if index.r#virtual {
        Some(paths::assets_dir().join("virtual").join("legacy"))
    } else {
        None
    };
    let objects: Vec<(String, String)> = if legacy_target.is_some() {
        index.objects.iter().map(|(k, v)| (k.clone(), v.hash.clone())).collect()
    } else {
        vec![]
    };

    tauri::async_runtime::spawn_blocking(move || -> Result<()> {
        let _ = std::fs::remove_dir_all(&ndir);
        std::fs::create_dir_all(&ndir)?;
        for (jar, exclude) in native_jars {
            extract_natives(&jar, &ndir, &exclude)
                .with_context(|| format!("rozpakowywanie natives z {}", jar.display()))?;
        }
        if let Some(target) = legacy_target {
            for (name, hash) in objects {
                let dst = target.join(&name);
                if dst.exists() {
                    continue;
                }
                if let Some(p) = dst.parent() {
                    std::fs::create_dir_all(p)?;
                }
                std::fs::copy(paths::assets_dir().join("objects").join(&hash[..2]).join(&hash), dst)?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| anyhow!("{e}"))??;

    log(app, "launcher", format!("Wersja {} gotowa.", entry.id));
    Ok(meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ver_key_orders_numerically() {
        assert!(ver_key("14.23.5.2864") > ver_key("14.23.5.2859"));
        assert!(ver_key("10.13.4.1614-1.7.10") > ver_key("10.13.4.999"));
    }

    #[test]
    #[ignore = "wymaga sieci"]
    fn forge_versions_resolve() {
        tauri::async_runtime::block_on(async {
            let c = reqwest::Client::new();
            assert_eq!(forge_full_version(&c, "1.7.10", None).await.unwrap(), "1.7.10-10.13.4.1614-1.7.10");
            assert_eq!(forge_full_version(&c, "1.12.2", None).await.unwrap(), "1.12.2-14.23.5.2859");
            assert_eq!(forge_full_version(&c, "1.20.1", Some("47.3.0")).await.unwrap(), "1.20.1-47.3.0");
            assert!(forge_full_version(&c, "1.99", None).await.is_err());
        });
    }
}

#[cfg(test)]
mod legacy_tests {
    /// Ręczny test: `LEGACY_FORGE_JAR=/ścieżka/installer.jar XDG_DATA_HOME=/tmp/x cargo test --lib legacy -- --ignored`
    #[test]
    #[ignore = "wymaga pobranego instalatora Forge 1.7.10"]
    fn legacy_install_writes_profile_and_universal_jar() {
        let jar = std::path::PathBuf::from(std::env::var("LEGACY_FORGE_JAR").unwrap());
        let (id, legacy) = super::forge_installer_info(&jar).unwrap();
        assert!(legacy);
        assert_eq!(super::install_legacy_forge(&jar).unwrap(), id);
        let json = crate::paths::version_dir(&id).join(format!("{id}.json"));
        let meta: serde_json::Value = serde_json::from_slice(&std::fs::read(json).unwrap()).unwrap();
        assert_eq!(meta["mainClass"], "net.minecraft.launchwrapper.Launch");
        assert!(crate::paths::libraries_dir().join("net/minecraftforge/forge/1.7.10-10.13.4.1614-1.7.10/forge-1.7.10-10.13.4.1614-1.7.10.jar").is_file());
    }
}
