//! Maskowanie danych osobistych i sekretów w logach przed ich wysłaniem lub wyeksportowaniem.

use std::sync::OnceLock;

use regex::Regex;

pub struct Redacted {
    pub text: String,
    pub count: usize,
}

fn patterns() -> &'static [(Regex, &'static str)] {
    static P: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    P.get_or_init(|| {
        let r = |s: &str| Regex::new(s).expect("poprawny regex");
        vec![
            (r(r"eyJ[A-Za-z0-9_-]{5,}\.[A-Za-z0-9_-]{5,}\.[A-Za-z0-9_-]*"), "[TOKEN]"),
            (
                r(r#"(?i)(access[_-]?token|refresh[_-]?token|id[_-]?token|session[_-]?id|authorization|bearer|client[_-]?secret|api[_-]?key|curseforge[_-]?key|token|password)(["'\s:=]+)[A-Za-z0-9._~+/=\-]{8,}"#),
                "${1}${2}[REDACTED]",
            ),
            (r(r"(?i)(Setting user:\s*)\S+"), "${1}[PLAYER]"),
            (r(r"(?i)(--(?:username|uuid|xuid|accessToken|clientId)\s+)\S+"), "${1}[REDACTED]"),
        ]
    })
}

fn variants(path: &str) -> Vec<String> {
    let mut v = vec![path.to_string(), path.replace('\\', "\\\\"), path.replace('\\', "/")];
    v.sort();
    v.dedup();
    v.retain(|s| s.len() >= 4);
    v
}

/// Maskuje katalog domowy, nazwę użytkownika systemu oraz tokeny i hasła.
pub fn redact(input: &str) -> Redacted {
    let mut text = input.to_string();
    let mut count = 0usize;
    let mut replace = |t: &mut String, from: &str, to: &str| {
        let n = t.matches(from).count();
        if n > 0 {
            *t = t.replace(from, to);
            count += n;
        }
    };
    if let Some(home) = dirs::home_dir() {
        let home = home.to_string_lossy().into_owned();
        let mut vs = variants(&home);
        vs.sort_by_key(|s| std::cmp::Reverse(s.len()));
        for v in vs {
            replace(&mut text, &v, "~");
        }
    }
    let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default();
    if user.len() >= 3 && user != "root" {
        // nazwa użytkownika jako osobny segment ścieżki lub słowo
        let re = Regex::new(&format!(r"(?i)(^|[^A-Za-z0-9_]){}([^A-Za-z0-9_]|$)", regex::escape(&user))).expect("poprawny regex");
        loop {
            let n = re.find_iter(&text).count();
            if n == 0 {
                break;
            }
            text = re.replace_all(&text, "${1}<user>${2}").into_owned();
            count += n;
        }
    }
    for (re, to) in patterns() {
        let n = re.find_iter(&text).count();
        if n > 0 {
            text = re.replace_all(&text, *to).into_owned();
            count += n;
        }
    }
    Redacted { text, count }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_secrets() {
        let r = redact("--accessToken abcdef123456 Setting user: Notch\nauthorization: Bearer eyJhbGciOi.eyJzdWIiOi.sig access_token=\"abcd1234efgh\"");
        assert!(!r.text.contains("abcdef123456") && !r.text.contains("Notch") && !r.text.contains("abcd1234efgh") && !r.text.contains("eyJhbGciOi"));
        assert!(r.count >= 4);
    }

    #[test]
    fn keeps_plain_text() {
        let r = redact("[12:00:00] [main/INFO]: Loading 12 mods");
        assert_eq!(r.text, "[12:00:00] [main/INFO]: Loading 12 mods");
        assert_eq!(r.count, 0);
    }
}
