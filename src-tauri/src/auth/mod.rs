//! Warstwa logowania. Każdy sposób logowania implementuje `AuthProvider`
//! i zwraca `Session` używaną przy budowie argumentów gry.

pub mod microsoft;
pub mod offline;
pub mod store;

use anyhow::Result;
use async_trait::async_trait;
use serde::Serialize;

pub use offline::{offline_uuid, OfflineAuth};

#[derive(Serialize, Clone, Debug)]
pub struct Session {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    /// "legacy" (offline) lub "msa" (Microsoft).
    pub user_type: String,
}

#[async_trait]
pub trait AuthProvider: Send + Sync {
    #[allow(dead_code)]
    fn id(&self) -> &'static str;
    async fn login(&self) -> Result<Session>;
}
