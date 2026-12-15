//! OctoHub (eksperymentalny, tylko kompilacje `notr` i `nightly`): wspólne wyszukiwanie w Modrinth, CurseForge
//! i FTB z łączeniem duplikatów. Priorytet źródeł przy duplikatach: Modrinth > CurseForge > FTB.

use std::time::Duration;

use serde::Serialize;

use crate::mods::{self, ModHit};

/// Źródła w kolejności priorytetu.
const SOURCES: [&str; 3] = ["modrinth", "curseforge", "ftb"];
const TIMEOUT: Duration = Duration::from_secs(15);

/// Czy podana wersja to kompilacja testowa `notr` (np. `0.1.0-notr.6`).
pub fn is_notr_version(v: &str) -> bool {
    v.split(['-', '+']).skip(1).any(|p| p == "notr" || p.starts_with("notr.") || p == "nightly")
}

pub fn is_notr() -> bool {
    is_notr_version(env!("CARGO_PKG_VERSION"))
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HubItem {
    pub key: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    /// Źródła, w których znaleziono projekt (kolejność priorytetu).
    pub sources: Vec<&'static str>,
    /// Domyślny wariant (najwyższy priorytet) i wszystkie warianty do przełączania źródła.
    pub primary: ModHit,
    pub variants: Vec<ModHit>,
    #[serde(skip)]
    rank: usize,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SourceStatus {
    pub source: &'static str,
    /// "ok" | "error" | "skipped"
    pub state: &'static str,
    pub message: Option<String>,
    pub count: usize,
}

#[derive(Serialize)]
pub struct HubResult {
    pub items: Vec<HubItem>,
    pub statuses: Vec<SourceStatus>,
}

const GENERIC: [&str; 7] = ["modpack", "resourcepack", "shaderpack", "shaders", "shader", "pack", "mod"];

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Klucz tytułu: znormalizowany, bez końcówek typu „modpack”, jeśli coś zostaje.
fn title_key(title: &str) -> String {
    let n = norm(title);
    for g in GENERIC {
        if let Some(rest) = n.strip_suffix(g) {
            if rest.chars().count() >= 3 {
                return rest.to_string();
            }
        }
    }
    n
}

fn authors_similar(a: &str, b: &str) -> bool {
    let (a, b) = (norm(a), norm(b));
    if a.is_empty() || b.is_empty() || a == b {
        return true;
    }
    let (short, long) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    short.chars().count() >= 3 && long.contains(short.as_str())
}

/// Czy dwa wyniki (tego samego typu treści) to ten sam projekt.
pub fn same_project(a: &ModHit, b: &ModHit) -> bool {
    let (ka, kb) = (title_key(&a.title), title_key(&b.title));
    if ka.is_empty() || ka != kb {
        return false;
    }
    // zgodne tytuły + podobny autor; bardzo charakterystyczny tytuł wystarcza przy innym autorze
    // (CurseForge i Modrinth często podają różne nazwy zespołu)
    authors_similar(&a.author, &b.author) || ka.chars().count() >= 10
}

/// Łączy listy wyników źródeł (w kolejności priorytetu) w jedną listę bez duplikatów.
pub fn merge(per_source: Vec<Vec<ModHit>>, sort: &str) -> Vec<HubItem> {
    let mut items: Vec<HubItem> = Vec::new();
    for hits in per_source {
        for (idx, h) in hits.into_iter().enumerate() {
            if let Some(it) = items.iter_mut().find(|it| it.variants.iter().all(|v| v.source != h.source) && same_project(&it.primary, &h)) {
                it.rank = it.rank.min(idx);
                it.downloads = it.downloads.max(h.downloads);
                it.sources.push(h.source);
                it.variants.push(h);
                continue;
            }
            items.push(HubItem {
                key: format!("{}:{}", h.source, h.project_id),
                title: h.title.clone(),
                author: h.author.clone(),
                description: h.description.clone(),
                icon_url: h.icon_url.clone(),
                downloads: h.downloads,
                sources: vec![h.source],
                rank: idx,
                variants: vec![h.clone()],
                primary: h,
            });
        }
    }
    if sort == "downloads" {
        items.sort_by_key(|i| std::cmp::Reverse(i.downloads));
    } else {
        // przeplatanie wg pozycji w źródle, przy remisie wygrywa wyższy priorytet
        items.sort_by_key(|it| (it.rank, SOURCES.iter().position(|s| *s == it.primary.source).unwrap_or(9)));
    }
    items
}

#[allow(clippy::too_many_arguments)]
pub async fn search(
    client: &reqwest::Client,
    kind: &str,
    query: &str,
    mc: &str,
    loader: &str,
    categories: &[String],
    sort: &str,
    source: &str,
    page: u32,
    limit: u32,
) -> anyhow::Result<HubResult> {
    if !crate::config::load().experimental_octohub {
        anyhow::bail!("OctoHub jest wyłączony – włącz go w Ustawienia → Eksperymentalne");
    }
    let limit = limit.clamp(1, 50);
    let offset = page * limit;
    let loader = if kind == "mod" || kind == "modpack" { loader } else { "" };
    let run = |src: &'static str| async move {
        let wanted = source.is_empty() || source == "all" || source == src;
        if !wanted {
            return (src, Vec::new(), None);
        }
        if src == "ftb" && kind != "modpack" {
            return (src, Vec::new(), Some(("skipped", "FTB udostępnia tylko modpacki".to_string())));
        }
        // kategorie (tagi) są wspólne tylko dla Modrinth; inne źródła nie potrafią ich przefiltrować
        if src != "modrinth" && !categories.is_empty() {
            return (src, Vec::new(), Some(("skipped", "Filtr kategorii działa tylko w Modrinth".to_string())));
        }
        if src == "ftb" && (!loader.is_empty() || !mc.is_empty()) {
            // FTB nie filtruje po loaderze/wersji – wyniki byłyby niezgodne z filtrami
            return (src, Vec::new(), Some(("skipped", "FTB nie obsługuje filtrów wersji i loadera".to_string())));
        }
        let cats: &[String] = if src == "modrinth" { categories } else { &[] };
        match tokio::time::timeout(TIMEOUT, mods::search(client, src, kind, query, mc, loader, cats, sort, offset, limit)).await {
            Ok(Ok(h)) => (src, h, None),
            Ok(Err(e)) => (src, Vec::new(), Some(("error", format!("{e:#}")))),
            Err(_) => (src, Vec::new(), Some(("error", "Przekroczono czas odpowiedzi".to_string()))),
        }
    };
    let (a, b, c) = futures::join!(run("modrinth"), run("curseforge"), run("ftb"));
    let mut statuses = Vec::new();
    let mut lists = Vec::new();
    for (src, hits, problem) in [a, b, c] {
        let wanted = source.is_empty() || source == "all" || source == src;
        if !wanted {
            continue;
        }
        statuses.push(SourceStatus {
            source: src,
            state: problem.as_ref().map_or("ok", |p| p.0),
            message: problem.map(|p| p.1),
            count: hits.len(),
        });
        lists.push(hits);
    }
    let mut items = merge(lists, sort);
    // wyniki ładowane stronami: nie zwracamy więcej niż limit * liczba źródeł
    items.truncate(limit as usize * SOURCES.len());
    Ok(HubResult { items, statuses })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(source: &'static str, id: &str, title: &str, author: &str, downloads: u64) -> ModHit {
        ModHit { source, project_id: id.into(), title: title.into(), description: String::new(), icon_url: None, downloads, author: author.into(), updated: String::new(), loaders: vec![], game_versions: vec![], categories: vec![] }
    }

    #[test]
    fn notr_detection() {
        assert!(is_notr_version("0.1.0-notr.6"));
        assert!(is_notr_version("1.2.3-notr"));
        assert!(is_notr_version("1.2.3-notr+build5"));
        assert!(is_notr_version("0.1.0-nightly-10-b"));
        assert!(!is_notr_version("0.1.0"));
        assert!(!is_notr_version("0.1.0-open-test.1"));
        assert!(!is_notr_version("0.1.0-notrelease"));
        assert!(!is_notr_version("notr-1.0.0"));
    }

    #[test]
    fn dedupes_across_sources_with_priority() {
        let mr = vec![hit("modrinth", "AAA", "Fabulously Optimized", "robotkoer", 100), hit("modrinth", "BBB", "Sodium", "jellysquid3", 900)];
        let cf = vec![hit("curseforge", "1", "Fabulously Optimized", "Robotkoer", 500), hit("curseforge", "2", "Other Pack", "x", 5)];
        let ftb = vec![hit("ftb", "9", "Fabulously Optimized Modpack", "ftb", 1)];
        let r = merge(vec![mr, cf, ftb], "relevance");
        assert_eq!(r.len(), 3);
        let fo = r.iter().find(|i| i.title == "Fabulously Optimized").unwrap();
        assert_eq!(fo.primary.source, "modrinth");
        assert_eq!(fo.sources, vec!["modrinth", "curseforge", "ftb"]);
        assert_eq!(fo.variants.len(), 3);
        assert_eq!(fo.downloads, 500);
    }

    #[test]
    fn keeps_different_projects_apart() {
        assert!(!same_project(&hit("modrinth", "1", "Sodium", "a", 1), &hit("curseforge", "2", "Sodium Extra", "a", 1)));
        // krótki tytuł + inny autor = osobne projekty
        assert!(!same_project(&hit("modrinth", "1", "Lithium", "caffeinemc", 1), &hit("curseforge", "2", "Lithium", "someoneelse", 1)));
        // ten sam autor łączy nawet krótkie tytuły
        assert!(same_project(&hit("modrinth", "1", "Lithium", "CaffeineMC", 1), &hit("curseforge", "2", "Lithium", "caffeinemc", 1)));
    }

    #[test]
    fn sorts_by_downloads() {
        let r = merge(vec![vec![hit("modrinth", "1", "Aaa Aaa", "x", 1), hit("modrinth", "2", "Bbb Bbb", "x", 50)]], "downloads");
        assert_eq!(r[0].title, "Bbb Bbb");
    }
}
