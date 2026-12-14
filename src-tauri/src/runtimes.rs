//! Własne środowiska Java (Eclipse Temurin z API Adoptium) w `runtimes/java-<ver>/`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use tauri::AppHandle;
use tokio::io::AsyncWriteExt;

use crate::events::java_progress;
use crate::paths;

pub const SUPPORTED: [u32; 3] = [8, 17, 21];

fn adoptium_url(major: u32) -> String {
    let os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x64" };
    format!("https://api.adoptium.net/v3/binary/latest/{major}/ga/{os}/{arch}/jre/hotspot/normal/eclipse")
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

    let mut magic = [0u8; 2];
    std::fs::File::open(archive)?.read_exact(&mut magic)?;

    if &magic == b"PK" {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
        let n = zip.len();
        for i in 0..n {
            let mut e = zip.by_index(i)?;
            if let Some(rel) = e.enclosed_name() {
                let out = tmp.join(rel);
                if e.is_dir() {
                    std::fs::create_dir_all(&out)?;
                } else {
                    if let Some(p) = out.parent() {
                        std::fs::create_dir_all(p)?;
                    }
                    std::io::copy(&mut e, &mut std::fs::File::create(&out)?)?;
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
            entry?.unpack_in(tmp)?;
            count += 1;
            if count % 150 == 0 {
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

    let mut resp = client
        .get(adoptium_url(major))
        .send()
        .await?
        .error_for_status()
        .context("API Adoptium")?;
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&archive).await?;
    let (mut done, mut last) = (0u64, Instant::now());
    java_progress(app, major, "download", 0, total);
    while let Some(chunk) = resp.chunk().await? {
        file.write_all(&chunk).await?;
        done += chunk.len() as u64;
        if last.elapsed() >= Duration::from_millis(120) {
            java_progress(app, major, "download", done, total);
            last = Instant::now();
        }
    }
    file.flush().await?;
    drop(file);
    java_progress(app, major, "download", done, total.max(done));

    let tmp = root.join(format!(".java-{major}.tmp"));
    let dest = runtime_dir(major);
    {
        let (app, archive, tmp) = (app.clone(), archive.clone(), tmp.clone());
        tauri::async_runtime::spawn_blocking(move || extract(&app, major, &archive, &tmp))
            .await
            .map_err(|e| anyhow!("{e}"))??;
    }
    let _ = tokio::fs::remove_dir_all(&dest).await;
    tokio::fs::rename(&tmp, &dest).await?;
    let _ = tokio::fs::remove_file(&archive).await;

    #[cfg(unix)]
    if let Some(java) = find_java(major) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(java, std::fs::Permissions::from_mode(0o755));
    }
    if find_java(major).is_none() {
        bail!("Po rozpakowaniu nie znaleziono pliku java");
    }
    java_progress(app, major, "done", 1, 1);
    Ok(())
}

pub fn remove(major: u32) -> Result<()> {
    let d = runtime_dir(major);
    if d.is_dir() {
        std::fs::remove_dir_all(d)?;
    }
    Ok(())
}
