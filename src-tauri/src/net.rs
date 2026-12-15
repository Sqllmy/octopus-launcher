//! Bezpieczny klient HTTP (timeouty, limit przekierowań, blokada sieci prywatnych – SSRF)
//! oraz limity rozpakowywania archiwów.

use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use crate::validate::is_public_ip;

/// Rozwiązuje nazwy, ale odrzuca adresy loopback/prywatne/link-local (także po przekierowaniach).
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let host = name.as_str().to_string();
            let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0)).await?.filter(|a| is_public_ip(a.ip())).collect();
            if addrs.is_empty() {
                return Err(format!("host {host} nie wskazuje na adres publiczny").into());
            }
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}

/// Sprawdza adres docelowy pobierania: `https`, bez danych logowania, bez adresów lokalnych.
pub fn check_url(url: &str) -> Result<()> {
    let u = reqwest::Url::parse(url).with_context(|| format!("niepoprawny adres: {url}"))?;
    if u.scheme() != "https" {
        bail!("dozwolone są tylko adresy https: {url}");
    }
    if !u.username().is_empty() || u.password().is_some() {
        bail!("adres nie może zawierać danych logowania");
    }
    match u.host() {
        None => bail!("adres bez hosta"),
        Some(url::Host::Domain(d)) => {
            let d = d.to_ascii_lowercase();
            if d == "localhost" || d.ends_with(".localhost") || d.ends_with(".local") || d.ends_with(".internal") {
                bail!("adresy lokalne są niedozwolone");
            }
        }
        Some(url::Host::Ipv4(ip)) if !is_public_ip(ip.into()) => bail!("adresy lokalne są niedozwolone"),
        Some(url::Host::Ipv6(ip)) if !is_public_ip(ip.into()) => bail!("adresy lokalne są niedozwolone"),
        _ => {}
    }
    Ok(())
}

/// Hosty dozwolone w plikach `.mrpack` (zgodnie ze specyfikacją formatu).
const MRPACK_HOSTS: &[&str] = &["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];

pub fn check_mrpack_url(url: &str) -> Result<()> {
    check_url(url)?;
    let host = reqwest::Url::parse(url)?.host_str().unwrap_or_default().to_ascii_lowercase();
    if !MRPACK_HOSTS.contains(&host.as_str()) {
        bail!("host {host} nie jest dozwolony w paczkach Modrinth");
    }
    Ok(())
}

pub fn build_client() -> reqwest::Client {
    let redirect = reqwest::redirect::Policy::custom(|a| {
        if a.previous().len() >= 5 {
            return a.error("zbyt wiele przekierowań");
        }
        match check_url(a.url().as_str()) {
            Ok(()) => a.follow(),
            Err(e) => a.error(e.to_string()),
        }
    });
    reqwest::Client::builder()
        .user_agent(concat!("octopus-launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .timeout(Duration::from_secs(60 * 30))
        .redirect(redirect)
        .dns_resolver(Arc::new(PublicOnly))
        .build()
        .expect("klient HTTP")
}

/// Limity rozpakowywania: liczba wpisów i łączna liczba bajtów po dekompresji.
pub struct Budget {
    entries: u64,
    bytes: u64,
    max_entries: u64,
    max_bytes: u64,
}

impl Budget {
    pub fn new(max_entries: u64, max_bytes: u64) -> Self {
        Self { entries: 0, bytes: 0, max_entries, max_bytes }
    }

    /// Liczy kolejny wpis archiwum.
    pub fn entry(&mut self) -> Result<()> {
        self.entries += 1;
        if self.entries > self.max_entries {
            bail!("archiwum ma zbyt wiele plików (limit {})", self.max_entries);
        }
        Ok(())
    }

    /// Zalicza `n` bajtów (gdy rozmiar jest znany z nagłówka wpisu).
    pub fn add(&mut self, n: u64) -> Result<()> {
        self.bytes = self.bytes.saturating_add(n);
        if self.bytes > self.max_bytes {
            bail!("rozpakowane dane przekraczają limit {} MB", self.max_bytes / 1_048_576);
        }
        Ok(())
    }

    /// Kopiuje dane, przerywając po przekroczeniu łącznego limitu rozmiaru.
    pub fn copy(&mut self, r: &mut impl Read, w: &mut impl Write) -> Result<()> {
        let left = self.max_bytes.saturating_sub(self.bytes);
        let n = std::io::copy(&mut r.take(left + 1), w)?;
        self.bytes += n;
        if self.bytes > self.max_bytes {
            bail!("rozpakowane dane przekraczają limit {} MB", self.max_bytes / 1_048_576);
        }
        Ok(())
    }
}

/// Czy cel dowiązania (względem katalogu wpisu) pozostaje wewnątrz archiwum.
pub fn link_stays_inside(entry: &std::path::Path, target: &std::path::Path) -> bool {
    use std::path::Component;
    if target.is_absolute() {
        return false;
    }
    let mut depth: i64 = entry.parent().map_or(0, |p| p.components().filter(|c| matches!(c, Component::Normal(_))).count() as i64);
    for c in target.components() {
        match c {
            Component::Normal(_) => depth += 1,
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            Component::CurDir => {}
            _ => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn url_checks() {
        assert!(check_url("https://cdn.modrinth.com/data/x.jar").is_ok());
        assert!(check_url("http://cdn.modrinth.com/x").is_err());
        assert!(check_url("https://127.0.0.1/x").is_err());
        assert!(check_url("https://[::1]/x").is_err());
        assert!(check_url("https://192.168.1.5/x").is_err());
        assert!(check_url("https://localhost/x").is_err());
        assert!(check_mrpack_url("https://cdn.modrinth.com/a.jar").is_ok());
        assert!(check_mrpack_url("https://example.com/a.jar").is_err());
    }

    #[test]
    fn budget_limits() {
        let mut b = Budget::new(2, 10);
        b.entry().unwrap();
        b.entry().unwrap();
        assert!(b.entry().is_err());
        let mut b = Budget::new(5, 10);
        assert!(b.copy(&mut &b"12345678"[..], &mut Vec::new()).is_ok());
        assert!(b.copy(&mut &b"12345"[..], &mut Vec::new()).is_err());
    }

    #[test]
    fn links() {
        assert!(link_stays_inside(Path::new("a/b/c"), Path::new("../x")));
        assert!(!link_stays_inside(Path::new("a/c"), Path::new("../../x")));
        assert!(!link_stays_inside(Path::new("a/c"), Path::new("/etc/passwd")));
    }
}
