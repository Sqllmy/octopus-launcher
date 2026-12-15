//! Trwałe ustawienia launchera (JSON w katalogu danych).

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::paths;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Nick w trybie offline.
    pub username: String,
    /// Domyślny RAM (instancja może go nadpisać).
    pub ram_gb: u32,
    /// Minimalna pamięć (-Xms) w GB.
    pub ram_min_gb: u32,
    /// Rozdzielczość okna gry (0 = domyślna) i tryb pełnoekranowy.
    pub window_width: u32,
    pub window_height: u32,
    pub fullscreen: bool,
    /// Domyślna Java; `None` = autodetekcja.
    pub java_path: Option<String>,
    /// "offline" | "microsoft"
    pub account_type: String,
    /// Identyfikator aplikacji Azure (Device Code flow).
    pub azure_client_id: String,
    /// Opcjonalny klucz API CurseForge.
    pub curseforge_key: String,
    pub selected_instance: Option<String>,
    /// Język interfejsu (kod pliku z `locales/`); pusty = automatycznie.
    pub language: String,
    /// Dodatkowe argumenty JVM (rozdzielane spacjami).
    pub jvm_args: String,
    /// Co zrobić po starcie gry: "console" | "nothing" | "minimize".
    pub launch_behavior: String,
    /// "release" | "notr".
    pub update_channel: String,
    /// Sprawdzaj aktualizacje launchera przy starcie.
    pub auto_check_updates: bool,
    /// Unix-time ostatniego sprawdzenia aktualizacji launchera (0 = nigdy).
    pub last_update_check: u64,
    /// Kategorie powiadomień w aplikacji.
    pub notify_launcher_update: bool,
    pub notify_mod_updates: bool,
    pub notify_downloads: bool,
    pub notify_errors: bool,
    /// Dodatkowo natywne powiadomienia systemowe.
    pub system_notifications: bool,
    /// Motyw interfejsu: "dark" | "neutral" | "light" | "warm" | "custom:<id>".
    pub theme: String,
    /// Czy obowiązkowa konfiguracja początkowa została ukończona.
    #[serde(alias = "onboardingCompleted")]
    pub setup_completed: bool,
    /// Własny katalog instancji (pusty = domyślny w katalogu danych).
    pub instances_dir: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            username: "Player".into(),
            ram_gb: 4,
            ram_min_gb: 1,
            window_width: 0,
            window_height: 0,
            fullscreen: false,
            java_path: None,
            account_type: "offline".into(),
            azure_client_id: String::new(),
            curseforge_key: String::new(),
            selected_instance: None,
            language: String::new(),
            jvm_args: String::new(),
            launch_behavior: "console".into(),
            update_channel: "release".into(),
            auto_check_updates: true,
            last_update_check: 0,
            notify_launcher_update: true,
            notify_mod_updates: true,
            notify_downloads: true,
            notify_errors: true,
            system_notifications: false,
            theme: "dark".into(),
            setup_completed: false,
            instances_dir: String::new(),
        }
    }
}

pub fn load() -> Settings {
    let raw: Option<serde_json::Value> = std::fs::read(paths::settings_file()).ok().and_then(|b| serde_json::from_slice(&b).ok());
    // ustawienia sprzed kreatora (brak pola) oznaczają istniejącą instalację – nie pokazujemy go ponownie
    let legacy = raw.as_ref().is_some_and(|v| v.get("onboardingCompleted").is_none() && v.get("setupCompleted").is_none());
    let mut s: Settings = raw.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    if legacy {
        s.setup_completed = true;
    }
    // dawne kanały: stable → release, beta/opentest/nightly → notr
    s.update_channel = match s.update_channel.as_str() {
        "release" | "notr" => s.update_channel,
        "stable" => "release".into(),
        _ => "notr".into(),
    };
    s
}

pub fn save(s: &Settings) -> Result<()> {
    crate::fsutil::create_private_dir(&paths::root())?;
    crate::fsutil::write_private(&paths::settings_file(), serde_json::to_vec_pretty(s)?)?;
    Ok(())
}
