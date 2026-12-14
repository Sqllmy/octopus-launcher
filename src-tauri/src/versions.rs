//! Manifest wersji z launchermeta.mojang.com (z lokalnym cache na wypadek braku sieci).

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use crate::paths;

const MANIFEST_URL: &str = "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
    #[serde(default)]
    pub sha1: Option<String>,
}

#[derive(Deserialize)]
struct Manifest {
    versions: Vec<VersionEntry>,
}

pub async fn fetch(client: &reqwest::Client) -> Result<Vec<VersionEntry>> {
    let online = async {
        let bytes = client
            .get(MANIFEST_URL)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        anyhow::Ok(bytes)
    }
    .await;

    match online {
        Ok(bytes) => {
            let m: Manifest = serde_json::from_slice(&bytes)?;
            let _ = tokio::fs::create_dir_all(paths::cache_dir()).await;
            let _ = tokio::fs::write(paths::manifest_cache(), &bytes).await;
            Ok(m.versions)
        }
        Err(e) => match tokio::fs::read(paths::manifest_cache()).await {
            Ok(bytes) => Ok(serde_json::from_slice::<Manifest>(&bytes)?.versions),
            Err(_) => bail!("Nie udało się pobrać manifestu wersji: {e}"),
        },
    }
}
