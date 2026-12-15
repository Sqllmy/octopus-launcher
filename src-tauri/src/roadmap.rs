//! Roadmapa projektu z publicznej tablicy Trello (JSON), z prostym cache w pamięci.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use serde::Serialize;
use serde_json::Value;

pub const BOARD_URL: &str = "https://trello.com/b/hcJs9MOt";
const JSON_URL: &str = "https://trello.com/b/hcJs9MOt.json";
const TTL: Duration = Duration::from_secs(12 * 60);
/// Górny limit opisu karty (Markdown wydania może być długi, ale nie nieograniczony).
const MAX_DESC: usize = 20_000;

#[derive(Serialize, Clone)]
pub struct Label {
    pub name: String,
    pub color: String,
}

#[derive(Serialize, Clone)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub labels: Vec<Label>,
    pub url: String,
}

/// Wpis dziennika zmian: karta z listy „Fixes”.
#[derive(Serialize, Clone)]
pub struct ChangelogEntry {
    pub id: String,
    /// Nazwa karty, np. `v0.1.0-notr.5`.
    pub version: String,
    /// Opis karty (Markdown).
    pub body: String,
    pub labels: Vec<Label>,
    pub url: String,
    /// Nazwa listy Trello, z której pochodzi wpis.
    pub list: String,
}

/// Wpis z listy „News”: aktualność projektu.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NewsEntry {
    pub id: String,
    pub title: String,
    pub body: String,
    pub labels: Vec<Label>,
    pub url: String,
    pub list: String,
    /// Czas ostatniej aktywności karty (ISO 8601 z Trello).
    pub updated_at: String,
}

#[derive(Serialize, Clone)]
pub struct Column {
    pub id: String,
    pub name: String,
    pub cards: Vec<Card>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Roadmap {
    pub board_url: String,
    pub columns: Vec<Column>,
    /// Wpisy z listy „Fixes” w kolejności tablicy (pierwszy = najnowszy).
    pub changelog: Vec<ChangelogEntry>,
    /// Wpisy z listy „News” w kolejności tablicy (pierwszy = najnowszy).
    pub news: Vec<NewsEntry>,
    /// Unix-time pobrania danych.
    pub fetched_at: u64,
}

fn pos(v: &Value) -> f64 {
    v["pos"].as_f64().unwrap_or(f64::MAX)
}

fn labels(c: &Value) -> Vec<Label> {
    c["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| Label { name: x["name"].as_str().unwrap_or_default().trim().into(), color: x["color"].as_str().unwrap_or_default().into() })
        .collect()
}

fn text(c: &Value, key: &str) -> String {
    c[key].as_str().unwrap_or_default().trim().into()
}

fn is_changelog(list_name: &str) -> bool {
    list_name.to_lowercase().contains("fixes")
}

fn is_news(list_name: &str) -> bool {
    list_name.to_lowercase().contains("news")
}

/// Aktywne listy w kolejności tablicy, a w nich aktywne karty w kolejności list.
/// Listy „Fixes” trafiają do dziennika zmian, pozostałe do kolumn roadmapy.
pub fn parse(board: &Value) -> Roadmap {
    let mut lists: Vec<&Value> = board["lists"].as_array().into_iter().flatten().filter(|l| l["closed"].as_bool() != Some(true)).collect();
    lists.sort_by(|a, b| pos(a).total_cmp(&pos(b)));
    let cards: Vec<&Value> = board["cards"].as_array().into_iter().flatten().filter(|c| c["closed"].as_bool() != Some(true)).collect();
    let (mut columns, mut changelog, mut news) = (Vec::new(), Vec::new(), Vec::new());
    for l in lists {
        let id = l["id"].as_str().unwrap_or_default();
        let name = text(l, "name");
        let mut mine: Vec<&&Value> = cards.iter().filter(|c| c["idList"].as_str() == Some(id)).collect();
        mine.sort_by(|a, b| pos(a).total_cmp(&pos(b)));
        if is_changelog(&name) {
            changelog.extend(mine.into_iter().map(|c| ChangelogEntry {
                id: text(c, "id"),
                version: text(c, "name"),
                body: text(c, "desc").chars().take(MAX_DESC).collect(),
                labels: labels(c),
                url: text(c, "shortUrl"),
                list: name.clone(),
            }));
        } else if is_news(&name) {
            news.extend(mine.into_iter().map(|c| NewsEntry {
                id: text(c, "id"),
                title: text(c, "name"),
                body: text(c, "desc").chars().take(MAX_DESC).collect(),
                labels: labels(c),
                url: text(c, "shortUrl"),
                list: name.clone(),
                updated_at: text(c, "dateLastActivity"),
            }));
        } else {
            columns.push(Column {
                id: id.into(),
                name,
                cards: mine
                    .into_iter()
                    .map(|c| Card { id: text(c, "id"), name: text(c, "name"), desc: text(c, "desc").chars().take(MAX_DESC).collect(), labels: labels(c), url: text(c, "shortUrl") })
                    .collect(),
            });
        }
    }
    Roadmap {
        board_url: BOARD_URL.into(),
        columns,
        changelog,
        news,
        fetched_at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
    }
}

/// Ostatnio obejrzane wpisy (id najnowszej karty) – trwały stan nieprzeczytanych w Dzienniku zmian i News.
#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
pub struct Seen {
    #[serde(default)]
    pub changelog: String,
    #[serde(default)]
    pub news: String,
}

fn seen_path() -> std::path::PathBuf {
    crate::paths::root().join("feed-seen.json")
}

pub fn seen() -> Seen {
    std::fs::read(seen_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn mark_seen(kind: &str, id: &str) -> Result<()> {
    if id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        bail!("Niepoprawny identyfikator wpisu");
    }
    let mut s = seen();
    match kind {
        "changelog" => s.changelog = id.into(),
        "news" => s.news = id.into(),
        _ => bail!("Nieznany rodzaj wpisów"),
    }
    crate::fsutil::write_atomic(&seen_path(), serde_json::to_vec(&s)?)
}

fn cache() -> &'static Mutex<Option<(Instant, Roadmap)>> {
    static C: OnceLock<Mutex<Option<(Instant, Roadmap)>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

/// Zwraca dane z cache (do 12 min) albo pobiera je ponownie; `force` pomija cache.
pub async fn get(client: &reqwest::Client, force: bool) -> Result<Roadmap> {
    if !force {
        if let Some((at, r)) = cache().lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if at.elapsed() < TTL {
                return Ok(r.clone());
            }
        }
    }
    let resp = client.get(JSON_URL).header("Accept", "application/json").timeout(Duration::from_secs(20)).send().await?;
    if !resp.status().is_success() {
        bail!("Trello: HTTP {}", resp.status().as_u16());
    }
    let board: Value = resp.json().await?;
    if !board["lists"].is_array() {
        bail!("Trello: nieoczekiwany format danych");
    }
    let r = parse(&board);
    *cache().lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), r.clone()));
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn filters_closed_and_orders_by_pos() {
        let b = json!({
            "lists": [
                {"id":"b","name":" Planned ","closed":false,"pos":2},
                {"id":"a","name":"Ideas","closed":false,"pos":1},
                {"id":"x","name":"Old","closed":true,"pos":0}
            ],
            "cards": [
                {"id":"1","idList":"a","name":"Second","closed":false,"pos":20,"desc":"","labels":[]},
                {"id":"2","idList":"a","name":"First","closed":false,"pos":10,"desc":" opis ","labels":[{"name":"UI","color":"green"}],"shortUrl":"u"},
                {"id":"3","idList":"a","name":"Hidden","closed":true,"pos":1},
                {"id":"4","idList":"x","name":"InClosedList","closed":false,"pos":1}
            ]
        });
        let r = parse(&b);
        assert_eq!(r.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Ideas", "Planned"]);
        let names: Vec<_> = r.columns[0].cards.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["First", "Second"]);
        assert_eq!(r.columns[0].cards[0].desc, "opis");
        assert_eq!(r.columns[0].cards[0].labels[0].color, "green");
        assert!(r.columns[1].cards.is_empty());
    }

    #[test]
    fn splits_news_from_columns_and_changelog() {
        let b = json!({
            "lists": [
                {"id":"a","name":"Planned","closed":false,"pos":1},
                {"id":"n","name":"📢 News","closed":false,"pos":2},
                {"id":"f","name":"🐀 Fixes","closed":false,"pos":3}
            ],
            "cards": [
                {"id":"n2","idList":"n","name":"Stare","closed":false,"pos":20,"desc":"x","dateLastActivity":"2026-01-01T00:00:00Z"},
                {"id":"n1","idList":"n","name":"Nowe","closed":false,"pos":10,"desc":"**hej**","dateLastActivity":"2026-02-01T00:00:00Z"},
                {"id":"f1","idList":"f","name":"v1","closed":false,"pos":1,"desc":""}
            ]
        });
        let r = parse(&b);
        assert_eq!(r.columns.len(), 1);
        assert_eq!(r.news.iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), ["Nowe", "Stare"]);
        assert_eq!(r.news[0].updated_at, "2026-02-01T00:00:00Z");
        assert_eq!(r.changelog.len(), 1);
    }

    #[test]
    fn splits_changelog_from_columns() {
        let b = json!({
            "lists": [
                {"id":"a","name":"Planned","closed":false,"pos":1},
                {"id":"f","name":"🐀 Fixes","closed":false,"pos":2}
            ],
            "cards": [
                {"id":"2","idList":"f","name":"v0.1.0-notr.4","closed":false,"pos":20,"desc":"- stare"},
                {"id":"1","idList":"f","name":"v0.1.0-notr.5","closed":false,"pos":10,"desc":"## Nowe\n- rzecz","labels":[{"name":"fix","color":"red"}]},
                {"id":"3","idList":"a","name":"Plan","closed":false,"pos":1,"desc":""}
            ]
        });
        let r = parse(&b);
        assert_eq!(r.columns.len(), 1);
        let v: Vec<_> = r.changelog.iter().map(|e| e.version.as_str()).collect();
        assert_eq!(v, ["v0.1.0-notr.5", "v0.1.0-notr.4"]);
        assert!(r.changelog[0].body.starts_with("## Nowe"));
        assert_eq!(r.changelog[0].labels[0].name, "fix");
    }
}
