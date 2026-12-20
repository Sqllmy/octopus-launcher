//! Lokalny analizator logów: `latest.log`, najnowszy raport z `crash-reports/` i `hs_err_pid*.log`,
//! skrzyżowane z listą zainstalowanych modów (`fabric.mod.json`, `mods.toml`, `neoforge.mods.toml`).
//! Działa w pełni offline – nic nie jest nigdzie wysyłane.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::Result;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::instances;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    MissingMod,
    OutdatedMod,
    Java,
    ModCrash,
    Graphics,
    Memory,
    Unknown,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Error,
    Warning,
}

/// Sugerowana akcja: `kind` ∈ installMod | updateMod | installJava | increaseRam | disableMod | updateDrivers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedAction {
    pub kind: String,
    pub target: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub category: Category,
    pub severity: Severity,
    pub title: String,
    pub summary: String,
    pub culprit: Option<String>,
    pub required_version: Option<String>,
    pub log_snippet: String,
    /// Dokładna linia logu, od której zaczyna się problem (do skoku w przeglądarce logów).
    #[serde(default)]
    pub anchor: String,
    pub suggested_action: Option<SuggestedAction>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub id: String,
    pub version: String,
    pub name: String,
    pub file: String,
}

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub issues: Vec<DiagnosticIssue>,
    pub has_latest: bool,
    pub crash_report: Option<String>,
    pub hs_err: Option<String>,
    pub mods_scanned: usize,
}

/// Wejście czystej logiki analizy (wygodne do testów).
#[derive(Default)]
pub struct Input<'a> {
    pub latest: Option<&'a str>,
    pub crash: Option<&'a str>,
    pub hs_err: Option<&'a str>,
    pub mods: &'a [InstalledMod],
}

macro_rules! re {
    ($pat:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($pat).expect("poprawny regex"))
    }};
}

// ---------- pomocnicze ----------

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].bytes().filter(|b| *b == b'\n').count()
}

/// Linia zawierająca `offset` (przycięta do 300 znaków).
fn anchor_line(text: &str, offset: usize) -> String {
    let off = offset.min(text.len());
    let start = text[..off].rfind('\n').map_or(0, |i| i + 1);
    let end = text[off..].find('\n').map_or(text.len(), |i| off + i);
    text[start..end].trim_end().chars().take(300).collect()
}

/// Analiza jednego, aktualnie oglądanego logu (rodzaj wnioskowany z nazwy pliku) na tle modów profilu.
pub fn analyze_text(content: &str, filename: &str, inst_id: Option<&str>) -> Vec<DiagnosticIssue> {
    let mods = inst_id.map(scan_mods).unwrap_or_default();
    let name = filename.to_lowercase();
    let mut input = Input { mods: &mods, ..Default::default() };
    if name.starts_with("hs_err") {
        input.hs_err = Some(content);
    } else if name.starts_with("crash-") || name.contains("crash") {
        input.crash = Some(content);
    } else {
        input.latest = Some(content);
    }
    analyze(&input)
}

/// Fragment 15–30 linii wokół `idx` (do 8 linii przed i 20 po; krótkie logi bez przycinania).
pub fn snippet(text: &str, idx: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return String::new();
    }
    let idx = idx.min(lines.len() - 1);
    let mut start = idx.saturating_sub(8);
    let mut end = (idx + 21).min(lines.len());
    // minimum 15 linii, jeśli log je ma
    while end - start < 15 && (start > 0 || end < lines.len()) {
        if end < lines.len() {
            end += 1;
        } else {
            start -= 1;
        }
    }
    lines[start..end]
        .iter()
        .map(|l| {
            let l = l.trim_end();
            if l.chars().count() > 300 {
                l.chars().take(300).collect::<String>() + "…"
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn issue(category: Category, severity: Severity, title: impl Into<String>, summary: impl Into<String>, text: &str, offset: usize) -> DiagnosticIssue {
    DiagnosticIssue {
        category,
        severity,
        title: title.into(),
        summary: summary.into(),
        culprit: None,
        required_version: None,
        log_snippet: snippet(text, line_of(text, offset)),
        anchor: anchor_line(text, offset),
        suggested_action: None,
    }
}

/// Nazwa klasy pliku → wersja Javy (52 → 8, 61 → 17, 65 → 21, 69 → 25).
pub fn java_for_class_version(class_version: u32) -> Option<u32> {
    (class_version >= 52).then(|| class_version - 44)
}

fn norm_id(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

// ---------- reguły ----------

fn rule_dependencies(src: &str, out: &mut Vec<DiagnosticIssue>) {
    // Fabric / Quilt: „Incompatible mods found!”
    let missing_a = re!(r"(?i)requires\s+(?:any version|version\s+(?P<v>[^']+?))\s+of\s+mod\s+'[^']*'\s+\((?P<id>[\w.\-]+)\),\s+which is missing");
    let missing_b = re!(r"(?i)requires\s+(?:any version|version\s+(?P<v>.+?))\s+of\s+(?P<id>[\w.\-]+),\s+which is missing");
    let wrong = re!(r"(?i)requires\s+(?:any version|version\s+(?P<v>[^']+?))\s+of\s+mod\s+'[^']*'\s+\((?P<id>[\w.\-]+)\),\s+but only the wrong version is present:\s*(?P<have>[^!\n]+)!?");
    let mut seen = std::collections::HashSet::new();
    for c in wrong.captures_iter(src) {
        let id = c["id"].to_string();
        let have = c["have"].trim().to_string();
        let req = c.name("v").map(|m| m.as_str().trim().to_string());
        let mut i = issue(
            Category::OutdatedMod,
            Severity::Error,
            format!("Przestarzały mod: {id}"),
            format!("Wymagana wersja {} moda „{id}”, a zainstalowana to {have}.", req.as_deref().unwrap_or("inna")),
            src,
            c.get(0).map_or(0, |m| m.start()),
        );
        i.culprit = Some(id.clone());
        i.required_version = req;
        i.suggested_action = Some(SuggestedAction { kind: "updateMod".into(), target: Some(id.clone()) });
        if seen.insert(("o", id)) {
            out.push(i);
        }
    }
    for c in missing_a.captures_iter(src).chain(missing_b.captures_iter(src)) {
        let id = c["id"].to_string();
        if matches!(id.as_str(), "minecraft" | "java" | "fabricloader" | "forge" | "neoforge") {
            continue;
        }
        let req = c.name("v").map(|m| m.as_str().trim().to_string());
        let mut i = issue(
            Category::MissingMod,
            Severity::Error,
            format!("Brakujący mod: {id}"),
            format!("Wymagany mod „{id}”{} nie jest zainstalowany.", req.as_ref().map(|v| format!(" ({v})")).unwrap_or_default()),
            src,
            c.get(0).map_or(0, |m| m.start()),
        );
        i.culprit = Some(id.clone());
        i.required_version = req;
        i.suggested_action = Some(SuggestedAction { kind: "installMod".into(), target: Some(id.clone()) });
        if seen.insert(("m", id)) {
            out.push(i);
        }
    }
    // Forge / NeoForge: „Missing or unsupported mandatory dependencies”
    let forge = re!(r"Mod ID: '(?P<id>[^']+)', Requested by: '(?P<by>[^']+)', Expected range: '(?P<r>[^']*)', Actual version: '(?P<a>[^']*)'");
    for c in forge.captures_iter(src) {
        let id = c["id"].to_string();
        if matches!(id.as_str(), "minecraft" | "forge" | "neoforge" | "java") {
            continue;
        }
        let range = c["r"].trim().to_string();
        let range = (!range.is_empty()).then_some(range);
        let is_missing = c["a"].to_uppercase().contains("MISSING");
        let (cat, kind, tag) = if is_missing { (Category::MissingMod, "installMod", "m") } else { (Category::OutdatedMod, "updateMod", "o") };
        if !seen.insert((tag, id.clone())) {
            continue;
        }
        let mut i = issue(
            cat,
            Severity::Error,
            if is_missing { format!("Brakujący mod: {id}") } else { format!("Przestarzały mod: {id}") },
            if is_missing {
                format!("Mod „{}” wymaga moda „{id}”{}, którego brakuje.", &c["by"], range.as_ref().map(|r| format!(" w wersji {r}")).unwrap_or_default())
            } else {
                format!("Mod „{}” wymaga moda „{id}” w wersji {}, a zainstalowana to {}.", &c["by"], range.as_deref().unwrap_or("?"), &c["a"])
            },
            src,
            c.get(0).map_or(0, |m| m.start()),
        );
        i.culprit = Some(id.clone());
        i.required_version = range;
        i.suggested_action = Some(SuggestedAction { kind: kind.into(), target: Some(id) });
        out.push(i);
    }
    // NeoForge (nowszy format): „Mod X requires Y 1.2 or above” + „Currently, Y is not installed”
    let neo = re!(r"(?m)Mod (?:'(?P<by1>[^']+)'|(?P<by2>\S+)) requires (?P<id>[\w.\-]+) (?P<v>\d[\w.\-+]*) or above(?P<tail>[^\n]*\n[^\n]*)");
    for c in neo.captures_iter(src) {
        let id = c["id"].to_string();
        if matches!(id.as_str(), "minecraft" | "forge" | "neoforge" | "java") {
            continue;
        }
        let is_missing = c["tail"].to_lowercase().contains("not installed");
        let tag = if is_missing { "m" } else { "o" };
        if !seen.insert((tag, id.clone())) {
            continue;
        }
        let req = format!("[{},)", &c["v"]);
        let mut i = issue(
            if is_missing { Category::MissingMod } else { Category::OutdatedMod },
            Severity::Error,
            if is_missing { format!("Brakujący mod: {id}") } else { format!("Przestarzały mod: {id}") },
            format!("Wymagany mod „{id}” w wersji {} lub nowszej.", &c["v"]),
            src,
            c.get(0).map_or(0, |m| m.start()),
        );
        i.culprit = Some(id.clone());
        i.required_version = Some(req);
        i.suggested_action = Some(SuggestedAction { kind: if is_missing { "installMod" } else { "updateMod" }.into(), target: Some(id) });
        out.push(i);
    }
}

fn rule_java(src: &str, is_hs_err: bool, out: &mut Vec<DiagnosticIssue>) {
    let ucv = re!(r"UnsupportedClassVersionError[^\n]*?class file version (?P<v>\d+)\.\d+(?:[^\n]*?up to (?P<max>\d+)\.\d+)?");
    if let Some(c) = ucv.captures(src) {
        let ver: u32 = c["v"].parse().unwrap_or(0);
        let major = java_for_class_version(ver);
        let mut i = issue(
            Category::Java,
            Severity::Error,
            major.map_or_else(|| "Za stara wersja Javy".to_string(), |m| format!("Wymagana Java {m}")),
            format!(
                "Gra lub mod został skompilowany dla nowszej Javy (class file version {ver}){}.",
                major.map(|m| format!(" – potrzebna Java {m} lub nowsza")).unwrap_or_default()
            ),
            src,
            c.get(0).map_or(0, |m| m.start()),
        );
        i.required_version = major.map(|m| format!("Java {m}"));
        i.suggested_action = major.map(|m| SuggestedAction { kind: "installJava".into(), target: Some(m.to_string()) });
        out.push(i);
    }
    if let Some(c) = re!(r#"(?i)cannot run program "(?P<p>[^"]*java[^"]*)""#).captures(src) {
        let mut i = issue(
            Category::Java,
            Severity::Error,
            "Nie znaleziono pliku Javy",
            format!("System nie może uruchomić „{}”. Wskaż poprawną Javę lub pobierz ją w Ustawieniach → Java.", &c["p"]),
            src,
            c.get(0).map_or(0, |m| m.start()),
        );
        i.suggested_action = Some(SuggestedAction { kind: "installJava".into(), target: None });
        out.push(i);
    }
    if is_hs_err || src.contains("A fatal error has been detected by the Java Runtime Environment") {
        let frame = re!(r"(?m)^# Problematic frame:\s*\n#\s*(?P<f>[^\n]+)").captures(src).map(|c| c["f"].to_string());
        let off = src.find("A fatal error has been detected").unwrap_or(0);
        let lower = src.to_lowercase();
        let gfx = frame.as_deref().map(str::to_lowercase).is_some_and(|f| {
            ["nvoglv", "atio6axx", "ig9icd", "igd", "libgl", "opengl32", "amdxx", "nvlddmkm", "libnvidia", "libegl", "iris_dri", "radeonsi", "libglx"].iter().any(|k| f.contains(k))
        });
        let mem = lower.contains("insufficient memory for the java runtime") || lower.contains("native memory allocation (mmap) failed") || lower.contains("out of memory error");
        if mem {
            let mut i = issue(Category::Memory, Severity::Error, "Brak pamięci dla JVM", "Maszyna wirtualna Javy nie mogła zarezerwować pamięci. Zmniejsz przydział RAM albo zamknij inne programy.", src, off);
            i.suggested_action = Some(SuggestedAction { kind: "increaseRam".into(), target: None });
            out.push(i);
        } else if gfx {
            let mut i = issue(
                Category::Graphics,
                Severity::Error,
                "Awaria sterownika grafiki (JVM)",
                format!("Krytyczny błąd w bibliotece graficznej: {}. Zaktualizuj sterowniki GPU.", frame.as_deref().unwrap_or("?")),
                src,
                off,
            );
            i.suggested_action = Some(SuggestedAction { kind: "updateDrivers".into(), target: None });
            out.push(i);
        } else {
            out.push(issue(
                Category::Java,
                Severity::Error,
                "Krytyczny błąd JVM",
                format!("Maszyna wirtualna Javy zakończyła pracę awaryjnie{}.", frame.map(|f| format!(" ({f})")).unwrap_or_default()),
                src,
                off,
            ));
        }
    }
}

fn rule_memory(src: &str, out: &mut Vec<DiagnosticIssue>) {
    for (pat, title, sev) in [
        ("java.lang.OutOfMemoryError: Java heap space", "Brak pamięci sterty (Java heap space)", Severity::Error),
        ("GC overhead limit exceeded", "Przeciążony Garbage Collector", Severity::Error),
        ("OutOfMemoryError: Metaspace", "Brak pamięci Metaspace", Severity::Warning),
        ("OutOfMemoryError: unable to create native thread", "Nie można utworzyć wątku (brak pamięci systemowej)", Severity::Warning),
    ] {
        if let Some(pos) = src.find(pat) {
            let mut i = issue(Category::Memory, sev, title, "Gra wyczerpała przydzieloną pamięć. Zwiększ RAM dla profilu (zobacz zalecenie) lub ogranicz liczbę modów/odległość renderowania.", src, pos);
            i.suggested_action = Some(SuggestedAction { kind: "increaseRam".into(), target: None });
            out.push(i);
        }
    }
}

fn rule_graphics(src: &str, mods: &[InstalledMod], out: &mut Vec<DiagnosticIssue>) {
    if let Some(c) = re!(r"GLFW error (?P<code>\d+): (?P<msg>[^\n]+)").captures(src) {
        let mut i = issue(Category::Graphics, Severity::Error, format!("Błąd GLFW {}", &c["code"]), c["msg"].trim().to_string(), src, c.get(0).map_or(0, |m| m.start()));
        i.suggested_action = Some(SuggestedAction { kind: "updateDrivers".into(), target: None });
        out.push(i);
    }
    if let Some(pos) = src.find("Pixel format not accelerated") {
        let mut i = issue(Category::Graphics, Severity::Error, "Format pikseli nieakcelerowany", "Sterownik nie zapewnia akceleracji OpenGL (często brak sterownika GPU lub uruchomienie przez zdalny pulpit).", src, pos);
        i.suggested_action = Some(SuggestedAction { kind: "updateDrivers".into(), target: None });
        out.push(i);
    }
    let vram = re!(r"(?i)(OpenGL error[^\n]*out of memory|GL_OUT_OF_MEMORY|1285\)? ?\(?out of memory|Out of VRAM|failed to allocate[^\n]*(texture|vram))");
    if let Some(m) = vram.find(src) {
        let mut i = issue(Category::Graphics, Severity::Error, "Brak pamięci karty graficznej (VRAM)", "Karta graficzna wyczerpała pamięć. Zmniejsz odległość renderowania, rozdzielczość paczki zasobów lub wyłącz shadery.", src, m.start());
        i.suggested_action = Some(SuggestedAction { kind: "updateDrivers".into(), target: None });
        out.push(i);
    } else if let Some(m) = re!(r"(?i)(OpenGL (Error|error)|org\.lwjgl\.opengl|GL_INVALID_[A-Z_]+)").find(src) {
        out.push(issue(Category::Graphics, Severity::Warning, "Błąd OpenGL", "W logu pojawił się błąd OpenGL – sprawdź sterowniki i mody graficzne.", src, m.start()));
    }
    // konflikty modów graficznych
    let has = |needle: &str| mods.iter().any(|m| norm_id(&m.id).contains(needle) || m.file.to_lowercase().contains(needle));
    let shader_mod = has("iris") || has("oculus");
    if has("optifine") && (shader_mod || has("sodium") || has("embeddium") || has("rubidium")) && src.contains("Exception") {
        let pos = src.find("Exception").unwrap_or(0);
        let mut i = issue(
            Category::Graphics,
            Severity::Warning,
            "Konflikt OptiFine z Iris/Sodium",
            "OptiFine nie współpracuje z Iris, Oculus, Sodium ani Embeddium. Zostaw tylko jeden zestaw modów graficznych.",
            src,
            pos,
        );
        i.culprit = Some("optifine".into());
        out.push(i);
    }
}

const SKIP_PKG: [&str; 14] = ["java", "javax", "jdk", "sun", "net.minecraft", "com.mojang", "org.spongepowered", "net.fabricmc", "net.minecraftforge", "cpw.mods", "net.neoforged", "org.lwjgl", "io.netty", "com.google"];

fn rule_mod_crash(src: &str, mods: &[InstalledMod], out: &mut Vec<DiagnosticIssue>) {
    let mut culprits: Vec<String> = vec![];
    // sekcja „Suspected Mods:” z raportu awarii
    if let Some(pos) = src.find("Suspected Mods:") {
        let block: Vec<&str> = src[pos + "Suspected Mods:".len()..].lines().take(12).collect();
        let entry = re!(r"^\s+(?P<name>.+?) \((?P<id>[\w.\-]+)\): (?P<ver>\S.*)$");
        for l in block {
            if let Some(c) = entry.captures(l) {
                let id = c["id"].to_string();
                if matches!(id.as_str(), "minecraft" | "java") || culprits.contains(&id) {
                    continue;
                }
                let installed = mods.iter().find(|m| m.id == id);
                let mut i = issue(
                    Category::ModCrash,
                    Severity::Error,
                    format!("Podejrzany mod: {}", &c["name"]),
                    format!("Raport awarii wskazuje mod „{}” ({id}) w wersji {}{}.", &c["name"], c["ver"].trim(), if installed.is_some() { "" } else { " (nie znaleziono go w mods/)" }),
                    src,
                    pos,
                );
                i.culprit = Some(id.clone());
                i.suggested_action = installed.map(|_| SuggestedAction { kind: "disableMod".into(), target: Some(id.clone()) });
                culprits.push(id);
                out.push(i);
            }
        }
    }
    // Mixin: „… from mod xyz”
    if let Some(c) = re!(r"(?i)(?:Mixin (?:apply|transformation)[^\n]*?failed|InvalidInjectionException|Critical injection failure)[^\n]*?from mod (?P<id>[\w.\-]+)").captures(src) {
        let id = c["id"].to_string();
        if !culprits.contains(&id) {
            let installed = mods.iter().any(|m| m.id == id);
            let mut i = issue(Category::ModCrash, Severity::Error, format!("Błąd Mixin w modzie {id}"), format!("Wstrzyknięcie Mixin z moda „{id}” nie powiodło się – mod jest niezgodny z wersją gry lub innym modem."), src, c.get(0).map_or(0, |m| m.start()));
            i.culprit = Some(id.clone());
            i.suggested_action = installed.then(|| SuggestedAction { kind: "disableMod".into(), target: Some(id.clone()) });
            culprits.push(id);
            out.push(i);
        }
    }
    // pierwsze ramki stosu → pakiet / klasa zainstalowanego moda
    if mods.is_empty() {
        return;
    }
    let frame = re!(r"(?m)^\s*at\s+(?P<cls>[\w.$/\-]+)\.[\w$<>\-]+\(");
    let mut checked = 0;
    for c in frame.captures_iter(src) {
        checked += 1;
        if checked > 40 {
            break;
        }
        let cls = c["cls"].to_lowercase().replace('/', ".");
        let whole = c.get(0).map_or("", |m| m.as_str()).to_lowercase();
        let skip = SKIP_PKG.iter().any(|p| cls.starts_with(p) && !cls.contains("$"));
        let hit = mods.iter().filter(|m| m.id.len() >= 3 && !matches!(m.id.as_str(), "minecraft" | "java")).find(|m| {
            let n = norm_id(&m.id);
            let seg = cls.split(['.', '$']).any(|s| norm_id(s) == n);
            let mixin_tag = whole.contains(&format!("${}$", m.id.to_lowercase()));
            (seg && !skip) || mixin_tag
        });
        if let Some(m) = hit {
            if culprits.contains(&m.id) {
                break;
            }
            let pos = c.get(0).map_or(0, |x| x.start());
            let mut i = issue(
                Category::ModCrash,
                Severity::Error,
                format!("Awaria w modzie {}", m.name),
                format!("Stos wywołań prowadzi do klas moda „{}” ({} {}). Spróbuj go zaktualizować lub wyłączyć.", m.name, m.id, m.version),
                src,
                pos,
            );
            i.culprit = Some(m.id.clone());
            i.suggested_action = Some(SuggestedAction { kind: "disableMod".into(), target: Some(m.id.clone()) });
            out.push(i);
            break;
        }
    }
}

fn rule_unknown(src: &str, out: &mut Vec<DiagnosticIssue>) {
    if let Some(c) = re!(r"(?m)^Description:\s*(?P<d>.+)$").captures(src) {
        out.push(issue(Category::Unknown, Severity::Warning, "Awaria gry", format!("Raport awarii: {}", c["d"].trim()), src, c.get(0).map_or(0, |m| m.start())));
    } else if let Some(pos) = src.find("Caused by:").or_else(|| src.find("Exception in thread")) {
        let line = src[pos..].lines().next().unwrap_or("").trim().to_string();
        out.push(issue(Category::Unknown, Severity::Warning, "Nierozpoznany wyjątek", line, src, pos));
    }
}

/// Czysta analiza z gotowych tekstów (bez dostępu do dysku).
pub fn analyze(input: &Input) -> Vec<DiagnosticIssue> {
    let mut out: Vec<DiagnosticIssue> = vec![];
    let texts: [(&str, Option<&str>); 3] = [("crash", input.crash), ("hs_err", input.hs_err), ("latest", input.latest)];
    for (kind, text) in texts {
        let Some(src) = text.filter(|t| !t.trim().is_empty()) else { continue };
        let mut found = vec![];
        rule_dependencies(src, &mut found);
        rule_java(src, kind == "hs_err", &mut found);
        rule_memory(src, &mut found);
        rule_graphics(src, input.mods, &mut found);
        rule_mod_crash(src, input.mods, &mut found);
        if found.is_empty() && kind == "crash" {
            rule_unknown(src, &mut found);
        }
        out.extend(found);
    }
    if out.is_empty() {
        if let Some(src) = input.latest.filter(|t| t.contains("Caused by:") || t.contains("Exception in thread")) {
            rule_unknown(src, &mut out);
        }
    }
    // deduplikacja po (kategoria, tytuł)
    let mut seen = std::collections::HashSet::new();
    out.retain(|i| seen.insert((i.category as u8, i.title.clone())));
    // błędy przed ostrzeżeniami (stabilnie)
    out.sort_by_key(|i| i.severity as u8);
    out
}

// ---------- odczyt metadanych modów ----------

fn toml_value(src: &str, key: &str) -> Option<String> {
    let re = Regex::new(&format!(r#"(?m)^\s*{key}\s*=\s*["']([^"'\n]+)["']"#)).ok()?;
    re.captures(src).map(|c| c[1].trim().to_string())
}

fn read_entry(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    if f.size() > 2 * 1024 * 1024 {
        return None;
    }
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

/// Metadane moda z archiwum JAR (Fabric / Quilt / Forge / NeoForge). Obsługuje tylko pierwszy wpis modu.
pub fn read_mod_meta(path: &Path) -> Option<InstalledMod> {
    let file = path.file_name()?.to_string_lossy().trim_end_matches(".disabled").to_string();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    if let Some(txt) = read_entry(&mut zip, "fabric.mod.json").or_else(|| read_entry(&mut zip, "quilt.mod.json")) {
        let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
        let q = &v["quilt_loader"];
        let (id, version, name) = if q.is_object() {
            (q["id"].as_str(), q["version"].as_str(), q["metadata"]["name"].as_str())
        } else {
            (v["id"].as_str(), v["version"].as_str(), v["name"].as_str())
        };
        let id = id?.to_string();
        return Some(InstalledMod { name: name.unwrap_or(&id).to_string(), version: version.unwrap_or("?").to_string(), id, file });
    }
    for entry in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(txt) = read_entry(&mut zip, entry) {
            let id = toml_value(&txt, "modId")?;
            let mut version = toml_value(&txt, "version").unwrap_or_else(|| "?".into());
            if version.contains("${") {
                version = "?".into();
            }
            let name = toml_value(&txt, "displayName").unwrap_or_else(|| id.clone());
            return Some(InstalledMod { id, version, name, file });
        }
    }
    None
}

pub fn scan_mods(inst_id: &str) -> Vec<InstalledMod> {
    let Ok(dir) = instances::dir(inst_id).map(|d| d.join("mods")) else { return vec![] };
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let lower = name.to_lowercase();
        if name.starts_with('.') || !lower.ends_with(".jar") || !e.path().is_file() {
            continue;
        }
        match read_mod_meta(&e.path()) {
            Some(m) => out.push(m),
            None => {
                // bez metadanych (np. OptiFine) – do wykrywania konfliktów po nazwie pliku
                let stem = name.trim_end_matches(".jar").to_string();
                out.push(InstalledMod { id: stem.to_lowercase(), version: "?".into(), name: stem, file: name });
            }
        }
    }
    out
}

/// Ostatnie `max` bajtów pliku jako tekst (logi bywają ogromne).
fn read_tail(path: &Path, max: u64) -> Option<String> {
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    if len > max {
        f.seek(SeekFrom::Start(len - max)).ok()?;
    }
    let mut buf = vec![];
    f.take(max).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn newest(dir: &Path, accept: impl Fn(&str) -> bool) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(&accept) && e.path().is_file())
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

pub fn analyze_instance(inst_id: &str) -> Result<Analysis> {
    const MAX: u64 = 4 * 1024 * 1024;
    let dir = instances::dir(inst_id)?;
    let latest = read_tail(&dir.join("logs").join("latest.log"), MAX);
    let crash_path = newest(&dir.join("crash-reports"), |n| n.to_lowercase().ends_with(".txt"));
    let crash = crash_path.as_deref().and_then(|p| read_tail(p, MAX));
    let hs_path = newest(&dir, |n| n.starts_with("hs_err_pid") && n.ends_with(".log"));
    let hs = hs_path.as_deref().and_then(|p| read_tail(p, MAX));
    let mods = scan_mods(inst_id);
    let issues = analyze(&Input { latest: latest.as_deref(), crash: crash.as_deref(), hs_err: hs.as_deref(), mods: &mods });
    Ok(Analysis {
        issues,
        has_latest: latest.is_some(),
        crash_report: crash_path.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())),
        hs_err: hs_path.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())),
        mods_scanned: mods.len(),
    })
}

// ---------- „Ask AI (Beta)”: lokalny, zanonimizowany prompt ----------

/// Usuwa dane osobiste: ścieżki użytkownika OS, tokeny sesji, UUID, adresy IP i e-maile.
pub fn sanitize(text: &str) -> String {
    let mut s = text.to_string();
    for (re, rep) in [
        (re!(r"(?i)([A-Z]:[\\/]+Users[\\/]+)[^\\/\x22']+"), "${1}<USER>"),
        (re!(r"(/home/)[^/\s\x22']+"), "${1}<USER>"),
        (re!(r"(/Users/)[^/\s\x22']+"), "${1}<USER>"),
        (re!(r"(?i)(--(?:accessToken|session|uuid|xuid|clientId)[ =])\S+"), "${1}<REDACTED>"),
        (re!(r"(?i)(Setting user:\s*)\S+"), "${1}<PLAYER>"),
        (re!(r"(?i)\b(access[_-]?token|session[_-]?token|token|authorization|bearer)(\s*[:=]\s*|\s+)[A-Za-z0-9._\-+/=]{12,}"), "${1}${2}<REDACTED>"),
        (re!(r"\beyJ[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}(?:\.[A-Za-z0-9_\-]*)?"), "<TOKEN>"),
        (re!(r"(?i)token:[A-Za-z0-9._\-]{8,}"), "token:<REDACTED>"),
        (re!(r"(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b"), "<UUID>"),
        (re!(r"(?i)\b[0-9a-f]{32}\b"), "<UUID>"),
        (re!(r"\b(?:\d{1,3}\.){3}\d{1,3}(?::\d{1,5})?\b"), "<IP>"),
        (re!(r"(?i)\b(?:[0-9a-f]{1,4}:){7}[0-9a-f]{1,4}\b"), "<IP>"),
        // skrócony zapis IPv6 (np. 2001:db8::1, fe80::1ff:fe23:4567:890a)
        (re!(r"(?i)\b(?:[0-9a-f]{1,4}:){1,7}:(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,6})?"), "<IP>"),
        (re!(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}"), "<EMAIL>"),
    ] {
        s = re.replace_all(&s, rep).into_owned();
    }
    s
}

/// Do ~50 linii wokół pierwszego wyjątku / `Caused by:`.
pub fn trim_for_ai(snippet: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = snippet.lines().collect();
    if lines.len() <= max_lines {
        return snippet.to_string();
    }
    let at = lines.iter().position(|l| l.contains("Caused by:") || l.contains("Exception") || l.contains("Error")).unwrap_or(0);
    let start = at.saturating_sub(max_lines / 4).min(lines.len() - max_lines);
    lines[start..start + max_lines].join("\n")
}

fn java_version_hint(text: &str) -> Option<String> {
    re!(r"(?i)java version:?\s*(?P<v>\d[\w.+\-]*)").captures(text).map(|c| c["v"].to_string())
}

pub fn build_prompt(mc: &str, loader: &str, loader_version: Option<&str>, java: Option<&str>, ram_gb: u32, issues: &[DiagnosticIssue]) -> String {
    let mut p = String::new();
    p.push_str("My Minecraft (Java Edition) game fails to start or crashes. Please explain the most likely cause and the fix, step by step.\n\n");
    p.push_str(&format!(
        "Minecraft: {mc}\nLoader: {loader}{}\nJava: {}\nAllocated RAM: {ram_gb} GB\n",
        loader_version.map(|v| format!(" {v}")).unwrap_or_default(),
        java.unwrap_or("unknown")
    ));
    if issues.is_empty() {
        p.push_str("\nDetected issues: none recognised automatically.\n");
    } else {
        p.push_str("\nDetected issues:\n");
        for (n, i) in issues.iter().enumerate() {
            p.push_str(&format!("{}. [{:?}/{:?}] {} – {}", n + 1, i.category, i.severity, i.title, i.summary));
            if let Some(v) = &i.required_version {
                p.push_str(&format!(" (required: {v})"));
            }
            p.push('\n');
        }
        if let Some(i) = issues.first() {
            p.push_str("\nLog excerpt:\n```\n");
            p.push_str(&trim_for_ai(&i.log_snippet, 50));
            p.push_str("\n```\n");
        }
    }
    sanitize(&p)
}

pub fn build_ai_prompt(inst: &instances::Instance, a: &Analysis, ram_gb: u32) -> String {
    let java = a.issues.iter().find_map(|i| java_version_hint(&i.log_snippet));
    build_prompt(&inst.mc_version, &inst.loader, inst.loader_version.as_deref(), java.as_deref(), ram_gb, &a.issues)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, ver: &str) -> InstalledMod {
        InstalledMod { id: id.into(), version: ver.into(), name: id.into(), file: format!("{id}.jar") }
    }
    fn run(latest: Option<&str>, crash: Option<&str>, hs: Option<&str>, mods: &[InstalledMod]) -> Vec<DiagnosticIssue> {
        analyze(&Input { latest, crash, hs_err: hs, mods })
    }

    const FABRIC_MISSING: &str = "[main/ERROR]: Incompatible mods found!\n\
net.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!\n\
A potential solution has been determined, this may resolve your problem:\n\
\t - Install fabric-api, version 0.92.0 or later.\n\
More details:\n\
\t - Mod 'Lithium' (lithium) 0.11.2 requires version 0.92.0 or later of mod 'Fabric API' (fabric-api), which is missing!\n\
\t - Mod 'Iris Shaders' (iris) 1.6.4 requires version 0.5.0 or later of mod 'Sodium' (sodium), but only the wrong version is present: 0.4.10!\n";

    #[test]
    fn fabric_missing_i_outdated() {
        let r = run(Some(FABRIC_MISSING), None, None, &[]);
        let miss = r.iter().find(|i| i.category == Category::MissingMod).expect("brakujący mod");
        assert_eq!(miss.culprit.as_deref(), Some("fabric-api"));
        assert_eq!(miss.required_version.as_deref(), Some("0.92.0 or later"));
        let out = r.iter().find(|i| i.category == Category::OutdatedMod).expect("przestarzały mod");
        assert_eq!(out.culprit.as_deref(), Some("sodium"));
        assert_eq!(out.required_version.as_deref(), Some("0.5.0 or later"));
        assert!(out.summary.contains("0.4.10"));
        assert!(!miss.log_snippet.is_empty());
    }

    #[test]
    fn forge_missing_mandatory_dependencies() {
        let log = "net.minecraftforge.fml.ModLoadingException: Mod Loading has failed\n\
Missing or unsupported mandatory dependencies:\n\
\tMod ID: 'geckolib', Requested by: 'alexsmobs', Expected range: '[4.2,)', Actual version: '[MISSING]'\n\
\tMod ID: 'curios', Requested by: 'artifacts', Expected range: '[5.1.0,)', Actual version: '5.0.2'\n";
        let r = run(None, Some(log), None, &[]);
        let g = r.iter().find(|i| i.culprit.as_deref() == Some("geckolib")).unwrap();
        assert_eq!(g.category, Category::MissingMod);
        assert_eq!(g.required_version.as_deref(), Some("[4.2,)"));
        let c = r.iter().find(|i| i.culprit.as_deref() == Some("curios")).unwrap();
        assert_eq!(c.category, Category::OutdatedMod);
        assert_eq!(c.suggested_action.as_ref().unwrap().kind, "updateMod");
    }

    #[test]
    fn neoforge_requires_or_above() {
        let log = "Mod Loading has failed\n - Mod 'Create' requires flywheel 1.0.0 or above\n\tCurrently, flywheel is not installed\n";
        let r = run(Some(log), None, None, &[]);
        let i = r.iter().find(|i| i.culprit.as_deref() == Some("flywheel")).expect("flywheel");
        assert_eq!(i.category, Category::MissingMod);
        assert_eq!(i.required_version.as_deref(), Some("[1.0.0,)"));
    }

    #[test]
    fn java_unsupported_class_version() {
        let log = "Exception in thread \"main\" java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0\n";
        let r = run(Some(log), None, None, &[]);
        let j = r.iter().find(|i| i.category == Category::Java).unwrap();
        assert_eq!(j.required_version.as_deref(), Some("Java 21"));
        assert_eq!(j.suggested_action.as_ref().unwrap().target.as_deref(), Some("21"));
        assert_eq!(java_for_class_version(61), Some(17));
        assert_eq!(java_for_class_version(69), Some(25));
        assert_eq!(java_for_class_version(50), None);
    }

    #[test]
    fn java_brak_pliku() {
        let r = run(Some("java.io.IOException: Cannot run program \"/opt/jdk/bin/java\" (in directory \"x\"): error=2"), None, None, &[]);
        assert!(r.iter().any(|i| i.category == Category::Java && i.title.contains("pliku Javy")));
    }

    #[test]
    fn hs_err_graphics_i_pamiec() {
        let gfx = "#\n# A fatal error has been detected by the Java Runtime Environment:\n#\n#  SIGSEGV (0xb) at pc=0x00007f, pid=1, tid=2\n#\n# Problematic frame:\n# C  [libnvidia-glcore.so.535+0x12a]\n#\n";
        let r = run(None, None, Some(gfx), &[]);
        assert!(r.iter().any(|i| i.category == Category::Graphics && i.suggested_action.as_ref().is_some_and(|a| a.kind == "updateDrivers")));
        let mem = "# There is insufficient memory for the Java Runtime Environment to continue.\n# Native memory allocation (mmap) failed to map 1234 bytes\n# A fatal error has been detected by the Java Runtime Environment:\n";
        let r = run(None, None, Some(mem), &[]);
        assert!(r.iter().any(|i| i.category == Category::Memory));
        let other = "# A fatal error has been detected by the Java Runtime Environment:\n#\n# Problematic frame:\n# V  [libjvm.so+0x1]\n";
        assert!(run(None, None, Some(other), &[]).iter().any(|i| i.category == Category::Java));
    }

    #[test]
    fn mod_crash_suspected_i_stacktrace() {
        let crash = "---- Minecraft Crash Report ----\nDescription: Rendering entity\n\njava.lang.NullPointerException: x\n\tat me.jellysquid.mods.sodium.client.render.Foo.bar(Foo.java:10)\n\tat net.minecraft.client.Minecraft.run(Minecraft.java:1)\n\n-- System Details --\nDetails:\n\tMinecraft Version: 1.20.1\n\tSuspected Mods: \n\t\tSodium (sodium): 0.5.3+mc1.20.1\n\n";
        let mods = [m("sodium", "0.5.3"), m("lithium", "0.11")];
        let r = run(None, Some(crash), None, &mods);
        let c = r.iter().find(|i| i.category == Category::ModCrash).unwrap();
        assert_eq!(c.culprit.as_deref(), Some("sodium"));
        assert_eq!(c.suggested_action.as_ref().unwrap().kind, "disableMod");
        // sam stos (bez sekcji Suspected Mods)
        let only = "java.lang.IllegalStateException\n\tat com.example.lithium.world.Chunk.tick(Chunk.java:5)\n\tat net.minecraft.server.Main.main(Main.java:1)\n";
        let r2 = run(Some(only), None, None, &mods);
        assert_eq!(r2.iter().find(|i| i.category == Category::ModCrash).and_then(|i| i.culprit.clone()).as_deref(), Some("lithium"));
    }

    #[test]
    fn mixin_od_moda() {
        let log = "[ERROR]: Mixin apply for mod badmod failed badmod.mixins.json:Foo -> net.minecraft.A: org.spongepowered.asm.mixin.injection.throwables.InvalidInjectionException Critical injection failure: Callback from mod badmod\n";
        let mods = [m("badmod", "1.0")];
        let r = run(Some(log), None, None, &mods);
        assert!(r.iter().any(|i| i.category == Category::ModCrash && i.culprit.as_deref() == Some("badmod")));
    }

    #[test]
    fn grafika_glfw_pixel_format_vram() {
        let r = run(Some("[Render thread/ERROR]: GLFW error 65542: WGL: The driver does not appear to support OpenGL\n"), None, None, &[]);
        assert!(r.iter().any(|i| i.category == Category::Graphics && i.title.contains("GLFW")));
        let r = run(Some("Pixel format not accelerated\n"), None, None, &[]);
        assert!(r.iter().any(|i| i.category == Category::Graphics));
        let r = run(Some("[Render thread/ERROR]: ########## GL ERROR ##########\n@ Post render\n1285: GL_OUT_OF_MEMORY\n"), None, None, &[]);
        assert!(r.iter().any(|i| i.title.contains("VRAM")));
    }

    #[test]
    fn konflikt_optifine_iris() {
        let mods = [m("iris", "1.6"), m("optifine_HD_U_I7", "?")];
        let r = run(Some("java.lang.RuntimeException: Exception while loading"), None, None, &mods);
        assert!(r.iter().any(|i| i.category == Category::Graphics && i.culprit.as_deref() == Some("optifine")));
    }

    #[test]
    fn pamiec_heap_i_gc() {
        let r = run(Some("Exception in thread \"Render thread\" java.lang.OutOfMemoryError: Java heap space\n"), None, None, &[]);
        let i = r.iter().find(|i| i.category == Category::Memory).unwrap();
        assert_eq!(i.suggested_action.as_ref().unwrap().kind, "increaseRam");
        let r = run(Some("java.lang.OutOfMemoryError: GC overhead limit exceeded\n"), None, None, &[]);
        assert!(r.iter().any(|i| i.category == Category::Memory && i.title.contains("Garbage")));
    }

    #[test]
    fn nieznany_i_pusty() {
        assert!(run(Some("[INFO]: wszystko dobrze\n"), None, None, &[]).is_empty());
        let r = run(None, Some("---- Minecraft Crash Report ----\nDescription: Something odd\n"), None, &[]);
        assert_eq!(r[0].category, Category::Unknown);
    }

    #[test]
    fn sanitizer_nick_gracza_i_ipv6() {
        let s = sanitize("Setting user: Notch\nconnect 2001:db8::1 oraz fe80::1ff:fe23:4567:890a i 12:00:00 [main/INFO]");
        assert!(!s.contains("Notch") && !s.contains("2001:db8") && !s.contains("fe80"));
        assert!(s.contains("12:00:00"));
    }

    #[test]
    fn sanitizer_usuwa_dane_osobiste() {
        let t = "C:\\Users\\Jan Kowalski\\AppData\\x /home/domi/.local/share --accessToken eyJhbGciOi.abcdefgh12345.sig1234 uuid 123e4567-e89b-12d3-a456-426614174000 ip 192.168.1.20:25565 mail a.b@c.pl token=abcdef1234567890XYZ";
        let o = sanitize(t);
        for bad in ["Kowalski", "domi", "eyJhbGci", "123e4567", "192.168", "a.b@c.pl", "abcdef1234567890"] {
            assert!(!o.contains(bad), "wyciek: {bad} w {o}");
        }
        for ok in ["<USER>", "<UUID>", "<IP>", "<EMAIL>", "<REDACTED>"] {
            assert!(o.contains(ok), "brak {ok} w {o}");
        }
    }

    #[test]
    fn prompt_zawiera_kontekst_i_jest_krotki() {
        let log: String = (0..120).map(|i| if i == 70 { "Caused by: java.lang.NullPointerException\n".to_string() } else { format!("line {i} /home/jan/x\n") }).collect();
        let mut i = issue(Category::ModCrash, Severity::Error, "Awaria w modzie X", "opis", &log, 0);
        i.log_snippet = log;
        let p = build_prompt("1.20.1", "fabric", Some("0.15.11"), Some("17.0.9"), 6, &[i]);
        assert!(p.contains("1.20.1") && p.contains("fabric 0.15.11") && p.contains("17.0.9") && p.contains("6 GB"));
        assert!(p.contains("Caused by: java.lang.NullPointerException"));
        assert!(!p.contains("/home/jan"));
        assert!(p.lines().count() < 80);
    }

    #[test]
    fn analyze_text_i_anchor() {
        let log = "[INFO]: start\n[ERROR]: Pixel format not accelerated\n[INFO]: dalej\n";
        let r = analyze_text(log, "latest.log", None);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].anchor, "[ERROR]: Pixel format not accelerated");
        let r = analyze_text("java.lang.OutOfMemoryError: Java heap space\n", "crash-2026-01-01_x.txt", None);
        assert_eq!(r[0].category, Category::Memory);
    }

    #[test]
    fn snippet_ma_15_do_30_linii() {
        let text: String = (0..100).map(|i| format!("line {i}\n")).collect();
        let s = snippet(&text, 50);
        let n = s.lines().count();
        assert!((15..=30).contains(&n), "n = {n}");
        let short = snippet("a\nb\nc\n", 1);
        assert_eq!(short.lines().count(), 3);
    }
}
