//! Warstwa logowania. Każdy sposób logowania implementuje `AuthProvider`
//! i zwraca `Session` używaną przy budowie argumentów gry.

pub mod microsoft;
pub mod store;

use anyhow::Result;
use async_trait::async_trait;
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct Session {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    /// Zawsze "msa" (konto Microsoft).
    pub user_type: String,
    /// true, gdy sesja pochodzi z pamięciowego cache (awaria sieci/autoryzacji przy odświeżaniu).
    #[serde(skip)]
    pub from_cache: bool,
}

#[async_trait]
pub trait AuthProvider: Send + Sync {
    #[allow(dead_code)]
    fn id(&self) -> &'static str;
    async fn login(&self) -> Result<Session>;
}
