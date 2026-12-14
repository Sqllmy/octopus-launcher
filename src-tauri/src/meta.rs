//! Typy JSON-a wersji Minecrafta (`<id>.json`) oraz ewaluacja reguł OS.

use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Clone, Debug)]
pub struct Download {
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub path: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Downloads {
    pub client: Download,
}

#[derive(Deserialize, Clone, Debug)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Rule {
    pub action: String,
    pub os: Option<OsRule>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LibDownloads {
    pub artifact: Option<Download>,
    pub classifiers: Option<HashMap<String, Download>>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Library {
    pub name: String,
    pub url: Option<String>,
    pub downloads: Option<LibDownloads>,
    pub natives: Option<HashMap<String, String>>,
    pub extract: Option<Extract>,
    pub rules: Option<Vec<Rule>>,
    /// Stare profile Forge: `false` = biblioteka tylko dla serwera.
    pub clientreq: Option<bool>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum Arg {
    Plain(String),
    Conditional { rules: Vec<Rule>, value: ArgValue },
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Arg>,
    #[serde(default)]
    pub jvm: Vec<Arg>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct JavaVersion {
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LoggingFile {
    pub id: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct VersionMeta {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(rename = "assetIndex")]
    pub asset_index: AssetIndexRef,
    pub downloads: Downloads,
    pub libraries: Vec<Library>,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    pub arguments: Option<Arguments>,
    #[serde(rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    #[serde(rename = "javaVersion")]
    pub java_version: Option<JavaVersion>,
    pub logging: Option<Logging>,
}

#[derive(Deserialize, Debug)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

#[derive(Deserialize, Debug)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
    #[serde(default)]
    pub r#virtual: bool,
    #[serde(default)]
    pub map_to_resources: bool,
}

// ---------- reguły ----------

pub fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

fn arch_matches(a: &str) -> bool {
    match a {
        "x86" => cfg!(target_arch = "x86"),
        "x86_64" | "amd64" => cfg!(target_arch = "x86_64"),
        "arm64" | "aarch64" => cfg!(target_arch = "aarch64"),
        _ => false,
    }
}

fn arch_bits() -> &'static str {
    if cfg!(target_pointer_width = "64") {
        "64"
    } else {
        "32"
    }
}

fn rule_matches(r: &Rule) -> bool {
    // Reguły zależne od "features" (demo, własna rozdzielczość…) pomijamy.
    if r.features.as_ref().is_some_and(|f| !f.is_empty()) {
        return false;
    }
    if let Some(os) = &r.os {
        if os.name.as_deref().is_some_and(|n| n != os_name()) {
            return false;
        }
        if os.arch.as_deref().is_some_and(|a| !arch_matches(a)) {
            return false;
        }
    }
    true
}

pub fn rules_allow(rules: &[Rule]) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for r in rules {
        if rule_matches(r) {
            allowed = r.action == "allow";
        }
    }
    allowed
}

// ---------- biblioteki ----------

#[derive(Clone, Debug)]
pub struct LibEntry {
    /// Ścieżka względem `libraries/`.
    pub rel_path: String,
    pub download: Download,
    pub on_classpath: bool,
    /// Archiwum z natives do rozpakowania (stare wersje MC).
    pub native: bool,
    pub exclude: Vec<String>,
}

pub fn maven_path(name: &str, classifier: Option<&str>) -> String {
    let mut p = name.split(':');
    let g = p.next().unwrap_or("");
    let a = p.next().unwrap_or("");
    let v = p.next().unwrap_or("");
    let cl = classifier.map(|c| format!("-{c}")).unwrap_or_default();
    format!("{}/{a}/{v}/{a}-{v}{cl}.jar", g.replace('.', "/"))
}

impl VersionMeta {
    pub fn active_libraries(&self) -> Vec<LibEntry> {
        let mut out = Vec::new();
        for lib in &self.libraries {
            if !lib.rules.as_deref().map_or(true, rules_allow) || lib.clientreq == Some(false) {
                continue;
            }
            match &lib.downloads {
                Some(d) => {
                    if let Some(a) = &d.artifact {
                        out.push(LibEntry {
                            rel_path: a.path.clone().unwrap_or_else(|| maven_path(&lib.name, None)),
                            download: a.clone(),
                            on_classpath: true,
                            native: false,
                            exclude: vec![],
                        });
                    }
                    if let (Some(natives), Some(classifiers)) = (&lib.natives, &d.classifiers) {
                        if let Some(c) = natives.get(os_name()) {
                            let c = c.replace("${arch}", arch_bits());
                            if let Some(dl) = classifiers.get(&c) {
                                out.push(LibEntry {
                                    rel_path: dl
                                        .path
                                        .clone()
                                        .unwrap_or_else(|| maven_path(&lib.name, Some(&c))),
                                    download: dl.clone(),
                                    on_classpath: false,
                                    native: true,
                                    exclude: lib
                                        .extract
                                        .as_ref()
                                        .map(|e| e.exclude.clone())
                                        .unwrap_or_default(),
                                });
                            }
                        }
                    }
                }
                None => {
                    let rel = maven_path(&lib.name, None);
                    let base = lib
                        .url
                        .clone()
                        .unwrap_or_else(|| "https://libraries.minecraft.net/".into());
                    out.push(LibEntry {
                        download: Download {
                            url: format!("{base}{rel}"),
                            sha1: None,
                            size: None,
                            path: Some(rel.clone()),
                        },
                        rel_path: rel,
                        on_classpath: true,
                        native: false,
                        exclude: vec![],
                    });
                }
            }
        }
        out
    }
}
