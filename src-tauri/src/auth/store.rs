//! Magazyn kont (`accounts.json`): dowolna liczba kont Microsoft i Offline, jedno aktywne.
//! Refresh tokeny Microsoftu trafiają do systemowego magazynu poświadczeń (Secret Service, Keychain,
//! Credential Manager); gdy ten jest niedostępny, zapisywane są w pliku z trybem 0600. Nigdy nie trafiają do UI.

use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};

use crate::paths;

static LOCK: Mutex<()> = Mutex::new(());

const KEYRING_SERVICE: &str = "octopus-launcher";

/// Blokada z odzyskiwaniem po zatruciu (panika w innym wątku nie wyłącza kont).
fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn secret_get(id: &str) -> Option<String> {
    keyring::Entry::new(KEYRING_SERVICE, id).ok()?.get_password().ok()
}

fn secret_set(id: &str, token: &str) -> bool {
    keyring::Entry::new(KEYRING_SERVICE, id).and_then(|e| e.set_password(token)).is_ok()
}

fn secret_del(id: &str) {
    if let Ok(e) = keyring::Entry::new(KEYRING_SERVICE, id) {
        let _ = e.delete_credential();
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Account {
    pub id: String,
    /// "microsoft" | "offline"
    pub kind: String,
    pub username: String,
    pub uuid: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub skin_url: Option<String>,
    /// "classic" | "slim"
    #[serde(default)]
    pub skin_variant: Option<String>,
    #[serde(default)]
    pub cape_url: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct Store {
    active: Option<String>,
    accounts: Vec<Account>,
}

/// Widok konta dla UI (bez tokenów).
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub kind: String,
    pub username: String,
    pub uuid: String,
    pub skin_url: Option<String>,
    pub skin_variant: Option<String>,
    pub cape_url: Option<String>,
    pub active: bool,
}

fn read() -> Store {
    if let Ok(b) = std::fs::read(paths::accounts_file()) {
        if let Ok(mut s) = serde_json::from_slice::<Store>(&b) {
            let mut legacy = false;
            for a in s.accounts.iter_mut().filter(|a| a.kind == "microsoft") {
                if a.refresh_token.is_some() {
                    legacy = true; // token jawnym tekstem w pliku – przenieś do magazynu
                } else {
                    a.refresh_token = secret_get(&a.id);
                }
            }
            if legacy {
                let _ = write(&s);
            }
            return s;
        }
    }
    let st = migrate();
    if st.accounts.iter().any(|a| a.refresh_token.is_some()) && write(&st).is_ok() {
        let _ = std::fs::remove_file(paths::auth_file()); // stary plik z tokenem jawnym tekstem
    }
    st
}

/// Jednorazowa migracja ze starego `auth.json` (jedno konto Microsoft) i ustawień (nick offline).
fn migrate() -> Store {
    let mut st = Store::default();
    let cfg = crate::config::load();
    #[derive(Deserialize)]
    struct Old {
        username: String,
        uuid: String,
        refresh_token: String,
        #[serde(default)]
        skin_url: Option<String>,
    }
    let ms = std::fs::read(paths::auth_file()).ok().and_then(|b| serde_json::from_slice::<Old>(&b).ok());
    if let Some(o) = ms {
        st.accounts.push(Account {
            id: format!("ms-{}", o.uuid),
            kind: "microsoft".into(),
            username: o.username,
            uuid: o.uuid.clone(),
            refresh_token: Some(o.refresh_token),
            skin_url: o.skin_url,
            ..Default::default()
        });
        if cfg.account_type == "microsoft" {
            st.active = Some(format!("ms-{}", o.uuid));
        }
    }
    let name = cfg.username.trim();
    if !name.is_empty() && super::offline::valid_name(name) {
        let acc = offline_account(name);
        if st.active.is_none() {
            st.active = Some(acc.id.clone());
        }
        st.accounts.push(acc);
    }
    if st.active.is_none() {
        st.active = st.accounts.first().map(|a| a.id.clone());
    }
    st
}

fn offline_account(name: &str) -> Account {
    let slug: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    Account {
        id: format!("off-{}", slug.to_lowercase()),
        kind: "offline".into(),
        username: name.to_string(),
        uuid: super::offline_uuid(name),
        ..Default::default()
    }
}

fn write(st: &Store) -> Result<()> {
    // tokeny lądują w magazynie systemowym; w pliku zostają tylko, gdy magazyn jest niedostępny
    let mut disk = st.clone();
    for a in disk.accounts.iter_mut() {
        if let Some(t) = a.refresh_token.as_deref() {
            if secret_set(&a.id, t) {
                a.refresh_token = None;
            }
        }
    }
    crate::fsutil::create_private_dir(&paths::root())?;
    crate::fsutil::write_private(&paths::accounts_file(), serde_json::to_vec_pretty(&disk)?)?;
    Ok(())
}

fn view(st: &Store, a: &Account) -> AccountView {
    AccountView {
        id: a.id.clone(),
        kind: a.kind.clone(),
        username: a.username.clone(),
        uuid: a.uuid.clone(),
        skin_url: a.skin_url.clone(),
        skin_variant: a.skin_variant.clone(),
        cape_url: a.cape_url.clone(),
        active: st.active.as_deref() == Some(a.id.as_str()),
    }
}

pub fn list() -> Vec<AccountView> {
    let _g = lock();
    let st = read();
    st.accounts.iter().map(|a| view(&st, a)).collect()
}

pub fn get(id: &str) -> Result<Account> {
    let _g = lock();
    read().accounts.into_iter().find(|a| a.id == id).ok_or_else(|| anyhow!("Nie znaleziono konta"))
}

pub fn active() -> Option<Account> {
    let _g = lock();
    let st = read();
    let id = st.active.clone()?;
    st.accounts.into_iter().find(|a| a.id == id)
}

/// Dodaje lub aktualizuje konto (Microsoft rozpoznawane po UUID) i ustawia je jako aktywne.
pub fn upsert(mut acc: Account, make_active: bool) -> Result<AccountView> {
    let _g = lock();
    let mut st = read();
    match st.accounts.iter_mut().find(|a| a.kind == acc.kind && (a.uuid == acc.uuid || a.id == acc.id)) {
        Some(existing) => {
            acc.id = existing.id.clone();
            if acc.refresh_token.is_none() {
                acc.refresh_token = existing.refresh_token.clone();
            }
            *existing = acc.clone();
        }
        None => st.accounts.push(acc.clone()),
    }
    if make_active || st.active.is_none() {
        st.active = Some(acc.id.clone());
    }
    write(&st)?;
    Ok(view(&st, &acc))
}

pub fn add_offline(name: &str) -> Result<AccountView> {
    let name = name.trim();
    if !super::offline::valid_name(name) {
        bail!("Nick musi mieć 3–16 znaków: litery, cyfry lub _");
    }
    upsert(offline_account(name), true)
}

pub fn set_active(id: &str) -> Result<()> {
    let _g = lock();
    let mut st = read();
    if !st.accounts.iter().any(|a| a.id == id) {
        bail!("Nie znaleziono konta");
    }
    st.active = Some(id.to_string());
    write(&st)
}

pub fn remove(id: &str) -> Result<()> {
    let _g = lock();
    let mut st = read();
    st.accounts.retain(|a| a.id != id);
    secret_del(id);
    if st.active.as_deref() == Some(id) {
        st.active = st.accounts.first().map(|a| a.id.clone());
    }
    write(&st)
}

#[allow(dead_code)]
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
