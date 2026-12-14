//! Logowanie offline: nick + deterministyczny UUID v3 (jak `UUID.nameUUIDFromBytes`
//! z `"OfflinePlayer:<nick>"` w serwerach vanilla).

use anyhow::{bail, Result};
use async_trait::async_trait;
use md5::{Digest, Md5};

use super::{AuthProvider, Session};

pub fn offline_uuid(name: &str) -> String {
    let mut h: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    h[6] = (h[6] & 0x0f) | 0x30; // wersja 3
    h[8] = (h[8] & 0x3f) | 0x80; // wariant IETF
    let s = hex::encode(h);
    format!("{}-{}-{}-{}-{}", &s[0..8], &s[8..12], &s[12..16], &s[16..20], &s[20..32])
}

pub fn valid_name(u: &str) -> bool {
    (3..=16).contains(&u.len()) && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub struct OfflineAuth {
    username: String,
}

impl OfflineAuth {
    pub fn new(username: &str) -> Result<Self> {
        let u = username.trim();
        if !(3..=16).contains(&u.len()) || !u.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            bail!("Nick musi mieć 3–16 znaków: litery, cyfry lub _");
        }
        Ok(Self { username: u.to_string() })
    }
}

#[async_trait]
impl AuthProvider for OfflineAuth {
    fn id(&self) -> &'static str {
        "offline"
    }

    async fn login(&self) -> Result<Session> {
        Ok(Session {
            uuid: offline_uuid(&self.username),
            username: self.username.clone(),
            access_token: "0".into(),
            user_type: "legacy".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_is_v3_and_stable() {
        let u = offline_uuid("Steve");
        assert_eq!(u, offline_uuid("Steve"));
        assert_eq!(u.as_bytes()[14], b'3');
        assert_eq!(u.len(), 36);
    }
}
