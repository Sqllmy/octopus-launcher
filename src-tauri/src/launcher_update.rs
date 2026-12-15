//! Sprawdzanie aktualizacji launchera przez GitHub Releases zgodnie z wybranym kanałem.

use std::cmp::Ordering;

use anyhow::{bail, Result};
use serde::Serialize;
use serde_json::Value;

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfo {
    pub tag: String,
    pub name: String,
    pub url: String,
    pub notes: String,
    pub prerelease: bool,
    pub published_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub current: String,
    pub channel: String,
    pub latest: Option<ReleaseInfo>,
    pub update_available: bool,
    pub checked_at: u64,
}

/// (rdzeń, prerelease); prerelease puste = wydanie stabilne.
fn parse(v: &str) -> Option<([u64; 3], Vec<String>)> {
    let v = v.trim().trim_start_matches('v');
    let v = v.split('+').next()?;
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, p.split('.').map(String::from).collect()),
        None => (v, vec![]),
    };
    let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
    Some(([it.next()??, it.next()??, it.next()??], pre))
}

/// Porównanie wersji wg SemVer (prerelease < wydanie; identyfikatory liczbowe < tekstowe).
pub fn cmp_versions(a: &str, b: &str) -> Ordering {
    let (Some((ca, pa)), Some((cb, pb))) = (parse(a), parse(b)) else { return Ordering::Equal };
    ca.cmp(&cb).then_with(|| match (pa.is_empty(), pb.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => {
            for (x, y) in pa.iter().zip(pb.iter()) {
                let o = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(n), Ok(m)) => n.cmp(&m),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    _ => x.cmp(y),
                };
                if o != Ordering::Equal {
                    return o;
                }
            }
            pa.len().cmp(&pb.len())
        }
    })
}

/// Czy wydanie o danym tagu wchodzi w skład kanału.
/// `release` – tylko pełne wydania `X.Y.Z`; `notr` – buildy `X.Y.Z-notr*` oraz pełne wydania.
fn in_channel(channel: &str, tag: &str, prerelease_flag: bool) -> bool {
    let Some((_, pre)) = parse(tag) else { return false };
    let full = !prerelease_flag && pre.is_empty();
    match channel {
        "notr" => full || pre.first().is_some_and(|p| p.eq_ignore_ascii_case("notr") || p.to_ascii_lowercase().starts_with("nightly")),
        _ => full,
    }
}

/// Od tej wersji obowiązkowy jest ekran powitalny (intro); wcześniej tylko do testów (`OCTOPUS_FORCE_INTRO=1`).
pub const INTRO_ENFORCED_FROM: &str = "0.1.0-nightly-11";

pub fn intro_enforced() -> bool {
    std::env::var("OCTOPUS_FORCE_INTRO").is_ok_and(|v| !v.is_empty() && v != "0")
        || cmp_versions(CURRENT, INTRO_ENFORCED_FROM) != Ordering::Less
}

pub fn pick(releases: &Value, channel: &str) -> Option<ReleaseInfo> {
    releases
        .as_array()?
        .iter()
        .filter(|r| r["draft"].as_bool() != Some(true))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?.to_string();
            parse(&tag)?;
            in_channel(channel, &tag, r["prerelease"].as_bool() == Some(true)).then_some((tag, r))
        })
        .max_by(|a, b| cmp_versions(&a.0, &b.0))
        .map(|(tag, r)| ReleaseInfo {
            name: r["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&tag).to_string(),
            url: r["html_url"].as_str().unwrap_or_default().to_string(),
            notes: r["body"].as_str().unwrap_or_default().chars().take(2000).collect(),
            prerelease: r["prerelease"].as_bool() == Some(true),
            published_at: r["published_at"].as_str().unwrap_or_default().to_string(),
            tag,
        })
}

/// Adres `latest.json` wydania o danym tagu (manifest aktualizatora Tauri).
pub fn manifest_url(tag: &str) -> Result<String> {
    let path = REPOSITORY.trim_end_matches('/').strip_prefix("https://github.com/");
    match path {
        Some(p) if p.split('/').count() == 2 && !tag.is_empty() && !tag.contains(['/', '?', '#', ' ']) => {
            Ok(format!("https://github.com/{p}/releases/download/{tag}/latest.json"))
        }
        _ => bail!("Nieprawidłowy adres repozytorium lub tag wydania"),
    }
}

fn api_url() -> Result<String> {
    let path = REPOSITORY.trim_end_matches('/').strip_prefix("https://github.com/");
    match path {
        Some(p) if p.split('/').count() == 2 => Ok(format!("https://api.github.com/repos/{p}/releases?per_page=50")),
        _ => bail!("Nieprawidłowy adres repozytorium w Cargo.toml: {REPOSITORY}"),
    }
}

pub async fn check(client: &reqwest::Client, channel: &str) -> Result<UpdateCheck> {
    let resp = client
        .get(api_url()?)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        bail!("Nie znaleziono wydań w repozytorium {REPOSITORY} (brak wydań lub repozytorium jest prywatne)");
    }
    if resp.status() == reqwest::StatusCode::FORBIDDEN || resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
        bail!("GitHub odrzucił zapytanie (limit zapytań) – spróbuj ponownie później");
    }
    let json: Value = resp.error_for_status()?.json().await?;
    let latest = pick(&json, channel);
    let update_available = latest.as_ref().is_some_and(|r| cmp_versions(&r.tag, CURRENT) == Ordering::Greater);
    Ok(UpdateCheck {
        current: CURRENT.into(),
        channel: channel.into(),
        latest,
        update_available,
        checked_at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nightly_versions_and_intro_gate() {
        assert_eq!(cmp_versions("0.1.0-nightly-11", "0.1.0-nightly-10-b"), Ordering::Greater);
        assert_eq!(cmp_versions("0.1.0-nightly-10-b", INTRO_ENFORCED_FROM), Ordering::Less);
        assert!(in_channel("notr", "v0.1.0-nightly-11", true));
        assert!(!in_channel("release", "v0.1.0-nightly-11", true));
    }

    #[test]
    fn manifest_url_for_tag() {
        assert!(manifest_url("v0.1.0-notr.9").unwrap().ends_with("/releases/download/v0.1.0-notr.9/latest.json"));
        assert!(manifest_url("../x").is_err());
        assert!(manifest_url("").is_err());
    }

    #[test]
    fn semver_ordering() {
        assert_eq!(cmp_versions("0.1.0", "0.1.0-notr.1"), Ordering::Greater);
        assert_eq!(cmp_versions("v0.1.0-notr.2", "0.1.0-notr.1"), Ordering::Greater);
        assert_eq!(cmp_versions("0.1.0-notr.10", "0.1.0-notr.9"), Ordering::Greater);
        assert_eq!(cmp_versions("0.2.0-notr.1", "0.1.9"), Ordering::Greater);
    }

    #[test]
    fn channels_filter_releases() {
        let r = json!([
            {"tag_name":"v0.3.0-notr.1","prerelease":true},
            {"tag_name":"v0.2.0-beta.1","prerelease":true},
            {"tag_name":"v0.1.0","prerelease":false},
            {"tag_name":"v9.9.9","draft":true}
        ]);
        assert_eq!(pick(&r, "release").unwrap().tag, "v0.1.0");
        assert_eq!(pick(&r, "notr").unwrap().tag, "v0.3.0-notr.1");
        let newer = json!([{"tag_name":"v0.3.0-notr.2","prerelease":true},{"tag_name":"v0.3.0","prerelease":false}]);
        assert_eq!(pick(&newer, "notr").unwrap().tag, "v0.3.0");
        assert_eq!(pick(&newer, "release").unwrap().tag, "v0.3.0");
    }
}
