//! Własne środowiska Java (Eclipse Temurin z API Adoptium) w `runtimes/java-<ver>/`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use tauri::AppHandle;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::events::java_progress;
use crate::paths;

pub const SUPPORTED: [u32; 5] = [8, 16, 17, 21, 25];

struct Package {
    link: String,
    sha256: String,
    size: u64,
}

/// Pobiera z API Adoptium adres archiwum JRE wraz z jego sumą SHA-256.
async fn adoptium_package(client: &reqwest::Client, major: u32) -> Result<Package> {
    let os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x64" };
    // Temurin 16 nie ma obrazu JRE – wtedy bierzemy JDK (ta sama struktura katalogów, `bin/java`)
    let mut v = serde_json::Value::Null;
    for image in ["jre", "jdk"] {
        let url = format!("https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture={arch}&image_type={image}&os={os}&vendor=eclipse");
        v = client.get(url).send().await?.error_for_status().context("API Adoptium")?.json().await?;
        if v.as_array().is_some_and(|a| !a.is_empty()) {
            break;
        }
    }
    let pkg = &v[0]["binary"]["package"];
    let (link, sha256) = (pkg["link"].as_str(), pkg["checksum"].as_str());
    match (link, sha256) {
        (Some(l), Some(h)) if h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()) => {
            Ok(Package { link: l.to_string(), sha256: h.to_string(), size: pkg["size"].as_u64().unwrap_or(0) })
        }
        _ => bail!("API Adoptium nie zwróciło archiwum z sumą kontrolną dla Javy {major}"),
    }
}

pub fn runtime_dir(major: u32) -> PathBuf {
    paths::runtimes_dir().join(format!("java-{major}"))
}

/// Ścieżka do `bin/java` zainstalowanego środowiska (katalog nadrzędny w archiwum bywa różny).
pub fn find_java(major: u32) -> Option<PathBuf> {
    let base = runtime_dir(major);
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    let direct = base.join("bin").join(exe);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(&base)
        .ok()?
        .flatten()
        .map(|e| e.path().join("bin").join(exe))
        .find(|p| p.is_file())
}

fn extract(app: &AppHandle, major: u32, archive: &Path, tmp: &Path) -> Result<()> {
    let _ = std::fs::remove_dir_all(tmp);
    std::fs::create_dir_all(tmp)?;
    let mut budget = crate::net::Budget::new(100_000, 3 * 1024 * 1024 * 1024);

    let mut magic = [0u8; 2];
    std::fs::File::open(archive)?.read_exact(&mut magic)?;

    if &magic == b"PK" {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
        let n = zip.len();
        for i in 0..n {
            let mut e = zip.by_index(i)?;
            budget.entry()?;
            if let Some(rel) = e.enclosed_name() {
                if e.is_dir() {
                    crate::fsutil::safe_join_create(tmp, &rel.join("x")).map(|_| ())?;
                } else if !e.is_symlink() {
                    let out = crate::fsutil::safe_join_create(tmp, &rel)?;
                    budget.copy(&mut e, &mut crate::fsutil::create_regular(&out)?)?;
                }
            }
            if i % 40 == 0 || i + 1 == n {
                java_progress(app, major, "extract", i as u64 + 1, n as u64);
            }
        }
    } else {
        let gz = flate2::read::GzDecoder::new(std::fs::File::open(archive)?);
        let mut ar = tar::Archive::new(gz);
        ar.set_preserve_permissions(true);
        let mut count = 0u64;
        for entry in ar.entries()? {
            let mut entry = entry?;
            budget.entry()?;
            let kind = entry.header().entry_type();
            if kind.is_symlink() || kind.is_hard_link() {
                // dowiązania są dozwolone tylko, jeśli ich cel pozostaje wewnątrz archiwum
                let path = entry.path()?.into_owned();
                let target = entry.link_name()?.map(|t| t.into_owned()).unwrap_or_default();
                let ok = if kind.is_symlink() { crate::net::link_stays_inside(&path, &target) } else { crate::net::link_stays_inside(Path::new("x"), &target) };
                if !ok {
                    continue;
                }
            } else if kind.is_file() {
                if entry.size() > 2 * 1024 * 1024 * 1024 {
                    bail!("plik w archiwum jest zbyt duży");
                }
                budget.add(entry.size())?;
            }
            entry.unpack_in(tmp)?;
            count += 1;
            if count.is_multiple_of(150) {
                java_progress(app, major, "extract", count, 0);
            }
        }
    }
    Ok(())
}

pub async fn install(app: &AppHandle, client: &reqwest::Client, major: u32) -> Result<()> {
    if !SUPPORTED.contains(&major) {
        bail!("Nieobsługiwana wersja Javy: {major}");
    }
    let root = paths::runtimes_dir();
    tokio::fs::create_dir_all(&root).await?;
    let archive = root.join(format!(".java-{major}.download"));

    let pkg = adoptium_package(client, major).await?;
    let _ = tokio::fs::remove_file(&archive).await;
    crate::net::check_url(&pkg.link)?;
    let mut resp = client.get(&pkg.link).send().await?.error_for_status().context("pobieranie Javy")?;
    let total = resp.content_length().unwrap_or(pkg.size);
    // archiwum + rozpakowana Java ≈ 3× rozmiar pobierania
    crate::fsutil::ensure_free_space(&root, total.saturating_mul(3))?;
    let limit = pkg.size.max(1).saturating_mul(2).min(1024 * 1024 * 1024);
    let mut file = tokio::fs::OpenOptions::new().write(true).create_new(true).open(&archive).await?;
    let mut hasher = Sha256::new();
    let (mut done, mut last) = (0u64, Instant::now());
    java_progress(app, major, "download", 0, total);
    let res: Result<()> = async {
        while let Some(chunk) = resp.chunk().await? {
            done += chunk.len() as u64;
            if done > limit {
                bail!("archiwum Javy jest większe niż oczekiwano");
            }
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
            if last.elapsed() >= Duration::from_millis(120) {
                java_progress(app, major, "download", done, total);
                last = Instant::now();
            }
        }
        file.flush().await?;
        Ok(())
    }
    .await;
    drop(file);
    if let Err(e) = res {
        let _ = tokio::fs::remove_file(&archive).await;
        return Err(e);
    }
    let got = hex::encode(hasher.finalize());
    if !got.eq_ignore_ascii_case(&pkg.sha256) {
        let _ = tokio::fs::remove_file(&archive).await;
        bail!("Zła suma SHA-256 archiwum Javy (oczekiwano {}, jest {got})", pkg.sha256);
    }
    java_progress(app, major, "download", done, total.max(done));

    let tmp = root.join(format!(".java-{major}.tmp"));
    let dest = runtime_dir(major);
    {
        let (app, archive, tmp) = (app.clone(), archive.clone(), tmp.clone());
        tauri::async_runtime::spawn_blocking(move || extract(&app, major, &archive, &tmp))
            .await
            .map_err(|e| anyhow!("{e}"))??;
    }
    // poprzednia wersja zostaje jako kopia, dopóki nowa nie przejdzie weryfikacji (rollback przy błędzie)
    let backup = root.join(format!(".java-{major}.bak"));
    let _ = tokio::fs::remove_dir_all(&backup).await;
    let had_old = dest.is_dir() && tokio::fs::rename(&dest, &backup).await.is_ok();
    if let Err(e) = tokio::fs::rename(&tmp, &dest).await {
        if had_old {
            let _ = tokio::fs::rename(&backup, &dest).await;
        }
        let _ = tokio::fs::remove_dir_all(&tmp).await;
        return Err(e.into());
    }
    let _ = tokio::fs::remove_file(&archive).await;

    #[cfg(unix)]
    if let Some(java) = find_java(major) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(java, std::fs::Permissions::from_mode(0o755));
    }
    if find_java(major).is_none() {
        let _ = tokio::fs::remove_dir_all(&dest).await;
        if had_old {
            let _ = tokio::fs::rename(&backup, &dest).await;
        }
        bail!("Po rozpakowaniu nie znaleziono pliku java");
    }
    let _ = tokio::fs::remove_dir_all(&backup).await;
    java_progress(app, major, "done", 1, 1);
    Ok(())
}

/// Wynik instalacji jednej wersji w pakiecie.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BundleItem {
    pub major: u32,
    /// "installed" | "skipped" | "failed" | "rolledBack"
    pub status: &'static str,
    pub error: Option<String>,
}

/// Instaluje wszystkie wersje z `SUPPORTED` po kolei (pomija już zainstalowane).
/// Przy błędzie którejkolwiek wycofuje wersje doinstalowane w tym przebiegu, więc pakiet jest „wszystko albo nic”.
pub async fn install_bundle(app: &AppHandle, client: &reqwest::Client) -> Vec<BundleItem> {
    let mut out: Vec<BundleItem> = Vec::new();
    let mut fresh: Vec<u32> = Vec::new();
    for major in SUPPORTED {
        if find_java(major).is_some() {
            out.push(BundleItem { major, status: "skipped", error: None });
            java_progress(app, major, "done", 1, 1);
            continue;
        }
        match install(app, client, major).await {
            Ok(()) => {
                fresh.push(major);
                out.push(BundleItem { major, status: "installed", error: None });
            }
            Err(e) => {
                java_progress(app, major, "error", 0, 0);
                out.push(BundleItem { major, status: "failed", error: Some(format!("{e:#}")) });
                for m in fresh.drain(..) {
                    if remove(m).is_ok() {
                        if let Some(it) = out.iter_mut().find(|i| i.major == m) {
                            it.status = "rolledBack";
                        }
                        java_progress(app, m, "rollback", 0, 0);
                    }
                }
                // pozostałych wersji nie ruszamy – lista pokazuje, co zostało pominięte
                let rest: Vec<u32> = SUPPORTED.iter().copied().filter(|m| !out.iter().any(|i| i.major == *m)).collect();
                out.extend(rest.into_iter().map(|major| BundleItem { major, status: "skipped", error: None }));
                break;
            }
        }
    }
    out
}

pub fn remove(major: u32) -> Result<()> {
    let d = runtime_dir(major);
    if d.is_dir() {
        std::fs::remove_dir_all(d)?;
    }
    Ok(())
}
