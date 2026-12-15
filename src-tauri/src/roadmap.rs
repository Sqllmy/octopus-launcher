//! Roadmapa projektu z publicznej tablicy Trello (JSON), z prostym cache w pamięci.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use serde::Serialize;
use serde_json::Value;

pub const BOARD_URL: &str = "https://trello.com/b/hcJs9MOt";
const JSON_URL: &str = "https://trello.com/b/hcJs9MOt.json";
const TTL: Duration = Duration::from_secs(12 * 60);
const MAX_DESC: usize = 400;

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
    /// Unix-time pobrania danych.
    pub fetched_at: u64,
}

fn pos(v: &Value) -> f64 {
    v["pos"].as_f64().unwrap_or(f64::MAX)
}

/// Aktywne listy w kolejności tablicy, a w nich aktywne karty w kolejności list.
pub fn parse(board: &Value) -> Roadmap {
    let mut lists: Vec<&Value> = board["lists"].as_array().into_iter().flatten().filter(|l| l["closed"].as_bool() != Some(true)).collect();
    lists.sort_by(|a, b| pos(a).total_cmp(&pos(b)));
    let cards: Vec<&Value> = board["cards"].as_array().into_iter().flatten().filter(|c| c["closed"].as_bool() != Some(true)).collect();
    let columns = lists
        .into_iter()
        .map(|l| {
            let id = l["id"].as_str().unwrap_or_default();
            let mut mine: Vec<&&Value> = cards.iter().filter(|c| c["idList"].as_str() == Some(id)).collect();
            mine.sort_by(|a, b| pos(a).total_cmp(&pos(b)));
            Column {
                id: id.into(),
                name: l["name"].as_str().unwrap_or_default().trim().into(),
                cards: mine
                    .into_iter()
                    .map(|c| Card {
                        id: c["id"].as_str().unwrap_or_default().into(),
                        name: c["name"].as_str().unwrap_or_default().trim().into(),
                        desc: c["desc"].as_str().unwrap_or_default().trim().chars().take(MAX_DESC).collect(),
                        labels: c["labels"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|x| Label { name: x["name"].as_str().unwrap_or_default().trim().into(), color: x["color"].as_str().unwrap_or_default().into() })
                            .collect(),
                        url: c["shortUrl"].as_str().unwrap_or_default().into(),
                    })
                    .collect(),
            }
        })
        .collect();
    Roadmap {
        board_url: BOARD_URL.into(),
        columns,
        fetched_at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
    }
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
}
