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
    // SemVer 2.0: dokładnie trzy liczby bez zer wiodących (`0.01.1` i `1.2` nie są poprawnymi wersjami)
    let nums: Vec<&str> = core.split('.').collect();
    if nums.len() != 3 || nums.iter().any(|n| n.len() > 1 && n.starts_with('0')) {
        return None;
    }
    let mut it = nums.iter().map(|p| p.parse::<u64>().ok());
    Some(([it.next()??, it.next()??, it.next()??], pre))
}

/// Naruszenia polityki wersjonowania (`docs/versioning.md`) – to lint dla twórców wydań, nie filtr kanałów.
/// Zwraca kody: `invalid`, `leadingZero`, `rcNoDot` (np. `rc2` zamiast `rc.2`), `rcOnPatch` (RC dla wydania PATCH).
#[cfg_attr(not(test), allow(dead_code))] // wykorzystywane przez testy i skrypty wydań
pub fn policy_issues(version: &str) -> Vec<&'static str> {
    let v = version.trim().trim_start_matches('v');
    let v = v.split('+').next().unwrap_or_default();
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let nums: Vec<&str> = core.split('.').collect();
    if nums.len() != 3 || nums.iter().any(|n| n.is_empty() || !n.chars().all(|c| c.is_ascii_digit())) {
        return vec!["invalid"];
    }
    let mut out = Vec::new();
    let numeric_zero = |n: &str| n.len() > 1 && n.starts_with('0') && n.chars().all(|c| c.is_ascii_digit());
    if nums.iter().any(|n| numeric_zero(n)) || pre.is_some_and(|p| p.split('.').any(numeric_zero)) {
        out.push("leadingZero");
    }
    if let Some(first) = pre.and_then(|p| p.split('.').next()) {
        let lower = first.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("rc") {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                out.push("rcNoDot");
            }
            if nums[2] != "0" {
                out.push("rcOnPatch");
            }
        }
    }
    out
}

/// Pierwszy identyfikator prerelease `<litery><cyfry>` (np. `rc2`, `nightly1`) traktujemy jak `<litery>.<cyfry>`,
/// dzięki czemu `nightly2` < `nightly10` (porównanie liczbowe, nie tekstowe). Zapisy z myślnikiem (`nightly-11`) zostają bez zmian.
fn normalize_pre(pre: Vec<String>) -> Vec<String> {
    match pre.split_first() {
        Some((first, rest)) => {
            let split = first.find(|c: char| c.is_ascii_digit()).unwrap_or(first.len());
            let (word, num) = first.split_at(split);
            if matches!(word.to_ascii_lowercase().as_str(), "rc" | "nightly" | "notr") && !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                let mut v = vec![word.to_ascii_lowercase(), num.to_string()];
                v.extend_from_slice(rest);
                v
            } else {
                pre
            }
        }
        None => pre,
    }
}

/// Porównanie wersji wg SemVer (prerelease < wydanie; identyfikatory liczbowe < tekstowe).
/// `rc` < `rc.1` < `rc.2`; dawny zapis `rc2` jest równoważny `rc.2`.
pub fn cmp_versions(a: &str, b: &str) -> Ordering {
    let (Some((ca, pa)), Some((cb, pb))) = (parse(a), parse(b)) else { return Ordering::Equal };
    let (pa, pb) = (normalize_pre(pa), normalize_pre(pb));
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

/// Kanały aktualizacji: `stable` (tylko pełne wydania), `rc` (+ `-rc.*`), `nightly` (+ `-nightly*` i `-notr*`).
/// Dawne nazwy: `release` → stable, `notr` (i inne) → nightly.
pub fn normalize_channel(c: &str) -> &'static str {
    match c {
        "stable" | "release" => "stable",
        "rc" => "rc",
        _ => "nightly",
    }
}

/// Kanał, do którego należy wydanie: `stable` (bez przyrostka), `rc` (`-rc.N` / `-rcN`), w przeciwnym razie `nightly`
/// (`-nightlyN`, `-notr*`, nieznane przyrostki oraz pełny numer oznaczony na GitHubie jako prerelease).
pub fn channel_of(tag: &str, prerelease_flag: bool) -> Option<&'static str> {
    let (_, pre) = parse(tag)?;
    let pre = normalize_pre(pre);
    Some(match pre.first().map(|p| p.to_ascii_lowercase()) {
        None if prerelease_flag => "nightly",
        None => "stable",
        Some(p) if p == "rc" => "rc",
        Some(_) => "nightly",
    })
}

/// Czy wydanie o danym tagu wchodzi w skład kanału (każdy szerszy kanał zawiera węższe).
fn in_channel(channel: &str, tag: &str, prerelease_flag: bool) -> bool {
    let Some(kind) = channel_of(tag, prerelease_flag) else { return false };
    match normalize_channel(channel) {
        "nightly" => true,
        "rc" => kind != "nightly",
        _ => kind == "stable",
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

/// Odpowiedź GitHub Releases jest cache'owana w pamięci (oszczędność limitu zapytań API).
const CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(300);
/// Wymuszone odświeżenie jest honorowane najwyżej raz na tyle sekund.
const FORCE_MIN_AGE: std::time::Duration = std::time::Duration::from_secs(30);

fn releases_cache() -> &'static std::sync::Mutex<Option<(std::time::Instant, Value)>> {
    static C: std::sync::OnceLock<std::sync::Mutex<Option<(std::time::Instant, Value)>>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

async fn fetch_releases(client: &reqwest::Client, force: bool) -> Result<Value> {
    let cached = releases_cache().lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some((at, v)) = &cached {
        let age = at.elapsed();
        if age < CACHE_TTL && !(force && age >= FORCE_MIN_AGE) {
            return Ok(v.clone());
        }
    }
    let fetched = async {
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
        Ok(resp.error_for_status()?.json::<Value>().await?)
    }
    .await;
    match fetched {
        Ok(v) => {
            *releases_cache().lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), v.clone()));
            Ok(v)
        }
        // przy błędzie sieci/limicie pokaż ostatnią znaną listę zamiast pustki
        Err(e) => cached.map(|(_, v)| v).ok_or(e),
    }
}

pub async fn check(client: &reqwest::Client, channel: &str, force: bool) -> Result<UpdateCheck> {
    let channel = normalize_channel(channel);
    let json = fetch_releases(client, force).await?;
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

/// Wydanie na liście wersji wybranego kanału.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseEntry {
    #[serde(flatten)]
    pub info: ReleaseInfo,
    /// Najnowsze wydanie kanału.
    pub latest: bool,
    /// To właśnie zainstalowana wersja.
    pub installed: bool,
}

const MAX_LIST: usize = 30;

/// Wydania kanału (malejąco wg wersji, bez szkiców), z oznaczeniem najnowszego i zainstalowanego.
pub fn list_from(releases: &Value, channel: &str) -> Vec<ReleaseEntry> {
    let mut out: Vec<ReleaseInfo> = releases
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["draft"].as_bool() != Some(true))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?.to_string();
            parse(&tag)?;
            in_channel(channel, &tag, r["prerelease"].as_bool() == Some(true)).then(|| ReleaseInfo {
                name: r["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&tag).to_string(),
                url: r["html_url"].as_str().unwrap_or_default().to_string(),
                notes: String::new(),
                prerelease: r["prerelease"].as_bool() == Some(true),
                published_at: r["published_at"].as_str().unwrap_or_default().to_string(),
                tag,
            })
        })
        .collect();
    out.sort_by(|a, b| cmp_versions(&b.tag, &a.tag));
    out.truncate(MAX_LIST);
    out.into_iter()
        .enumerate()
        .map(|(i, info)| {
            let installed = cmp_versions(&info.tag, CURRENT) == Ordering::Equal;
            ReleaseEntry { info, latest: i == 0, installed }
        })
        .collect()
}

pub async fn list(client: &reqwest::Client, channel: &str, force: bool) -> Result<Vec<ReleaseEntry>> {
    Ok(list_from(&fetch_releases(client, force).await?, normalize_channel(channel)))
}

/// Czy `tag` jest dozwolonym wydaniem kanału (instalować wolno tylko wersje z listy, nie dowolny tag).
pub async fn find_in_channel(client: &reqwest::Client, channel: &str, tag: &str) -> Result<ReleaseEntry> {
    list(client, channel, false)
        .await?
        .into_iter()
        .find(|r| r.info.tag == tag)
        .ok_or_else(|| anyhow::anyhow!("Wersja {tag} nie należy do wybranego kanału"))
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
        assert_eq!(pick(&r, "stable").unwrap().tag, "v0.1.0");
        assert_eq!(pick(&r, "notr").unwrap().tag, "v0.3.0-notr.1");
        let newer = json!([{"tag_name":"v0.3.0-notr.2","prerelease":true},{"tag_name":"v0.3.0","prerelease":false}]);
        assert_eq!(pick(&newer, "nightly").unwrap().tag, "v0.3.0");
        assert_eq!(pick(&newer, "release").unwrap().tag, "v0.3.0");
    }

    #[test]
    fn documented_precedence_chain() {
        use Ordering::*;
        let chain = ["0.1.1-rc.4", "0.2.0-rc.1", "0.2.0-rc.2", "0.2.0", "0.2.1", "0.10.0"];
        for w in chain.windows(2) {
            assert_eq!(cmp_versions(w[0], w[1]), Less, "{} < {}", w[0], w[1]);
            assert_eq!(cmp_versions(w[1], w[0]), Greater);
        }
        assert_eq!(cmp_versions("0.2.1", "0.2.1"), Equal);
        // PATCH nie jest prereleasem: 0.2.1 jest zwykłym wydaniem Stable, a 0.2.1-rc.1 (wyjątek hotfixowy) stoi przed nim
        assert_eq!(channel_of("0.2.1", false), Some("stable"));
        assert_eq!(channel_of("0.2.1-rc.1", true), Some("rc"));
        assert_eq!(cmp_versions("0.2.1-rc.1", "0.2.1"), Less);
        assert_eq!(cmp_versions("0.2.0", "0.2.1-rc.1"), Less);
    }

    #[test]
    fn policy_lint_flags_forbidden_forms() {
        assert!(policy_issues("0.2.0").is_empty());
        assert!(policy_issues("v0.2.0-rc.1").is_empty());
        assert!(policy_issues("0.2.1").is_empty());
        assert!(policy_issues("0.1.2-nightly1").is_empty());
        assert_eq!(policy_issues("0.2.0-rc2"), vec!["rcNoDot"]);
        assert_eq!(policy_issues("0.2.1-rc.1"), vec!["rcOnPatch"]);
        assert_eq!(policy_issues("0.2.01"), vec!["leadingZero"]);
        assert_eq!(policy_issues("0.2.0-rc.01"), vec!["leadingZero"]);
        assert_eq!(policy_issues("0.2"), vec!["invalid"]);
        assert_eq!(policy_issues("latest"), vec!["invalid"]);
    }

    #[test]
    fn parser_rejects_leading_zeros_and_short_versions() {
        assert!(parse("0.01.1").is_none());
        assert!(parse("1.2").is_none());
        assert!(parse("1.2.3.4").is_none());
        assert!(parse("0.2.0-rc.1").is_some());
        assert!(!in_channel("nightly", "v0.2.01", true));
    }

    #[test]
    fn channel_classification() {
        for (tag, flag, want) in [
            ("v0.1.1", false, "stable"),
            ("0.1.1-rc.2", true, "rc"),
            ("0.1.1-rc2", true, "rc"),
            ("0.1.2-nightly1", true, "nightly"),
            ("0.1.0-nightly-11", true, "nightly"),
            ("0.1.2-beta.1", true, "nightly"),
            ("0.1.2", true, "nightly"), // pełny numer oznaczony jako prerelease nie trafia do Stable
        ] {
            assert_eq!(channel_of(tag, flag), Some(want), "{tag}");
        }
        assert_eq!(channel_of("latest", false), None);
    }

    #[test]
    fn eligibility_matrix() {
        let (st, rc, nt) = (("v0.1.1", false), ("v0.1.1-rc.2", true), ("v0.1.2-nightly1", true));
        for (ch, s, r, n) in [("stable", true, false, false), ("rc", true, true, false), ("nightly", true, true, true)] {
            assert_eq!(in_channel(ch, st.0, st.1), s, "{ch} stable");
            assert_eq!(in_channel(ch, rc.0, rc.1), r, "{ch} rc");
            assert_eq!(in_channel(ch, nt.0, nt.1), n, "{ch} nightly");
        }
    }

    #[test]
    fn prerelease_ordering() {
        use Ordering::*;
        assert_eq!(cmp_versions("0.1.1-rc.2", "0.1.1-rc.10"), Less);
        assert_eq!(cmp_versions("0.1.2-nightly2", "0.1.2-nightly10"), Less);
        assert_eq!(cmp_versions("0.1.2-nightly1", "0.1.2-nightly1"), Equal);
        assert_eq!(cmp_versions("0.1.1-rc.7", "0.1.1"), Less);
        assert_eq!(cmp_versions("0.1.1", "0.1.2-nightly1"), Less);
        assert_eq!(cmp_versions("0.1.2-nightly1", "0.1.1-rc.9"), Greater);
    }

    #[test]
    fn pick_routes_each_channel_to_its_own_latest() {
        let rel = serde_json::json!([
            {"tag_name":"v0.1.2-nightly10","prerelease":true},
            {"tag_name":"v0.1.2-nightly2","prerelease":true},
            {"tag_name":"v0.1.1-rc.2","prerelease":true},
            {"tag_name":"v0.1.1","prerelease":false},
        ]);
        assert_eq!(pick(&rel, "stable").unwrap().tag, "v0.1.1");
        assert_eq!(pick(&rel, "rc").unwrap().tag, "v0.1.1");
        assert_eq!(pick(&rel, "nightly").unwrap().tag, "v0.1.2-nightly10");
    }

    #[test]
    fn nightly1_orders_above_stable_0_1_1() {
        assert_eq!(cmp_versions("0.1.2-nightly1", "0.1.1"), Ordering::Greater);
        assert_eq!(cmp_versions("0.1.2-nightly1", "0.1.2"), Ordering::Less);
        assert!(in_channel("nightly", "v0.1.2-nightly1", true));
        assert!(!in_channel("stable", "v0.1.2-nightly1", true));
        assert!(!in_channel("rc", "v0.1.2-nightly1", true));
    }

    #[test]
    fn rc_and_nightly_channels() {
        let r = json!([
            {"tag_name":"v0.2.0-nightly-3","prerelease":true},
            {"tag_name":"v0.2.0-rc.2","prerelease":true},
            {"tag_name":"v0.2.0-rc.1","prerelease":true},
            {"tag_name":"v0.1.0","prerelease":false},
            {"tag_name":"v0.1.0-notr.9","prerelease":true}
        ]);
        let tags = |c: &str| list_from(&r, c).into_iter().map(|e| e.info.tag).collect::<Vec<_>>();
        assert_eq!(tags("stable"), ["v0.1.0"]);
        assert_eq!(tags("rc"), ["v0.2.0-rc.2", "v0.2.0-rc.1", "v0.1.0"]);
        // nightly obejmuje wszystko; `nightly-3` < `rc.*` w porządku SemVer (porównanie tekstowe)
        assert_eq!(tags("nightly").len(), 5);
        let l = list_from(&r, "rc");
        assert!(l[0].latest && !l[1].latest);
        assert!(in_channel("rc", "v0.1.1-rc2", true) && !in_channel("stable", "v0.1.1-rc2", true));
        assert!(in_channel("rc", "v0.1.1-rc.2", true) && in_channel("rc", "v0.1.1-rc", true) && !in_channel("stable", "v0.1.1-rc.2", true));
        assert_eq!(cmp_versions("0.1.1-rc.2", "0.1.1-rc"), Ordering::Greater);
        assert_eq!(cmp_versions("0.1.1-rc.2", "0.1.1-rc.1"), Ordering::Greater);
        assert_eq!(cmp_versions("0.1.1-rc.1", "0.1.1-rc"), Ordering::Greater);
        assert_eq!(cmp_versions("0.1.1-rc.10", "0.1.1-rc.9"), Ordering::Greater);
        // zgodność wsteczna: rc2 ≡ rc.2
        assert_eq!(cmp_versions("0.1.1-rc2", "0.1.1-rc.2"), Ordering::Equal);
        assert_eq!(cmp_versions("0.1.1-rc2", "0.1.1-rc.1"), Ordering::Greater);
        assert_eq!(cmp_versions("0.1.1-rc.2", "0.1.1-rc3"), Ordering::Less);
        // wydanie końcowe wyższe od każdego RC, a RC od wersji poprzedniej
        assert_eq!(cmp_versions("0.1.1", "0.1.1-rc.2"), Ordering::Greater);
        assert_eq!(cmp_versions("0.1.1-rc.2", "0.1.0"), Ordering::Greater);
        assert_eq!(normalize_channel("release"), "stable");
        assert_eq!(normalize_channel("notr"), "nightly");
        assert_eq!(normalize_channel("rc"), "rc");
    }
}
