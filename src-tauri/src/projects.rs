//! Pełne dane projektu (opis, galeria, wersje, changelog) z Modrinth, CurseForge i FTB.

use anyhow::{bail, Result};
use serde::Serialize;
use serde_json::{json, Value};

use crate::ftb;
use crate::mods::{cf_get, cf_loader_id, mr_get, str_of};

const PAGE: usize = 50;

#[derive(Serialize)]
pub struct GalleryItem {
    pub url: String,
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Serialize)]
pub struct LinkItem {
    pub name: String,
    pub url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetail {
    pub source: &'static str,
    pub project_id: String,
    pub title: String,
    pub summary: String,
    pub body: String,
    /// "markdown" | "html"
    pub body_format: &'static str,
    pub icon_url: Option<String>,
    pub author: String,
    pub downloads: u64,
    pub followers: Option<u64>,
    /// ISO-8601
    pub updated: String,
    pub published: String,
    pub categories: Vec<String>,
    pub loaders: Vec<String>,
    pub game_versions: Vec<String>,
    pub gallery: Vec<GalleryItem>,
    pub external_url: String,
    pub license: Option<String>,
    pub links: Vec<LinkItem>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectVersion {
    pub id: String,
    pub name: String,
    pub version_number: String,
    /// "release" | "beta" | "alpha"
    pub version_type: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub date_published: String,
    pub downloads: u64,
    pub filename: Option<String>,
    pub size: Option<u64>,
    /// Paczka serwerowa tej wersji (tylko gdy źródło faktycznie ją udostępnia).
    pub server_pack: Option<crate::server_pack::ServerPackInfo>,
}

#[derive(Serialize)]
pub struct Changelog {
    pub format: &'static str,
    pub text: String,
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

fn opt(v: &Value, key: &str) -> Option<String> {
    v[key].as_str().filter(|s| !s.is_empty()).map(String::from)
}

/// Unix (sekundy) → ISO-8601 UTC (algorytm „civil from days”).
fn iso(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn check_id(id: &str) -> Result<()> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        bail!("Niepoprawny identyfikator projektu");
    }
    Ok(())
}

pub async fn detail(client: &reqwest::Client, source: &str, _kind: &str, id: &str) -> Result<ProjectDetail> {
    check_id(id)?;
    match source {
        "modrinth" => mr_detail(client, id).await,
        "curseforge" => cf_detail(client, id).await,
        "ftb" => ftb_detail(client, id).await,
        _ => bail!("Nieznane źródło: {source}"),
    }
}

async fn mr_detail(client: &reqwest::Client, id: &str) -> Result<ProjectDetail> {
    let p = mr_get(client, &format!("/project/{id}"), &[]).await?;
    let members = mr_get(client, &format!("/project/{id}/members"), &[]).await.unwrap_or(Value::Null);
    let author = members
        .as_array()
        .and_then(|a| a.iter().find(|m| m["role"].as_str() == Some("Owner")).or(a.first()))
        .and_then(|m| m["user"]["username"].as_str())
        .unwrap_or_default()
        .to_string();

    let mut gallery: Vec<&Value> = p["gallery"].as_array().into_iter().flatten().collect();
    gallery.sort_by_key(|g| g["ordering"].as_i64().unwrap_or(0));
    let mut links = vec![];
    for (key, name) in [
        ("source_url", "Kod źródłowy"),
        ("issues_url", "Zgłoszenia"),
        ("wiki_url", "Wiki"),
        ("discord_url", "Discord"),
    ] {
        if let Some(u) = opt(&p, key) {
            links.push(LinkItem { name: name.into(), url: u });
        }
    }
    let ptype = p["project_type"].as_str().unwrap_or("mod");
    let slug = p["slug"].as_str().unwrap_or(id);
    let mut cats = strings(&p["categories"]);
    cats.extend(strings(&p["additional_categories"]));
    Ok(ProjectDetail {
        source: "modrinth",
        project_id: id.to_string(),
        title: str_of(&p, "title"),
        summary: str_of(&p, "description"),
        body: str_of(&p, "body"),
        body_format: "markdown",
        icon_url: opt(&p, "icon_url"),
        author,
        downloads: p["downloads"].as_u64().unwrap_or(0),
        followers: p["followers"].as_u64(),
        updated: str_of(&p, "updated"),
        published: str_of(&p, "published"),
        categories: cats,
        loaders: strings(&p["loaders"]),
        game_versions: strings(&p["game_versions"]),
        gallery: gallery
            .into_iter()
            .filter_map(|g| Some(GalleryItem { url: opt(g, "url")?, title: opt(g, "title"), description: opt(g, "description") }))
            .collect(),
        external_url: format!("https://modrinth.com/{ptype}/{slug}"),
        license: p["license"]["name"].as_str().or(p["license"]["id"].as_str()).map(String::from),
        links,
    })
}

async fn cf_detail(client: &reqwest::Client, id: &str) -> Result<ProjectDetail> {
    let m = cf_get(client, &format!("/mods/{id}"), &[]).await?;
    let m = &m["data"];
    let desc = cf_get(client, &format!("/mods/{id}/description"), &[]).await?;
    let mut game_versions = vec![];
    let mut loaders: Vec<String> = vec![];
    for f in m["latestFilesIndexes"].as_array().into_iter().flatten() {
        if let Some(g) = f["gameVersion"].as_str() {
            if !game_versions.iter().any(|x| x == g) {
                game_versions.push(g.to_string());
            }
        }
        let l = match f["modLoader"].as_u64() {
            Some(1) => Some("forge"),
            Some(4) => Some("fabric"),
            Some(5) => Some("quilt"),
            Some(6) => Some("neoforge"),
            _ => None,
        };
        if let Some(l) = l.filter(|l| !loaders.iter().any(|x| x == l)) {
            loaders.push(l.to_string());
        }
    }
    let mut links = vec![];
    for (key, name) in [("sourceUrl", "Kod źródłowy"), ("issuesUrl", "Zgłoszenia"), ("wikiUrl", "Wiki")] {
        if let Some(u) = opt(&m["links"], key) {
            links.push(LinkItem { name: name.into(), url: u });
        }
    }
    Ok(ProjectDetail {
        source: "curseforge",
        project_id: id.to_string(),
        title: str_of(m, "name"),
        summary: str_of(m, "summary"),
        body: desc["data"].as_str().unwrap_or_default().to_string(),
        body_format: "html",
        icon_url: m["logo"]["url"].as_str().or(m["logo"]["thumbnailUrl"].as_str()).filter(|s| !s.is_empty()).map(String::from),
        author: m["authors"][0]["name"].as_str().unwrap_or_default().to_string(),
        downloads: m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
        followers: m["thumbsUpCount"].as_u64(),
        updated: str_of(m, "dateModified"),
        published: str_of(m, "dateCreated"),
        categories: m["categories"].as_array().into_iter().flatten().filter_map(|c| c["name"].as_str().map(String::from)).collect(),
        loaders,
        game_versions,
        gallery: m["screenshots"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| Some(GalleryItem { url: opt(s, "url")?, title: opt(s, "title"), description: opt(s, "description") }))
            .collect(),
        external_url: opt(&m["links"], "websiteUrl").unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/mc-mods/{}", str_of(m, "slug"))),
        license: None,
        links,
    })
}

async fn ftb_detail(client: &reqwest::Client, id: &str) -> Result<ProjectDetail> {
    let p = ftb::get(client, &format!("/modpack/{id}"), &[]).await?;
    let mut game_versions: Vec<String> = vec![];
    let mut loaders: Vec<String> = vec![];
    for v in p["versions"].as_array().into_iter().flatten() {
        for t in v["targets"].as_array().into_iter().flatten() {
            let (Some(name), Some(ver)) = (t["name"].as_str(), t["version"].as_str()) else { continue };
            match t["type"].as_str() {
                Some("game") if !game_versions.iter().any(|g| g == ver) => game_versions.push(ver.to_string()),
                Some("modloader") if !loaders.iter().any(|l| l == name) => loaders.push(name.to_string()),
                _ => {}
            }
        }
    }
    let gallery = p["art"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["type"].as_str() != Some("square"))
        .filter_map(|a| Some(GalleryItem { url: opt(a, "url")?, title: opt(a, "title"), description: None }))
        .collect();
    let links = p["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| Some(LinkItem { name: opt(l, "name")?, url: opt(l, "link")? }))
        .collect();
    let slug = str_of(&p, "slug");
    Ok(ProjectDetail {
        source: "ftb",
        project_id: id.to_string(),
        title: str_of(&p, "name"),
        summary: str_of(&p, "synopsis"),
        body: str_of(&p, "description"),
        body_format: "markdown",
        icon_url: ftb::icon_of(&p),
        author: p["authors"][0]["name"].as_str().unwrap_or("FTB").to_string(),
        downloads: p["installs"].as_u64().unwrap_or(0),
        followers: p["plays"].as_u64(),
        updated: iso(p["updated"].as_i64().unwrap_or(0)),
        published: iso(p["released"].as_i64().unwrap_or(0)),
        categories: p["tags"].as_array().into_iter().flatten().filter_map(|t| t["name"].as_str().map(String::from)).collect(),
        loaders,
        game_versions,
        gallery,
        external_url: format!("https://www.feed-the-beast.com/modpacks/{id}-{slug}"),
        license: None,
        links,
    })
}

// ---------- wersje ----------

pub async fn versions(
    client: &reqwest::Client,
    source: &str,
    kind: &str,
    id: &str,
    mc: &str,
    loader: &str,
    offset: usize,
) -> Result<Vec<ProjectVersion>> {
    check_id(id)?;
    let loader = if loader == "vanilla" { "" } else { loader };
    match source {
        "modrinth" => {
            let mut q = vec![];
            if !mc.is_empty() {
                q.push(("game_versions", json!([mc]).to_string()));
            }
            if !loader.is_empty() {
                q.push(("loaders", json!([loader]).to_string()));
            }
            let v = mr_get(client, &format!("/project/{id}/version"), &q).await?;
            Ok(v.as_array()
                .into_iter()
                .flatten()
                .skip(offset)
                .take(PAGE)
                .map(|x| {
                    let file = x["files"].as_array().and_then(|f| f.iter().find(|f| f["primary"].as_bool() == Some(true)).or(f.first()));
                    ProjectVersion {
                        id: str_of(x, "id"),
                        name: str_of(x, "name"),
                        version_number: str_of(x, "version_number"),
                        version_type: x["version_type"].as_str().unwrap_or("release").to_string(),
                        game_versions: strings(&x["game_versions"]),
                        loaders: strings(&x["loaders"]),
                        date_published: str_of(x, "date_published"),
                        downloads: x["downloads"].as_u64().unwrap_or(0),
                        filename: file.and_then(|f| opt(f, "filename")),
                        size: file.and_then(|f| f["size"].as_u64()),
                        server_pack: crate::server_pack::mr_info(&x["files"]),
                    }
                })
                .collect())
        }
        "curseforge" => {
            let mut q = vec![("pageSize", PAGE.to_string()), ("index", offset.to_string())];
            if !mc.is_empty() {
                q.push(("gameVersion", mc.to_string()));
            }
            if !loader.is_empty() && kind == "mod" {
                if let Ok(l) = cf_loader_id(loader) {
                    q.push(("modLoaderType", l.into()));
                }
            }
            let v = cf_get(client, &format!("/mods/{id}/files"), &q).await?;
            Ok(v["data"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| {
                    let mut gv = vec![];
                    let mut ld = vec![];
                    for g in x["gameVersions"].as_array().into_iter().flatten().filter_map(|g| g.as_str()) {
                        if g.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                            gv.push(g.to_string());
                        } else if matches!(g.to_lowercase().as_str(), "forge" | "fabric" | "neoforge" | "quilt") {
                            ld.push(g.to_lowercase());
                        }
                    }
                    ProjectVersion {
                        id: x["id"].as_u64().unwrap_or(0).to_string(),
                        name: str_of(x, "displayName"),
                        version_number: str_of(x, "fileName"),
                        version_type: match x["releaseType"].as_u64() {
                            Some(2) => "beta",
                            Some(3) => "alpha",
                            _ => "release",
                        }
                        .into(),
                        game_versions: gv,
                        loaders: ld,
                        date_published: str_of(x, "fileDate"),
                        downloads: x["downloadCount"].as_u64().unwrap_or(0),
                        filename: opt(x, "fileName"),
                        size: x["fileLength"].as_u64(),
                        server_pack: crate::server_pack::cf_info(x),
                    }
                })
                .collect())
        }
        "ftb" => {
            let p = ftb::get(client, &format!("/modpack/{id}"), &[]).await?;
            let mut out: Vec<(i64, ProjectVersion)> = p["versions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| {
                    let ts = v["targets"].as_array()?;
                    let game: Vec<String> = ts.iter().filter(|t| t["type"].as_str() == Some("game")).filter_map(|t| opt(t, "version")).collect();
                    let ld: Vec<String> = ts.iter().filter(|t| t["type"].as_str() == Some("modloader")).filter_map(|t| opt(t, "name")).collect();
                    if (!mc.is_empty() && !game.iter().any(|g| g == mc)) || (!loader.is_empty() && !ld.is_empty() && !ld.iter().any(|l| l == loader)) {
                        return None;
                    }
                    let updated = v["updated"].as_i64().unwrap_or(0);
                    Some((
                        updated,
                        ProjectVersion {
                            id: v["id"].as_u64()?.to_string(),
                            name: str_of(v, "name"),
                            version_number: str_of(v, "name"),
                            version_type: v["type"].as_str().unwrap_or("release").to_lowercase(),
                            game_versions: game,
                            loaders: ld,
                            date_published: iso(updated),
                            downloads: 0,
                            filename: None,
                            size: None,
                            server_pack: if kind == "modpack" { crate::server_pack::ftb_info() } else { None },
                        },
                    ))
                })
                .collect();
            out.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
            Ok(out.into_iter().skip(offset).take(PAGE).map(|(_, v)| v).collect())
        }
        _ => bail!("Nieznane źródło: {source}"),
    }
}

pub async fn changelog(client: &reqwest::Client, source: &str, id: &str, version_id: &str) -> Result<Changelog> {
    check_id(id)?;
    check_id(version_id)?;
    match source {
        "modrinth" => {
            let v = mr_get(client, &format!("/version/{version_id}"), &[]).await?;
            Ok(Changelog { format: "markdown", text: str_of(&v, "changelog") })
        }
        "curseforge" => {
            let v = cf_get(client, &format!("/mods/{id}/files/{version_id}/changelog"), &[]).await?;
            Ok(Changelog { format: "html", text: v["data"].as_str().unwrap_or_default().to_string() })
        }
        "ftb" => {
            let v = ftb::get(client, &format!("/modpack/{id}/{version_id}/changelog"), &[]).await?;
            Ok(Changelog { format: "markdown", text: str_of(&v, "content") })
        }
        _ => bail!("Nieznane źródło: {source}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn iso_formats_unix_time() {
        assert_eq!(super::iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(super::iso(1_667_330_107), "2022-11-01T19:15:07Z");
    }
}
