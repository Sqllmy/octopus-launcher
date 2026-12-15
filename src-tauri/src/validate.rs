//! Walidacja danych z interfejsu, zanim trafią na dysk lub do procesu Javy.

use std::net::IpAddr;
use std::path::Path;

use anyhow::{bail, Result};

/// Ścieżka Javy: pusta albo istniejący plik wykonywalny o nazwie `java`/`javaw`.
pub fn java_path(p: &str) -> Result<()> {
    let p = p.trim();
    if p.is_empty() {
        return Ok(());
    }
    if p.len() > 1024 || p.chars().any(|c| c.is_control()) {
        bail!("Niepoprawna ścieżka Javy");
    }
    let path = Path::new(p);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase();
    if !matches!(stem.as_str(), "java" | "javaw") {
        bail!("Ścieżka Javy musi wskazywać plik „java”");
    }
    if !path.is_file() {
        bail!("Nie znaleziono pliku Javy: {p}");
    }
    Ok(())
}

const FORBIDDEN: &[&str] = &[
    "-javaagent", "-agentlib", "-agentpath", "-xbootclasspath", "-xrun", "-xdebug", "-xnoagent",
    "-xx:onerror", "-xx:onoutofmemoryerror", "-xx:flags", "-xx:vmoptionsfile", "-xx:+unlockdiagnosticvmoptions",
    "-xx:abortvmonexception", "-xx:+createcoredumponcrash", "--patch-module", "--upgrade-module-path",
    "--add-modules", "-jar", "-cp", "-classpath", "--class-path", "-d", "-djava.library.path", "-djava.system.class.loader",
    "-djdk.attach", "@",
];

/// Dodatkowe argumenty JVM: zakaz agentów, własnego classpath, hooków `OnError` i plików opcji.
pub fn jvm_args(a: &str) -> Result<()> {
    if a.len() > 2048 || a.chars().any(|c| c.is_control() && c != ' ') {
        bail!("Niepoprawne argumenty JVM");
    }
    for tok in a.split_whitespace() {
        let low = tok.to_ascii_lowercase();
        let key = low.split('=').next().unwrap_or("");
        if !low.starts_with('-') && !low.starts_with('@') {
            bail!("Argument JVM musi zaczynać się od „-”: {tok}");
        }
        if FORBIDDEN.iter().any(|f| key == *f || (f.len() > 3 && f.starts_with('-') && key.starts_with(f) && !f.starts_with("-d")))
            || low.starts_with('@')
        {
            bail!("Niedozwolony argument JVM: {tok}");
        }
    }
    Ok(())
}

/// Hosty, które otwieramy bez pytania.
const TRUSTED: &[&str] = &[
    "modrinth.com", "curseforge.com", "github.com", "githubusercontent.com", "minecraft.net", "microsoft.com",
    "live.com", "microsoftonline.com", "xbox.com", "trello.com", "feed-the-beast.com", "ftb.team", "mclo.gs",
    "adoptium.net", "minecraftforge.net", "neoforged.net", "fabricmc.net", "mojang.com", "gitlab.com",
];

pub enum UrlCheck {
    Trusted,
    NeedsConfirm(String),
}

/// Sprawdza adres do otwarcia w przeglądarce: tylko `https://`, bez danych logowania i adresów lokalnych.
pub fn external_url(url: &str) -> Result<UrlCheck> {
    let Some(rest) = url.strip_prefix("https://") else { bail!("Dozwolone są tylko adresy https") };
    if url.len() > 2048 || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        bail!("Niepoprawny adres");
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        bail!("Niepoprawny adres");
    }
    let host = authority.rsplit_once(':').filter(|(_, p)| p.chars().all(|c| c.is_ascii_digit())).map_or(authority, |(h, _)| h);
    let host = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if host.is_empty() || host == "localhost" || host.ends_with(".local") || host.ends_with(".internal") {
        bail!("Adresy lokalne są niedozwolone");
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if !is_public_ip(ip) {
            bail!("Adresy lokalne są niedozwolone");
        }
        return Ok(UrlCheck::NeedsConfirm(host));
    }
    if TRUSTED.iter().any(|t| host == *t || host.ends_with(&format!(".{t}"))) {
        Ok(UrlCheck::Trusted)
    } else {
        Ok(UrlCheck::NeedsConfirm(host))
    }
}

pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            !(v.is_loopback() || v.is_private() || v.is_link_local() || v.is_broadcast() || v.is_unspecified() || v.is_multicast()
                || o[0] == 0 || (o[0] == 100 && (64..128).contains(&o[1])) || (o[0] == 192 && o[1] == 0 && o[2] == 0))
        }
        IpAddr::V6(v) => {
            if let Some(m) = v.to_ipv4_mapped() {
                return is_public_ip(IpAddr::V4(m));
            }
            let s = v.segments();
            !(v.is_loopback() || v.is_unspecified() || v.is_multicast() || (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xffc0) == 0xfe80)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jvm_args_rules() {
        assert!(jvm_args("-Xmx4G -XX:+UseZGC -Dfoo=bar").is_ok());
        assert!(jvm_args("-javaagent:/tmp/x.jar").is_err());
        assert!(jvm_args("-XX:OnError=rm").is_err());
        assert!(jvm_args("-cp /x").is_err());
        assert!(jvm_args("@argfile").is_err());
        assert!(jvm_args("-Djava.library.path=/x").is_err());
        assert!(jvm_args("rm -rf").is_err());
    }

    #[test]
    fn urls() {
        assert!(matches!(external_url("https://modrinth.com/mod/x").unwrap(), UrlCheck::Trusted));
        assert!(matches!(external_url("https://evil.example/").unwrap(), UrlCheck::NeedsConfirm(_)));
        assert!(external_url("http://modrinth.com").is_err());
        assert!(external_url("https://user@modrinth.com").is_err());
        assert!(external_url("https://127.0.0.1/").is_err());
        assert!(external_url("https://localhost:3000").is_err());
        assert!(external_url("https://modrinth.com.evil.io/").map(|c| matches!(c, UrlCheck::NeedsConfirm(_))).unwrap());
    }

    #[test]
    fn ips() {
        assert!(!is_public_ip("10.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("169.254.1.1".parse().unwrap()));
        assert!(!is_public_ip("::1".parse().unwrap()));
        assert!(is_public_ip("1.1.1.1".parse().unwrap()));
    }
}

/// Własny katalog instancji: pusty albo bezwzględna ścieżka bez `..` i bez znaków sterujących.
pub fn instances_dir(p: &str) -> anyhow::Result<()> {
    let p = p.trim();
    if p.is_empty() {
        return Ok(());
    }
    let path = std::path::Path::new(p);
    if !path.is_absolute() || p.chars().any(|c| c.is_control()) || path.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        anyhow::bail!("Katalog instancji musi być bezwzględną ścieżką bez „..”");
    }
    if path.parent().is_none() {
        anyhow::bail!("Katalog instancji nie może być katalogiem głównym");
    }
    Ok(())
}

#[cfg(test)]
mod instances_dir_tests {
    #[test]
    fn instances_dir_rules() {
        assert!(super::instances_dir("").is_ok());
        assert!(super::instances_dir("relative/path").is_err());
        assert!(super::instances_dir("/").is_err());
        assert!(super::instances_dir("/home/x/../y").is_err());
        assert!(super::instances_dir("/home/x/instances").is_ok());
    }
}
