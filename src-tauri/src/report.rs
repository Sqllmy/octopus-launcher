//! Zgłaszanie błędów: adres `issues/new` repozytorium z wypełnionym tytułem i treścią. Treść pochodzi wyłącznie
//! z już zanonimizowanego podsumowania diagnostycznego; nie zawiera tokenów zapisu ani sekretów.

use anyhow::{bail, Result};

use crate::launcher_update::REPOSITORY;

/// Bezpieczny limit długości całego adresu (przeglądarki/serwery obcinają bardzo długie URL-e).
const MAX_URL: usize = 7000;

fn base() -> Result<String> {
    let r = REPOSITORY.trim_end_matches('/');
    match r.strip_prefix("https://github.com/") {
        Some(p) if p.split('/').count() == 2 => Ok(format!("{r}/issues/new")),
        _ => bail!("Nieprawidłowy adres repozytorium: {REPOSITORY}"),
    }
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

/// Buduje adres nowego zgłoszenia. Zbyt długą treść skraca (na granicy znaku), dopisując znacznik.
pub fn issue_url(title: &str, body: &str) -> Result<String> {
    let head = format!("{}?title={}&body=", base()?, enc(title.trim()));
    let mut body = body.to_string();
    loop {
        let url = format!("{head}{}", enc(&body));
        if url.len() <= MAX_URL {
            return Ok(url);
        }
        if body.len() < 200 {
            bail!("Treść zgłoszenia jest zbyt długa");
        }
        let mut cut = body.len() - (url.len() - MAX_URL).max(200).min(body.len() / 2);
        while !body.is_char_boundary(cut) {
            cut -= 1;
        }
        body.truncate(cut);
        body.push_str("\n…(skrócono)");
    }
}

/// Treść zgłoszenia: opis środowiska + zanonimizowane podsumowanie + opcjonalny link do logu (mclo.gs).
pub fn compose_body(version: &str, os: &str, summary: &str, log_url: Option<&str>) -> String {
    let mut b = format!("**Octopus Launcher:** {version}\n**System:** {os}\n\n### Opis problemu\n_Opisz, co się stało i co robiłeś(-aś)._\n\n### Podsumowanie diagnostyczne (zanonimizowane)\n{summary}\n");
    if let Some(u) = log_url.filter(|u| u.starts_with("https://")) {
        b.push_str(&format!("\n### Log\n{u}\n"));
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adres_ma_tytul_i_tresc() {
        let u = issue_url("Błąd & crash", "linia 1\nlinia 2").unwrap();
        assert!(u.starts_with("https://github.com/") && u.contains("/issues/new?title="));
        assert!(u.contains("&body=") && u.contains("%0A") && !u.contains(' '));
    }

    #[test]
    fn dluga_tresc_jest_skracana() {
        let long = "ł".repeat(20_000);
        let u = issue_url("t", &long).unwrap();
        assert!(u.len() <= MAX_URL);
    }

    #[test]
    fn link_do_logu_tylko_https() {
        assert!(compose_body("1", "linux", "s", Some("https://mclo.gs/abc")).contains("https://mclo.gs/abc"));
        assert!(!compose_body("1", "linux", "s", Some("javascript:alert(1)")).contains("javascript"));
    }
}
