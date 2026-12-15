//! Pliki tłumaczeń `custom/locales/<kod>.csv` (dwie kolumny: `key,value`, UTF-8).
//!
//! Przy starcie brakujące pliki wbudowanych języków są tworzone, a w istniejących
//! DOPISYWANE są tylko brakujące klucze – edycje użytkownika nigdy nie są nadpisywane.

use crate::paths;

/// Wbudowane języki: (kod, zawartość CSV z `src/locales/`).
const BUILTIN: &[(&str, &str)] = &[
    ("pl", include_str!("../../src/locales/pl.csv")),
    ("en", include_str!("../../src/locales/en.csv")),
    ("ar", include_str!("../../src/locales/ar.csv")),
    ("bg", include_str!("../../src/locales/bg.csv")),
    ("cs", include_str!("../../src/locales/cs.csv")),
    ("da", include_str!("../../src/locales/da.csv")),
    ("de", include_str!("../../src/locales/de.csv")),
    ("el", include_str!("../../src/locales/el.csv")),
    ("es", include_str!("../../src/locales/es.csv")),
    ("fi", include_str!("../../src/locales/fi.csv")),
    ("fr", include_str!("../../src/locales/fr.csv")),
    ("hr", include_str!("../../src/locales/hr.csv")),
    ("hu", include_str!("../../src/locales/hu.csv")),
    ("id", include_str!("../../src/locales/id.csv")),
    ("it", include_str!("../../src/locales/it.csv")),
    ("ja", include_str!("../../src/locales/ja.csv")),
    ("ko", include_str!("../../src/locales/ko.csv")),
    ("lt", include_str!("../../src/locales/lt.csv")),
    ("nl", include_str!("../../src/locales/nl.csv")),
    ("no", include_str!("../../src/locales/no.csv")),
    ("pt", include_str!("../../src/locales/pt.csv")),
    ("ro", include_str!("../../src/locales/ro.csv")),
    ("ru", include_str!("../../src/locales/ru.csv")),
    ("sk", include_str!("../../src/locales/sk.csv")),
    ("sr", include_str!("../../src/locales/sr.csv")),
    ("sv", include_str!("../../src/locales/sv.csv")),
    ("tr", include_str!("../../src/locales/tr.csv")),
    ("uk", include_str!("../../src/locales/uk.csv")),
    ("vi", include_str!("../../src/locales/vi.csv")),
    ("zh-cn", include_str!("../../src/locales/zh-cn.csv")),
    ("zh-tw", include_str!("../../src/locales/zh-tw.csv")),
];

const MAX_FILE: u64 = 2 * 1024 * 1024;

/// Parser CSV (RFC 4180): cudzysłowy, podwojone cudzysłowy, przecinki i nowe linie w komórkach.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = vec![];
    let mut row: Vec<String> = vec![];
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
        } else {
            match c {
                '"' => quoted = true,
                ',' => row.push(std::mem::take(&mut cell)),
                '\r' | '\n' => {
                    if c == '\r' && chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut cell));
                    if row.iter().any(|x| !x.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                _ => cell.push(c),
            }
        }
    }
    row.push(cell);
    if row.iter().any(|x| !x.is_empty()) {
        rows.push(row);
    }
    rows
}

/// Słownik `klucz → wartość` z CSV (pomija nagłówek `key,value` i puste wartości).
pub fn parse_dict(text: &str) -> Vec<(String, String)> {
    parse_csv(text)
        .into_iter()
        .filter_map(|r| {
            let k = r.first()?.trim().to_string();
            let v = r.get(1).cloned().unwrap_or_default();
            (!k.is_empty() && k != "key" && !v.trim().is_empty()).then_some((k, v))
        })
        .collect()
}

fn cell(v: &str) -> String {
    if v.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v.to_string()
    }
}

pub fn csv_row(k: &str, v: &str) -> String {
    format!("{},{}\n", cell(k), cell(v))
}

/// Dopisuje do `existing` wiersze dla kluczy, których tam brakuje. `None` = nic do dopisania.
pub fn append_missing(existing: &str, builtin: &str) -> Option<String> {
    let have: std::collections::HashSet<String> = parse_csv(existing).into_iter().filter_map(|r| r.into_iter().next()).map(|k| k.trim().to_string()).collect();
    let add: String = parse_dict(builtin).iter().filter(|(k, _)| !have.contains(k)).map(|(k, v)| csv_row(k, v)).collect();
    if add.is_empty() {
        return None;
    }
    let mut out = existing.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&add);
    Some(out)
}

/// Tworzy/uzupełnia pliki wbudowanych języków w `custom/locales/`.
pub fn sync() {
    let dir = paths::locales_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    for (code, builtin) in BUILTIN {
        // nazwa pliku bez rozróżniania wielkości liter (np. użytkownik ma `zh-CN.csv`, a wbudowany kod to `zh-cn`)
        let wanted = format!("{code}.csv");
        let path = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().to_ascii_lowercase() == wanted)
            .map(|e| e.path())
            .unwrap_or_else(|| dir.join(&wanted));
        match std::fs::read_to_string(&path) {
            Ok(existing) => {
                if let Some(updated) = append_missing(&existing, builtin) {
                    let _ = std::fs::write(&path, updated);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let _ = std::fs::write(&path, builtin);
            }
            Err(_) => {} // np. nie-UTF-8 – nie ruszamy pliku użytkownika
        }
    }
}

#[derive(serde::Serialize)]
pub struct LocaleFile {
    pub code: String,
    pub content: String,
    /// `csv` albo `json`
    pub format: String,
}

/// Wszystkie pliki `*.csv` / `*.json` z `custom/locales/` (CSV ma pierwszeństwo przed JSON o tym samym kodzie).
pub fn list() -> Vec<LocaleFile> {
    let dir = paths::locales_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut out: Vec<LocaleFile> = vec![];
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let p = e.path();
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext != "csv" && ext != "json" {
            continue;
        }
        let (Some(code), Ok(md)) = (p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_ascii_lowercase()), e.metadata()) else { continue };
        if md.len() > MAX_FILE || code.is_empty() || code.len() > 12 || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&p) else { continue };
        if ext == "json" && serde_json::from_str::<serde_json::Value>(&content).is_err() {
            continue;
        }
        if let Some(i) = out.iter().position(|f| f.code == code) {
            if ext == "json" {
                continue; // CSV wygrywa
            }
            out.remove(i);
        }
        out.push(LocaleFile { code, content, format: ext });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quotes_commas_newlines_and_utf8() {
        let rows = parse_csv("\u{feff}key,value\r\na,\"x, \"\"y\"\"\"\nb,\"l1\nl2\"\nc,Ελληνικά ąę 日本語\n");
        assert_eq!(rows[1], vec!["a", "x, \"y\""]);
        assert_eq!(rows[2], vec!["b", "l1\nl2"]);
        assert_eq!(rows[3], vec!["c", "Ελληνικά ąę 日本語"]);
    }

    #[test]
    fn append_keeps_user_edits() {
        let user = "key,value\na,MOJE\n";
        let built = "key,value\na,orig\nb,\"x,y\"\n";
        let out = append_missing(user, built).unwrap();
        assert!(out.contains("a,MOJE") && !out.contains("orig"));
        assert!(out.ends_with("b,\"x,y\"\n"));
        assert!(append_missing(&out, built).is_none());
    }

    #[test]
    fn builtin_sets_are_identical() {
        let keys = |s: &str| parse_dict(s).into_iter().map(|(k, _)| k).collect::<std::collections::BTreeSet<_>>();
        let base = keys(BUILTIN[1].1);
        for (code, csv) in BUILTIN {
            assert_eq!(keys(csv), base, "{code}");
        }
    }
}
