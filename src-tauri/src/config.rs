//! Trwałe ustawienia launchera (JSON w katalogu danych).

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::paths;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Domyślny RAM (instancja może go nadpisać).
    pub ram_gb: u32,
    /// Minimalna pamięć (-Xms) w GB.
    pub ram_min_gb: u32,
    /// Rozdzielczość okna gry (0 = domyślna) i tryb pełnoekranowy.
    pub window_width: u32,
    pub window_height: u32,
    /// Domyślną rozdzielczość okna (1600×900 na ekranach > 2560×1440) ustawiamy tylko raz.
    pub window_default_applied: bool,
    pub fullscreen: bool,
    /// Domyślna Java; `None` = autodetekcja.
    pub java_path: Option<String>,
    /// Identyfikator aplikacji Azure (logowanie OAuth2 PKCE).
    pub azure_client_id: String,
    /// Opcjonalny klucz API CurseForge.
    pub curseforge_key: String,
    pub selected_instance: Option<String>,
    /// Język interfejsu (kod pliku z `locales/`); pusty = automatycznie.
    pub language: String,
    /// Dodatkowe argumenty JVM (rozdzielane spacjami).
    pub jvm_args: String,
    /// "stable" | "rc" | "nightly".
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
    /// Motyw interfejsu: "contrast" | "neutral" | "warm" | "edgerunner" | "santa" | "kaukaz" | "custom:<id>".
    pub theme: String,
    /// Czy obowiązkowa konfiguracja początkowa została ukończona.
    #[serde(alias = "onboardingCompleted")]
    pub setup_completed: bool,
    /// Czy ekran powitalny (intro) został zatwierdzony; egzekwowany od `INTRO_ENFORCED_FROM`.
    pub intro_completed: bool,
    /// Eksperymentalne: OctoHub zastępuje standardową przeglądarkę treści.
    pub experimental_octohub: bool,
    /// Eksperymentalne: przywraca dawną przeglądarkę treści zamiast OctoHuba (domyślnie wyłączone).
    pub experimental_legacy_installer: bool,
    /// Pokazuje Roadmapę w menu bocznym (domyślnie ukryta).
    /// Testowe przyciski Ko-fi / Patreon w pasku bocznym (atrapy, bez żadnej akcji sieciowej).
    pub show_support_buttons: bool,
    /// Eksperymentalna zakładka „Znajomi” (wczesna alfa, sam szkielet).
    pub experimental_friends: bool,
    /// Eksperymentalne: eksport paczek do formatu `.0cto` (Beta). Domyślnie włączony.
    pub experimental_octo_export: bool,
    /// Eksperymentalne: grupowanie wersji tej samej paczki na liście instancji. Domyślnie włączone.
    pub experimental_pack_grouping: bool,
    /// Położenie paska bocznego: "left" (domyślnie) | "right".
    pub sidebar_side: String,
    /// Animowane tła motywów specjalnych (zatrzymywane po utracie fokusu i podczas gry).
    pub animated_backgrounds: bool,
    /// Globalne ustawienia gry (options.txt) stosowane do profili.
    pub global_game: crate::game_options::GlobalGame,
    /// Skala interfejsu w procentach: 0 = automatyczna (wg rozdzielczości), inaczej 50–200 co 25.
    pub ui_scale: u32,
    /// Zachowanie kolejki zadań: "fifo" (w kolejności dodania) | "lifo" (najnowsze najpierw).
    pub queue_mode: String,
    /// Własny katalog instancji (pusty = domyślny w katalogu danych).
    pub instances_dir: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ram_gb: 4,
            ram_min_gb: 1,
            window_width: 0,
            window_height: 0,
            window_default_applied: false,
            fullscreen: false,
            java_path: None,
            azure_client_id: String::new(),
            curseforge_key: String::new(),
            selected_instance: None,
            language: String::new(),
            jvm_args: String::new(),
            update_channel: "stable".into(),
            auto_check_updates: true,
            last_update_check: 0,
            notify_launcher_update: true,
            notify_mod_updates: true,
            notify_downloads: true,
            notify_errors: true,
            system_notifications: false,
            theme: "neutral".into(),
            setup_completed: false,
            intro_completed: false,
            experimental_octohub: false,
            experimental_legacy_installer: false,
            show_support_buttons: false,
            experimental_friends: false,
            experimental_octo_export: true,
            experimental_pack_grouping: true,
            sidebar_side: "right".into(),
            animated_backgrounds: true,
            global_game: Default::default(),
            ui_scale: 0,
            queue_mode: "fifo".into(),
            instances_dir: String::new(),
        }
    }
}

/// Migracja starych identyfikatorów motywów (dark → contrast, light/warm-light/warm_light → warm).
pub fn migrate_theme(id: &str) -> String {
    match id {
        "dark" => "contrast",
        "light" | "warm-light" | "warm_light" => "warm",
        "neon" => "edgerunner",
        other => other,
    }
    .into()
}

pub fn load() -> Settings {
    let raw: Option<serde_json::Value> = std::fs::read(paths::settings_file()).ok().and_then(|b| serde_json::from_slice(&b).ok());
    // ustawienia sprzed kreatora (brak pola) oznaczają istniejącą instalację – nie pokazujemy go ponownie
    let legacy = raw.as_ref().is_some_and(|v| v.get("onboardingCompleted").is_none() && v.get("setupCompleted").is_none());
    let mut s: Settings = raw.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    if legacy {
        s.setup_completed = true;
    }
    // kanały: stable | rc | nightly; dawne release → stable, notr/beta/opentest → nightly
    s.update_channel = crate::launcher_update::normalize_channel(&s.update_channel).into();
    s.theme = migrate_theme(&s.theme);
    // skala: 0 (auto) albo 50–200 z krokiem 1 %; wartości spoza zakresu wracają do auto
    if s.ui_scale != 0 && !(50..=200).contains(&s.ui_scale) {
        s.ui_scale = 0;
    }
    if s.sidebar_side != "left" {
        s.sidebar_side = "right".into();
    }
    if s.queue_mode != "lifo" {
        s.queue_mode = "fifo".into();
    }
    s
}

pub fn save(s: &Settings) -> Result<()> {
    crate::fsutil::create_private_dir(&paths::root())?;
    crate::fsutil::write_private(&paths::settings_file(), serde_json::to_vec_pretty(s)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::migrate_theme;

    #[test]
    fn stare_motywy_sa_migrowane() {
        assert_eq!(migrate_theme("dark"), "contrast");
        assert_eq!(migrate_theme("light"), "warm");
        assert_eq!(migrate_theme("warm_light"), "warm");
        assert_eq!(migrate_theme("warm-light"), "warm");
        assert_eq!(migrate_theme("neon"), "edgerunner");
        assert_eq!(migrate_theme("edgerunner"), "edgerunner");
        assert_eq!(migrate_theme("custom:x"), "custom:x");
    }
}
