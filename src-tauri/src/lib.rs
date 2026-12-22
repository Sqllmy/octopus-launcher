mod auth;
mod dashboard;
mod nbt;
mod octo_pack;
mod config;
mod events;
mod desktop;
mod favorites;
mod launcher_update;
mod locales;
mod fsutil;
mod history;
mod net;
mod redact;
mod validate;
mod media;
mod updates;
mod ftb;
mod installer;
mod instances;
mod java;
mod launch;
mod meta;
mod mods;
mod paths;
mod projects;
mod roadmap;
mod archive;
mod runtimes;
mod server_pack;
mod groups;
mod octohub;
mod skins;
mod game_options;
mod hardware;
mod log_analyzer;
mod ram_advice;
mod report;
mod metrics;
mod mod_repair;
mod window_title;
mod versions;

use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, bail, Context};
use auth::microsoft::MicrosoftAuth;
use auth::store::{self, AccountView};
use auth::AuthProvider;
use config::Settings;
use events::log;
use instances::{Instance, NewInstance};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::UpdaterExt;

#[derive(Clone)]
struct AppState {
    client: reqwest::Client,
    /// true podczas instalacji i działania gry.
    busy: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
    /// Numer bieżącej próby logowania przez przeglądarkę (zmiana = anulowanie poprzedniej).
    ms_gen: Arc<AtomicU64>,
}

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

// ---------- wersje / ustawienia / system ----------

#[tauri::command]
async fn get_versions(state: State<'_, AppState>) -> Result<Vec<versions::VersionEntry>, String> {
    versions::fetch(&state.client).await.map_err(err)
}

#[tauri::command]
fn load_settings() -> Settings {
    config::load()
}

fn validate_settings(s: &Settings) -> anyhow::Result<()> {
    validate::java_path(s.java_path.as_deref().unwrap_or(""))?;
    validate::instances_dir(&s.instances_dir)?;
    validate::jvm_args(&s.jvm_args)
}

fn validate_instance(i: &instances::Instance) -> anyhow::Result<()> {
    validate::java_path(i.java_path.as_deref().unwrap_or(""))?;
    validate::jvm_args(i.jvm_args.as_deref().unwrap_or(""))
}

#[tauri::command]
fn save_settings(settings: Settings) -> Result<(), String> {
    validate_settings(&settings).map_err(err)?;
    config::save(&settings).map_err(err)?;
    paths::set_instances_override(&settings.instances_dir);
    Ok(())
}

/// Sprawdza i tworzy własny katalog instancji, po czym od razu go używa. Istniejących instancji nie przenosi.
#[tauri::command]
fn set_instances_dir(state: State<'_, AppState>, path: String) -> Result<String, String> {
    if state.busy.load(Ordering::SeqCst) {
        return Err("Poczekaj na zakończenie instalacji lub gry".into());
    }
    validate::instances_dir(&path).map_err(err)?;
    let p = path.trim();
    if !p.is_empty() {
        std::fs::create_dir_all(p).map_err(|e| format!("Nie można utworzyć katalogu: {e}"))?;
        let probe = std::path::Path::new(p).join(".octopus-write-test");
        std::fs::write(&probe, b"").map_err(|e| format!("Brak zapisu w katalogu: {e}"))?;
        let _ = std::fs::remove_file(probe);
    }
    paths::set_instances_override(p);
    Ok(paths::instances_dir().to_string_lossy().into_owned())
}

fn rm_path(p: std::path::PathBuf, dir: bool, failed: &mut Vec<String>) {
    let r = if dir { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
    if let Err(e) = r {
        if e.kind() != std::io::ErrorKind::NotFound {
            failed.push(format!("{}: {e}", p.display()));
        }
    }
}

/// Przywraca launcher do stanu fabrycznego. Instancje są usuwane tylko przy `delete_instances`.
/// Zachowane zostają zasoby użytkownika (`custom/`: motywy, tłumaczenia, biblioteka skinów) i pobrane
/// pliki środowiska gry (`runtime/`).
#[tauri::command]
fn factory_reset(state: State<'_, AppState>, delete_instances: bool) -> Result<config::Settings, String> {
    if state.busy.load(Ordering::SeqCst) {
        return Err("Poczekaj na zakończenie instalacji lub gry".into());
    }
    let mut failed: Vec<String> = Vec::new();
    // konta i tokeny (także wpisy w systemowym magazynie sekretów)
    for a in auth::store::list() {
        if let Err(e) = auth::store::remove(&a.id) {
            failed.push(format!("konto {}: {e}", a.username));
        }
    }
    rm_path(paths::accounts_file(), false, &mut failed);
    rm_path(paths::auth_file(), false, &mut failed);
    rm_path(paths::root().join("instance-groups.json"), false, &mut failed);
    rm_path(paths::root().join("feed-seen.json"), false, &mut failed);
    rm_path(paths::root().join("history"), true, &mut failed);
    rm_path(paths::cache_dir(), true, &mut failed);
    if delete_instances {
        let base = paths::instances_dir();
        for i in instances::list() {
            if let Ok(d) = instances::dir(&i.id) {
                rm_path(d, true, &mut failed);
            }
        }
        let _ = std::fs::remove_dir(&base); // tylko gdy pusty
    }
    paths::set_instances_override("");
    rm_path(paths::settings_file(), false, &mut failed);
    if !failed.is_empty() {
        return Err(format!("Nie wszystko udało się usunąć: {}", failed.join("; ")));
    }
    Ok(config::Settings::default())
}

#[tauri::command]
fn system_memory_gb() -> u32 {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    (sys.total_memory() / (1024 * 1024 * 1024)) as u32
}

/// Otwiera adres http(s) w domyślnej przeglądarce albo plik/katalog w menedżerze plików.
/// Na Windows `explorer <url>` zamiast przeglądarki otwiera Eksplorator plików, więc adresy URL
/// przekazujemy do `url.dll,FileProtocolHandler` (domyślna aplikacja protokołu http/https).
fn open_with_system(target: &str) -> anyhow::Result<()> {
    let is_url = target.starts_with("https://") || target.starts_with("http://");
    let mut cmd = if cfg!(windows) {
        if is_url {
            let mut c = Command::new("rundll32");
            c.arg("url.dll,FileProtocolHandler").arg(target);
            c
        } else {
            let mut c = Command::new("explorer");
            c.arg(target);
            c
        }
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(target);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(target);
        c
    };
    cmd.spawn().context("nie udało się otworzyć")?;
    Ok(())
}

/// Otwiera w przeglądarce adresy https. Hosty spoza listy zaufanych wymagają `confirmed = true`
/// (UI pyta użytkownika); w przeciwnym razie zwracany jest błąd `confirm:<host>`.
#[tauri::command]
fn open_url(url: String, confirmed: Option<bool>) -> Result<(), String> {
    match validate::external_url(&url).map_err(err)? {
        validate::UrlCheck::Trusted => {}
        validate::UrlCheck::NeedsConfirm(host) if confirmed != Some(true) => return Err(format!("confirm:{host}")),
        validate::UrlCheck::NeedsConfirm(_) => {}
    }
    open_with_system(&url).map_err(err)
}

#[tauri::command]
fn open_instance_dir(id: String) -> Result<(), String> {
    let d = instances::dir(&id).map_err(err)?;
    open_with_system(&d.to_string_lossy()).map_err(err)
}

// ---------- Java ----------

#[tauri::command]
async fn detect_java() -> Result<Vec<java::JavaInstall>, String> {
    tauri::async_runtime::spawn_blocking(java::detect)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_java(app: AppHandle, state: State<'_, AppState>, major: u32) -> Result<(), String> {
    match runtimes::install(&app, &state.client, major).await {
        Ok(()) => Ok(()),
        Err(e) => {
            events::java_progress(&app, major, "error", 0, 0);
            Err(err(e))
        }
    }
}

/// Pakiet Java 8/16/17/21/25 jedną akcją (SHA-256, bezpieczne rozpakowanie, rollback przy błędzie).
#[tauri::command]
async fn install_java_bundle(app: AppHandle, state: State<'_, AppState>) -> Result<Vec<runtimes::BundleItem>, String> {
    Ok(runtimes::install_bundle(&app, &state.client).await)
}

#[tauri::command]
fn remove_java(major: u32) -> Result<(), String> {
    runtimes::remove(major).map_err(err)
}

// ---------- instancje i mody ----------

#[derive(serde::Serialize)]
struct InstanceView {
    #[serde(flatten)]
    inst: Instance,
    #[serde(rename = "modsCount")]
    mods_count: usize,
    #[serde(rename = "iconData")]
    icon_data: Option<String>,
}

#[tauri::command]
fn list_instances() -> Vec<InstanceView> {
    instances::list()
        .into_iter()
        .map(|inst| InstanceView { mods_count: mods::count_mods(&inst.id), icon_data: instances::icon_data(&inst.id), inst })
        .collect()
}

#[tauri::command]
fn duplicate_instance(id: String) -> Result<Instance, String> {
    instances::duplicate(&id).map_err(err)
}

#[tauri::command]
fn create_instance(new: NewInstance) -> Result<Instance, String> {
    instances::create(new).map_err(err)
}

#[tauri::command]
fn update_instance(instance: Instance) -> Result<(), String> {
    validate_instance(&instance).map_err(err)?;
    instances::save(&instance).map_err(err)
}

#[tauri::command]
fn delete_instance(id: String) -> Result<(), String> {
    instances::delete(&id).map_err(err)
}

#[tauri::command]
fn list_content(id: String, kind: String) -> Result<Vec<mods::ContentFile>, String> {
    mods::list_content(&id, &kind).map_err(err)
}

#[tauri::command]
fn toggle_content(id: String, kind: String, file: String) -> Result<String, String> {
    mods::toggle_content(&id, &kind, &file).map_err(err)
}

#[tauri::command]
fn remove_content(id: String, kind: String, file: String) -> Result<(), String> {
    mods::remove_content(&id, &kind, &file).map_err(err)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn search_content(
    state: State<'_, AppState>,
    source: String,
    kind: String,
    query: String,
    mc_version: String,
    loader: String,
    categories: Vec<String>,
    sort: String,
    offset: u32,
    limit: Option<u32>,
) -> Result<Vec<mods::ModHit>, String> {
    let limit = limit.unwrap_or(24).clamp(12, 100);
    mods::search(&state.client, &source, &kind, &query, &mc_version, &loader, &categories, &sort, offset, limit)
        .await
        .map_err(err)
}

#[tauri::command]
async fn install_content(
    app: AppHandle,
    state: State<'_, AppState>,
    source: String,
    kind: String,
    instance_id: String,
    project_id: String,
    version_id: Option<String>,
) -> Result<mods::InstallResult, String> {
    let inst = instances::get(&instance_id).map_err(err)?;
    let r = mods::install_content(&state.client, &source, &kind, &inst, &project_id, version_id.as_deref())
        .await
        .map_err(err)?;
    log(&app, "launcher", format!("{} ({}): zainstalowano {}", kind, inst.name, r.installed.join(", ")));
    for s in &r.skipped {
        log(&app, "launcher", format!("⚠ pominięto zależność: {s}"));
    }
    Ok(r)
}

#[tauri::command]
async fn install_modpack(
    app: AppHandle,
    state: State<'_, AppState>,
    source: String,
    project_id: String,
    version_id: Option<String>,
    icon_url: Option<String>,
) -> Result<Instance, String> {
    let inst = mods::install_modpack(&app, &state.client, &source, &project_id, version_id.as_deref())
        .await
        .map_err(err)?;
    if let Some(url) = icon_url.filter(|u| u.starts_with("https://")) {
        // Ikona paczki zapisywana lokalnie (best effort), by karta działała offline.
        if let Ok(resp) = state.client.get(&url).send().await {
            if let Ok(bytes) = resp.bytes().await {
                let _ = instances::set_icon_bytes(&inst.id, &bytes);
            }
        }
    }
    // Loader (i resztę plików gry) doinstalowujemy w tle, żeby pierwszy start był szybki.
    let (app2, st) = (app.clone(), state.inner().clone());
    let inst2 = inst.clone();
    tauri::async_runtime::spawn(async move { prepare_instance(&app2, &st, &inst2).await });
    Ok(inst)
}

/// Instalacja modpacka CurseForge z lokalnego pliku `.zip` (manifest.json + overrides/).
#[tauri::command]
async fn install_modpack_zip(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<Instance, String> {
    let p = std::path::PathBuf::from(&path);
    if !p.is_file() || p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("zip")) != Some(true) {
        return Err("Wskaż plik .zip z modpackiem CurseForge".into());
    }
    let inst = mods::install_curseforge_zip(&app, &state.client, &p).await.map_err(err)?;
    let (app2, st) = (app.clone(), state.inner().clone());
    let inst2 = inst.clone();
    tauri::async_runtime::spawn(async move { prepare_instance(&app2, &st, &inst2).await });
    Ok(inst)
}

/// Pliki modpacka do ręcznego pobrania; przy okazji wykrywa już pobrane w katalogu Pobrane.
#[tauri::command]
fn missing_files(id: String, scan: bool) -> Result<Vec<mods::MissingFile>, String> {
    if scan { mods::scan_downloads(&id) } else { Ok(mods::read_missing(&id)) }.map_err(err)
}

/// Dopełnia brakujące mody modpacka CurseForge z Modrinth; zwraca to, czego nie znaleziono.
#[tauri::command]
async fn missing_from_modrinth(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<Vec<mods::MissingFile>, String> {
    mods::fill_from_modrinth(&app, &state.client, &id).await.map_err(err)
}

/// Dopełnia brakujące pliki paczki (np. z Modrinth) z CurseForge; zwraca to, czego nie znaleziono.
#[tauri::command]
async fn missing_from_curseforge(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<Vec<mods::MissingFile>, String> {
    mods::fill_from_curseforge(&app, &state.client, &id).await.map_err(err)
}

#[tauri::command]
fn favorites_list() -> Vec<favorites::Favorite> {
    favorites::list()
}

#[tauri::command]
fn favorite_add_file(instance_id: String, kind: String, file: String, name: String, mc_versions: Vec<String>, loaders: Vec<String>) -> Result<favorites::Favorite, String> {
    favorites::add_from_file(&instance_id, &kind, &file, &name, mc_versions, loaders).map_err(err)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn favorite_add_project(source: String, kind: String, project_id: String, name: String, icon_url: Option<String>, mc_versions: Vec<String>, loaders: Vec<String>) -> Result<favorites::Favorite, String> {
    favorites::add_project(&source, &kind, &project_id, &name, icon_url, mc_versions, loaders).map_err(err)
}

#[tauri::command]
fn favorite_update(id: String, name: String, mc_versions: Vec<String>, loaders: Vec<String>) -> Result<(), String> {
    favorites::update(&id, &name, mc_versions, loaders).map_err(err)
}

#[tauri::command]
fn favorite_remove(id: String) -> Result<(), String> {
    favorites::remove(&id).map_err(err)
}

/// Stosuje pasujące ulubione do instancji (bez nadpisywania istniejących plików).
#[tauri::command]
async fn favorites_apply(app: AppHandle, state: State<'_, AppState>, instance_id: String, kinds: Option<Vec<String>>) -> Result<favorites::ApplyResult, String> {
    let r = favorites::apply(&state.client, &instance_id, kinds.as_deref()).await.map_err(err)?;
    log(&app, "launcher", format!("Ulubione: skopiowano {}, zainstalowano {}, pominięto {}, błędy {}", r.copied.len(), r.installed.len(), r.skipped.len(), r.failed.len()));
    Ok(r)
}

#[tauri::command]
fn fav_packs_list() -> Vec<favorites::FavPack> {
    favorites::list_packs()
}

#[tauri::command]
fn fav_pack_save(id: Option<String>, name: String, items: Vec<String>) -> Result<favorites::FavPack, String> {
    favorites::save_pack(id, &name, items).map_err(err)
}

#[tauri::command]
fn fav_pack_remove(id: String) -> Result<(), String> {
    favorites::remove_pack(&id).map_err(err)
}

#[tauri::command]
fn fav_pack_preview(pack_id: String, mc_version: String, loader: String) -> Result<Vec<favorites::PackItem>, String> {
    favorites::preview_pack(&pack_id, &mc_version, &loader).map_err(err)
}

#[tauri::command]
async fn fav_pack_apply(app: AppHandle, state: State<'_, AppState>, pack_id: String, instance_id: String) -> Result<favorites::ApplyResult, String> {
    let r = favorites::apply_pack(&state.client, &instance_id, &pack_id).await.map_err(err)?;
    log(&app, "launcher", format!("Zestaw: dodano {}, pominięto {}, błędy {}", r.copied.len() + r.installed.len(), r.skipped.len(), r.failed.len()));
    Ok(r)
}

#[derive(serde::Serialize)]
struct PackInstance {
    instance: instances::Instance,
    result: favorites::ApplyResult,
}

#[tauri::command]
async fn fav_pack_create_instance(state: State<'_, AppState>, pack_id: String, new: instances::NewInstance) -> Result<PackInstance, String> {
    let (instance, result) = favorites::create_from_pack(&state.client, &pack_id, new).await.map_err(err)?;
    Ok(PackInstance { instance, result })
}

/// Sprawdza aktualizacje modów w podanych instancjach (po kolei).
#[tauri::command]
async fn check_mod_updates(state: State<'_, AppState>, instance_ids: Vec<String>) -> Result<Vec<updates::InstanceUpdates>, String> {
    let mut out = vec![];
    for id in instance_ids {
        out.push(updates::check_instance(&state.client, &id).await);
    }
    Ok(out)
}

#[tauri::command]
async fn apply_mod_updates(app: AppHandle, state: State<'_, AppState>, instance_id: String, updates: Vec<updates::ModUpdate>) -> Result<updates::UpdateResult, String> {
    let r = updates::apply(&state.client, &instance_id, updates).await.map_err(err)?;
    log(&app, "launcher", format!("Aktualizacje modów: zaktualizowano {}, błędy {}", r.updated.len(), r.failed.len()));
    Ok(r)
}

/// Czy bieżąca kompilacja wymaga zatwierdzenia ekranu powitalnego (nightly-11+ lub `OCTOPUS_FORCE_INTRO=1`).
#[tauri::command]
fn intro_enforced() -> bool {
    launcher_update::intro_enforced()
}

#[tauri::command]
async fn check_launcher_update(state: State<'_, AppState>, channel: String, force: Option<bool>) -> Result<launcher_update::UpdateCheck, String> {
    launcher_update::check(&state.client, &channel, force.unwrap_or(false)).await.map_err(err)
}

/// Lista wydań wybranego kanału (z cache'em odpowiedzi GitHub) do wyboru konkretnej wersji.
#[tauri::command]
async fn list_launcher_releases(state: State<'_, AppState>, channel: String, force: Option<bool>) -> Result<Vec<launcher_update::ReleaseEntry>, String> {
    launcher_update::list(&state.client, &channel, force.unwrap_or(false)).await.map_err(err)
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct UpdaterProgress {
    downloaded: u64,
    total: Option<u64>,
    /// "downloading" | "installing"
    stage: &'static str,
}

/// Pobiera i instaluje najnowsze wydanie z wybranego kanału (podpisane pliki z `latest.json`).
/// Postęp przychodzi eventem `updater-progress`; po sukcesie UI wywołuje `app_restart`.
#[tauri::command]
async fn install_launcher_update(app: AppHandle, state: State<'_, AppState>, channel: String, tag: Option<String>) -> Result<String, String> {
    if state.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return Err("Poczekaj na zakończenie instalacji lub zamknij grę przed aktualizacją launchera".into());
    }
    let res = install_launcher_update_inner(&app, &state, &channel, tag.as_deref()).await;
    if res.is_err() {
        state.busy.store(false, Ordering::SeqCst); // po sukcesie aplikacja się restartuje – flaga zostaje zajęta
    }
    res
}

async fn install_launcher_update_inner(app: &AppHandle, state: &AppState, channel: &str, tag: Option<&str>) -> Result<String, String> {
    // konkretna wersja (także starsza = downgrade) musi pochodzić z listy wybranego kanału
    let target = match tag {
        Some(t) => {
            let e = launcher_update::find_in_channel(&state.client, channel, t).await.map_err(err)?;
            if e.installed {
                return Err("Ta wersja jest już zainstalowana".into());
            }
            e.info
        }
        None => {
            let check = launcher_update::check(&state.client, channel, false).await.map_err(err)?;
            check.latest.filter(|_| check.update_available).ok_or_else(|| "Masz już najnowszą wersję launchera".to_string())?
        }
    };
    let latest = target;
    let url = launcher_update::manifest_url(&latest.tag).map_err(err)?;
    let url: url::Url = url.parse().map_err(|e| format!("{e}"))?;
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| format!("{e}"))?
        // wersję wybiera użytkownik z listy kanału: dopuszczamy także starszą (kontrolowany downgrade)
        .version_comparator(|current, remote| remote.version != current)
        .build()
        .map_err(|e| format!("{e}"))?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("To wydanie nie udostępnia automatycznej aktualizacji ({e}). Pobierz instalator ze strony wydania."))?
        .ok_or_else(|| "To wydanie nie udostępnia pliku aktualizacji dla tego systemu".to_string())?;

    let mut downloaded: u64 = 0;
    let app2 = app.clone();
    let app3 = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = app2.emit("updater-progress", UpdaterProgress { downloaded, total, stage: "downloading" });
            },
            move || {
                let _ = app3.emit("updater-progress", UpdaterProgress { downloaded: 0, total: None, stage: "installing" });
            },
        )
        .await
        .map_err(|e| format!("Aktualizacja nie powiodła się: {e}"))?;
    Ok(latest.tag)
}

/// Uruchamia launcher ponownie (po zainstalowaniu aktualizacji).
#[tauri::command]
fn app_restart(app: AppHandle) {
    app.restart();
}

// ---------- zrzuty ekranu i logi ----------

#[tauri::command]
fn list_screenshots(instance_id: Option<String>) -> Result<Vec<media::Screenshot>, String> {
    media::list_screenshots(instance_id.as_deref()).map_err(err)
}

#[tauri::command]
fn delete_screenshot(file_path: String) -> Result<(), String> {
    media::delete_screenshot(&file_path).map_err(err)
}

#[tauri::command]
fn rename_screenshot(file_path: String, new_name: String) -> Result<String, String> {
    media::rename_screenshot(&file_path, &new_name).map_err(err)
}

#[tauri::command]
fn copy_screenshot_to_clipboard(file_path: String) -> Result<(), String> {
    media::copy_to_clipboard(&file_path).map_err(err)
}

#[tauri::command]
fn reveal_in_file_manager(file_path: String) -> Result<(), String> {
    media::reveal(&file_path).map_err(err)
}

#[tauri::command]
fn list_instance_logs(instance_id: Option<String>) -> Result<Vec<media::LogFile>, String> {
    media::list_logs(instance_id.as_deref()).map_err(err)
}

#[tauri::command]
fn read_instance_log(file_path: String) -> Result<media::LogContent, String> {
    media::read_log(&file_path).map_err(err)
}

#[tauri::command]
fn preview_log_share(content: String) -> media::Preview {
    media::preview_share(&content)
}

#[tauri::command]
async fn upload_log_to_mclogs(state: State<'_, AppState>, content: String) -> Result<media::Uploaded, String> {
    media::upload_mclogs(&state.client, &content).await.map_err(err)
}

/// Czy to kompilacja testowa `notr` (tylko wtedy dostępny jest OctoHub).
#[tauri::command]
fn is_notr_build() -> bool {
    octohub::is_notr()
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn octohub_search(
    state: State<'_, AppState>,
    kind: String,
    query: String,
    mc_version: String,
    loader: String,
    categories: Vec<String>,
    sort: String,
    source: String,
    page: u32,
    limit: u32,
) -> Result<octohub::HubResult, String> {
    octohub::search(&state.client, &kind, &query, &mc_version, &loader, &categories, &sort, &source, page, limit)
        .await
        .map_err(err)
}

/// Grupy instancji, ulubione i notatki.
#[tauri::command]
fn instance_groups() -> groups::Groups {
    groups::get()
}

#[tauri::command]
fn instance_groups_set(groups: groups::Groups) -> Result<groups::Groups, String> {
    groups::set(groups).map_err(err)
}

#[tauri::command]
fn feed_seen() -> roadmap::Seen {
    roadmap::seen()
}

#[tauri::command]
fn feed_mark_seen(kind: String, id: String) -> Result<(), String> {
    roadmap::mark_seen(&kind, &id).map_err(err)
}

#[tauri::command]
async fn get_roadmap(state: State<'_, AppState>, force: bool) -> Result<roadmap::Roadmap, String> {
    roadmap::get(&state.client, force).await.map_err(err)
}

#[tauri::command]
fn cf_builtin() -> bool {
    mods::builtin_cf_key().is_some()
}

/// Pobiera wersję Minecrafta, loader (Fabric/Forge/NeoForge) i zasoby dla instancji.
async fn prepare_instance(app: &AppHandle, st: &AppState, inst: &Instance) {
    if st.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return; // trwa instalacja/gra – loader doinstaluje się przy starcie
    }
    let res = async {
        let game_dir = instances::dir(&inst.id)?;
        let entry = versions::fetch(&st.client)
            .await?
            .into_iter()
            .find(|v| v.id == inst.mc_version)
            .ok_or_else(|| anyhow!("Nieznana wersja: {}", inst.mc_version))?;
        let manual = inst.java_path.clone().or_else(|| config::load().java_path);
        log(app, "launcher", format!("Przygotowuję profil „{}” (Minecraft {} + {})…", inst.name, inst.mc_version, inst.loader));
        installer::install(app, &st.client, &entry, &inst.loader, inst.loader_version.as_deref(), &game_dir, manual.as_deref())
            .await?;
        anyhow::Ok(())
    }
    .await;
    st.busy.store(false, Ordering::SeqCst);
    match res {
        Ok(()) => log(app, "launcher", format!("Profil „{}” jest gotowy do gry.", inst.name)),
        Err(e) => log(app, "error", format!("Nie udało się przygotować profilu „{}”: {e:#} (zostanie ponowiona przy starcie gry)", inst.name)),
    }
}

// ---------- strony projektów ----------

#[tauri::command]
async fn get_project(
    state: State<'_, AppState>,
    source: String,
    kind: String,
    project_id: String,
) -> Result<projects::ProjectDetail, String> {
    projects::detail(&state.client, &source, &kind, &project_id).await.map_err(err)
}

#[tauri::command]
async fn get_project_versions(
    state: State<'_, AppState>,
    source: String,
    kind: String,
    project_id: String,
    mc_version: String,
    loader: String,
    offset: usize,
) -> Result<Vec<projects::ProjectVersion>, String> {
    projects::versions(&state.client, &source, &kind, &project_id, &mc_version, &loader, offset)
        .await
        .map_err(err)
}

#[tauri::command]
async fn get_changelog(
    state: State<'_, AppState>,
    source: String,
    project_id: String,
    version_id: String,
) -> Result<projects::Changelog, String> {
    projects::changelog(&state.client, &source, &project_id, &version_id).await.map_err(err)
}

/// Ustawia własną ikonę profilu z data URL (PNG/JPG/WebP, maks. 2 MB).
#[tauri::command]
fn set_instance_icon(id: String, data_url: String) -> Result<(), String> {
    use base64::Engine;
    let b64 = data_url.split_once(",").map(|x| x.1).ok_or("Niepoprawne dane ikony")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|e| e.to_string())?;
    instances::set_icon_bytes(&id, &bytes).map_err(err)
}

#[tauri::command]
fn clear_instance_icon(id: String) -> Result<(), String> {
    instances::clear_icon(&id).map_err(err)
}

// ---------- konto Microsoft ----------

#[tauri::command]
fn accounts_list() -> Vec<AccountView> {
    store::list()
}

#[tauri::command]
fn account_set_active(id: String) -> Result<(), String> {
    store::set_active(&id).map_err(err)
}

#[tauri::command]
fn account_remove(id: String) -> Result<(), String> {
    store::remove(&id).map_err(err)
}

/// Odświeża token i dane profilu (skin/peleryna) konta Microsoft.
#[tauri::command]
async fn account_refresh(state: State<'_, AppState>, id: String) -> Result<AccountView, String> {
    let cfg = config::load();
    let ms = MicrosoftAuth::new(state.client.clone(), &cfg.azure_client_id).map_err(err)?;
    Ok(ms.refresh_account(&id, false).await.map_err(err)?.1)
}

// ---------- biblioteka skinów ----------

#[tauri::command]
fn skin_library() -> Vec<skins::SkinItem> {
    skins::list()
}

#[tauri::command]
fn skin_add(name: String, model: String, data_url: String) -> Result<skins::SkinItem, String> {
    skins::add(&name, &model, &data_url).map_err(err)
}

#[tauri::command]
fn skin_add_path(path: String) -> Result<skins::SkinItem, String> {
    skins::add_from_path(&path).map_err(err)
}

#[tauri::command]
fn skin_update(id: String, name: String, model: String) -> Result<(), String> {
    skins::update(&id, &name, &model).map_err(err)
}

#[tauri::command]
fn skin_delete(id: String) -> Result<(), String> {
    skins::delete(&id).map_err(err)
}

/// Wysyła skina z biblioteki na konto Microsoft (API Mojang) i zwraca odświeżone konto.
#[tauri::command]
async fn skin_apply(state: State<'_, AppState>, account_id: String, skin_id: String) -> Result<AccountView, String> {
    let (png, model) = skins::read_png(&skin_id).map_err(err)?;
    let cfg = config::load();
    let ms = MicrosoftAuth::new(state.client.clone(), &cfg.azure_client_id).map_err(err)?;
    ms.upload_skin(&account_id, &model, png).await.map_err(err)
}

/// Logowanie przez stronę Microsoft w przeglądarce (lokalny callback na 127.0.0.1).
/// Otwiera przeglądarkę; wynik przychodzi eventem `ms-login`.
#[tauri::command]
async fn ms_begin_browser(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let cfg = config::load();
    let ms = MicrosoftAuth::new(state.client.clone(), &cfg.azure_client_id).map_err(err)?;
    let login = ms.prepare_browser_login().map_err(err)?;
    if !login.url.starts_with("https://login.microsoftonline.com/") {
        return Err("Nieprawidłowy adres logowania Microsoft".into());
    }
    let my_gen = state.ms_gen.fetch_add(1, Ordering::SeqCst) + 1;
    open_with_system(&login.url).map_err(err)?;

    let generation = state.ms_gen.clone();
    tauri::async_runtime::spawn(async move {
        let res = ms.complete_browser_login(login, generation.clone(), my_gen).await;
        if generation.load(Ordering::SeqCst) != my_gen {
            return; // anulowane lub zastąpione nową próbą
        }
        let ev = match res {
            Ok(s) => events::MsLogin { ok: true, username: Some(s.username), uuid: Some(s.uuid), error: None },
            Err(e) => events::MsLogin { ok: false, username: None, uuid: None, error: Some(err(e)) },
        };
        events::ms_login(&app, ev);
    });
    Ok(())
}

#[tauri::command]
fn ms_cancel(state: State<'_, AppState>) {
    state.ms_gen.fetch_add(1, Ordering::SeqCst);
}

/// Tekstura skina zalogowanego konta jako data URL (UI wycina z niej głowę).
#[tauri::command]
async fn ms_skin(state: State<'_, AppState>, url: Option<String>) -> Result<Option<String>, String> {
    let Some(url) = url else {
        return Ok(None);
    };
    Ok(auth::microsoft::skin_data_url(&state.client, &url).await.ok())
}

/// Skin gracza z oficjalnego API Mojang (UUID) z lokalnym cache; `None`, gdy niedostępny.
#[tauri::command]
async fn profile_skin(state: State<'_, AppState>, uuid: String, force: Option<bool>) -> Result<Option<history::SkinTex>, String> {
    history::skin_for(&state.client, &uuid, force.unwrap_or(false)).await.map_err(err)
}

/// Zapisana lokalnie historia nicków i skinów konta.
#[tauri::command]
fn profile_history(uuid: String) -> Result<history::History, String> {
    history::history(&uuid).map_err(err)
}

// ---------- tłumaczenia, dane, diagnostyka ----------

/// Pliki tłumaczeń z `custom/locales/` (`*.csv`, `*.json`).
#[tauri::command]
fn list_locales() -> Vec<locales::LocaleFile> {
    locales::list()
}

/// Dopisuje brakujące klucze wbudowanych języków do plików na dysku (bez nadpisywania edycji).
#[tauri::command]
fn sync_locales() {
    locales::sync();
}

fn safe_slug(s: &str, max: usize) -> Result<String, String> {
    let ok = !s.is_empty() && s.len() <= max && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok { Ok(s.to_string()) } else { Err("Niepoprawny identyfikator".into()) }
}

/// Zapisuje tłumaczenie do `custom/locales/<kod>.csv` (kolumny `key,value`).
#[tauri::command]
fn save_locale(code: String, content: String) -> Result<(), String> {
    let code = safe_slug(&code, 12)?;
    if content.len() > 2 * 1024 * 1024 || locales::parse_dict(&content).is_empty() {
        return Err("Niepoprawne tłumaczenie".into());
    }
    let dir = paths::locales_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::fsutil::write_atomic(&dir.join(format!("{code}.csv")), content).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
struct ThemeFile {
    id: String,
    json: String,
}

/// Własne motywy: `<dane>/themes/*.json`.
#[tauri::command]
fn list_themes() -> Vec<ThemeFile> {
    let dir = paths::themes_dir();
    let mut out = vec![];
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let Some(id) = p.file_stem().and_then(|s| s.to_str()).map(String::from) else { continue };
        if let Ok(json) = std::fs::read_to_string(&p) {
            if json.len() < 64 * 1024 && serde_json::from_str::<serde_json::Value>(&json).is_ok() {
                out.push(ThemeFile { id, json });
            }
        }
    }
    out
}

#[tauri::command]
fn save_theme(id: String, json: String) -> Result<(), String> {
    let id = safe_slug(&id, 48)?;
    let v: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    if !v.is_object() || json.len() > 64 * 1024 {
        return Err("Niepoprawny plik motywu".into());
    }
    let dir = paths::themes_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    crate::fsutil::write_atomic(&dir.join(format!("{id}.json")), serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_theme(id: String) -> Result<(), String> {
    let id = safe_slug(&id, 48)?;
    let _ = std::fs::remove_file(paths::themes_dir().join(format!("{id}.json")));
    Ok(())
}

/// Zapisuje wyeksportowany plik (motyw, szablon tłumaczenia) w `<dane>/exports/` i zwraca ścieżkę.
#[tauri::command]
fn write_export(filename: String, content: String) -> Result<String, String> {
    let name: String = filename.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' }).collect();
    if name.is_empty() || name.starts_with('.') || content.len() > 4 * 1024 * 1024 {
        return Err("Niepoprawna nazwa lub rozmiar pliku".into());
    }
    let dir = paths::exports_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let p = dir.join(name);
    crate::fsutil::write_atomic(&p, content).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().into_owned())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    authors: String,
    license: String,
    repository: String,
    tauri_version: String,
    instances_dir: String,
    runtime_dir: String,
    custom_dir: String,
    os: String,
    arch: String,
    data_dir: String,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        authors: env!("CARGO_PKG_AUTHORS").into(),
        license: env!("CARGO_PKG_LICENSE").into(),
        repository: env!("CARGO_PKG_REPOSITORY").into(),
        tauri_version: tauri::VERSION.into(),
        instances_dir: paths::instances_dir().to_string_lossy().into_owned(),
        runtime_dir: paths::runtime_dir().to_string_lossy().into_owned(),
        custom_dir: paths::custom_dir().to_string_lossy().into_owned(),
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        data_dir: paths::root().to_string_lossy().into_owned(),
    }
}

/// Otwiera katalog danych (lub jego podkatalog z białej listy).
#[tauri::command]
fn open_data_dir(sub: String) -> Result<(), String> {
    let dir = match sub.as_str() {
        "" => paths::root(),
        "exports" => paths::exports_dir(),
        "locales" => paths::locales_dir(),
        "custom" => paths::custom_dir(),
        "favorites" => paths::favorites_dir(),
        "themes" => paths::themes_dir(),
        "runtime" => paths::runtime_dir(),
        "instances" => paths::instances_dir(),
        "cache" => paths::cache_dir(),
        _ => return Err("Niedozwolony katalog".into()),
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open_with_system(&dir.to_string_lossy()).map_err(err)
}

fn dir_size(p: &std::path::Path) -> u64 {
    std::fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            _ => 0,
        })
        .sum()
}

/// Czyści cache: manifest wersji i pliki tymczasowe (pobrane paczki, instalatory). Zwraca zwolnione bajty.
#[tauri::command]
fn clear_cache(state: State<'_, AppState>) -> Result<u64, String> {
    if state.busy.load(Ordering::SeqCst) {
        return Err("Trwa instalacja lub gra – spróbuj później".into());
    }
    let tmp = paths::tmp_dir();
    let manifest = paths::manifest_cache();
    let freed = dir_size(&tmp) + std::fs::metadata(&manifest).map(|m| m.len()).unwrap_or(0);
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::remove_file(&manifest);
    Ok(freed)
}

/// Eksport logów do `<dane>/exports/octopus-logs-<czas>.zip`; zwraca ścieżkę pliku.
#[tauri::command]
fn export_logs(lines: Vec<String>) -> Result<String, String> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    let run = || -> anyhow::Result<String> {
        let dir = paths::exports_dir();
        std::fs::create_dir_all(&dir)?;
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
        let path = dir.join(format!("octopus-logs-{ts}.zip"));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path)?);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        zip.start_file("launcher-console.log", opts)?;
        zip.write_all(redact::redact(&lines.join("
")).text.as_bytes())?;

        let info = app_info();
        zip.start_file("system.txt", opts)?;
        let sys = format!("Octopus Launcher {}\nOS: {} ({})\nDane: {}\n", info.version, info.os, info.arch, info.data_dir);
        zip.write_all(redact::redact(&sys).text.as_bytes())?;
        for j in java::detect() {
            zip.write_all(redact::redact(&format!("Java {} ({}) – {}\n", j.major, j.version, j.path)).text.as_bytes())?;
        }

        // Ustawienia bez sekretów.
        let mut st = serde_json::to_value(config::load())?;
        for k in ["curseforgeKey", "azureClientId"] {
            st[k] = serde_json::Value::String(if st[k].as_str().is_some_and(|s| !s.is_empty()) { "***".into() } else { String::new() });
        }
        zip.start_file("settings.json", opts)?;
        zip.write_all(redact::redact(&serde_json::to_string_pretty(&st)?).text.as_bytes())?;

        for inst in instances::list() {
            let d = instances::dir(&inst.id)?;
            let latest = d.join("logs").join("latest.log");
            if let Ok(bytes) = std::fs::read(&latest) {
                zip.start_file(format!("instances/{}/latest.log", inst.id), opts)?;
                zip.write_all(redact::redact(&String::from_utf8_lossy(&bytes)).text.as_bytes())?;
            }
        }
        zip.finish()?;
        Ok(path.to_string_lossy().into_owned())
    };
    run().map_err(err)
}

// ---------- gra ----------

/// Zwalnia flagę `busy`, jeśli zadanie startu gry zostanie przerwane paniką (inaczej zostałaby zajęta na stałe).
struct BusyGuard {
    flag: Arc<AtomicBool>,
    armed: bool,
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        if self.armed {
            self.flag.store(false, Ordering::SeqCst);
        }
    }
}

#[tauri::command]
async fn play(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
    instance_id: String,
    quick: Option<launch::QuickPlay>,
) -> Result<(), String> {
    let st = state.inner().clone();
    if st
        .busy
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Trwa instalacja lub gra jest już uruchomiona".into());
    }
    let mut guard = BusyGuard { flag: st.busy.clone(), armed: true };
    match play_inner(&app, &st, settings, &instance_id, quick.as_ref()).await {
        Ok(()) => {
            guard.armed = false; // flagę zwolni wątek-strażnik po zakończeniu gry
            Ok(())
        }
        Err(e) => {
            guard.armed = false;
            st.busy.store(false, Ordering::SeqCst);
            let msg = err(e);
            log(&app, "error", &msg);
            Err(msg)
        }
    }
}

async fn play_inner(app: &AppHandle, st: &AppState, settings: Settings, instance_id: &str, quick: Option<&launch::QuickPlay>) -> anyhow::Result<()> {
    validate_settings(&settings)?;
    config::save(&settings)?;
    let inst = instances::get(instance_id)?;
    validate_instance(&inst)?;
    let game_dir = instances::dir(&inst.id)?;
    if settings.global_game.apply_on_launch {
        match game_options::apply_to_instance(&inst.id, &settings.global_game) {
            Ok(n) if n > 0 => log(app, "launcher", format!("Zastosowano globalne ustawienia gry ({n} kluczy w options.txt)")),
            Ok(_) => {}
            Err(e) => log(app, "launcher", format!("Nie udało się zastosować globalnych ustawień gry: {e:#}")),
        }
    }

    let acc = store::active().ok_or_else(|| anyhow!("Brak aktywnego konta – dodaj konto w zakładce Konta i Skiny"))?;
    if acc.kind != "microsoft" {
        bail!("Do uruchomienia gry wymagane jest konto Microsoft z licencją Minecrafta Java Edition");
    }
    log(app, "launcher", "Logowanie Microsoft…");
    let provider: Box<dyn AuthProvider> =
        Box::new(MicrosoftAuth::new(st.client.clone(), &settings.azure_client_id)?.for_account(&acc.id));
    let session = provider.login().await?;
    if session.from_cache {
        log(app, "launcher", "Nie udało się odświeżyć logowania Microsoft – używam zapisanej w pamięci sesji (ważnej do 24 h). Gra uruchomi się, ale funkcje online mogą nie działać.");
    }
    log(
        app,
        "launcher",
        format!("Gracz: {} ({}) · profil „{}”", session.username, session.uuid, inst.name),
    );

    let entry = versions::fetch(&st.client)
        .await?
        .into_iter()
        .find(|v| v.id == inst.mc_version)
        .ok_or_else(|| anyhow!("Nieznana wersja: {}", inst.mc_version))?;

    let manual = inst
        .java_path
        .clone()
        .filter(|p| !p.trim().is_empty())
        .or_else(|| settings.java_path.clone());
    let meta = installer::install(
        app,
        &st.client,
        &entry,
        &inst.loader,
        inst.loader_version.as_deref(),
        &game_dir,
        manual.as_deref(),
    )
    .await?;

    let required = meta.java_version.as_ref().map_or(8, |j| j.major_version);
    let (java, warnings) = java::resolve_auto(app, &st.client, manual.as_deref(), required).await?;
    for w in &warnings {
        log(app, "launcher", format!("⚠ {w}"));
    }
    log(
        app,
        "launcher",
        format!("Java {} ({}) – wymagana: {required}", java.major, java.path),
    );

    let cmd = launch::build(&launch::Params {
        meta: &meta,
        mc_version: &inst.mc_version,
        quick,
        session: &session,
        java: &java.path,
        ram_gb: inst.ram_gb.unwrap_or(settings.ram_gb).max(1),
        ram_min_gb: inst.ram_min_gb.unwrap_or(settings.ram_min_gb),
        width: inst.window_width.unwrap_or(settings.window_width),
        height: inst.window_height.unwrap_or(settings.window_height),
        fullscreen: inst.fullscreen.unwrap_or(settings.fullscreen),
        extra_jvm: inst.jvm_args.as_deref().unwrap_or(&settings.jvm_args),
        game_dir: &game_dir,
    })
    .context("budowa polecenia startowego")?;
    launch::spawn(app, cmd, st.child.clone(), st.busy.clone(), inst.id.clone(), inst.mc_version.clone())?;
    log(app, "launcher", format!("Uruchomiono Minecrafta {}", meta.id));
    Ok(())
}

/// Eksport wybranych paczek do pliku `.0cto` (Beta) w `<dane>/exports/`.
#[tauri::command]
async fn export_0cto(instance_ids: Vec<String>, items: Option<Vec<String>>) -> Result<octo_pack::ExportResult, String> {
    if !config::load().experimental_octo_export {
        return Err("Eksport .0cto jest wyłączony w ustawieniach (Eksperymentalne).".into());
    }
    tauri::async_runtime::spawn_blocking(move || octo_pack::export(&instance_ids, items))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Pobiera paczkę serwerową wersji projektu (CurseForge / Modrinth / FTB) do `<dane>/exports/server-packs/`.
#[tauri::command]
async fn download_server_pack(app: AppHandle, state: State<'_, AppState>, source: String, project_id: String, version_id: String) -> Result<server_pack::ServerPackResult, String> {
    server_pack::download(&app, &state.client, &source, &project_id, &version_id).await.map_err(err)
}

/// Plan eksportu `.0cto`: elementy instancji z szacowanym rozmiarem (tylko lista dozwolonych).
#[tauri::command]
async fn plan_0cto(instance_ids: Vec<String>) -> Result<Vec<octo_pack::ExportItem>, String> {
    tauri::async_runtime::spawn_blocking(move || octo_pack::plan(&instance_ids))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Podgląd archiwum `.zip` / `.0cto` bez rozpakowywania (lista wpisów, manifest, ostrzeżenia bezpieczeństwa).
#[tauri::command]
async fn inspect_archive(path: String) -> Result<archive::ArchiveReport, String> {
    tauri::async_runtime::spawn_blocking(move || archive::inspect(std::path::Path::new(&path)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Pliki `.0cto` z katalogu eksportów (do szybkiego wyboru w podglądzie).
#[tauri::command]
fn list_exports() -> Vec<archive::ExportFile> {
    archive::list_exports()
}

/// Metryki działającej gry (CPU / RAM / czas sesji) dla panelu obciążenia i nakładki.
#[tauri::command]
fn game_metrics() -> metrics::GameMetrics {
    metrics::sample()
}

#[tauri::command]
async fn diagnose_instance(instance_id: String) -> Result<log_analyzer::Analysis, String> {
    tauri::async_runtime::spawn_blocking(move || log_analyzer::analyze_instance(&instance_id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Krótki, zanonimizowany prompt do wklejenia w dowolny czat AI (nic nie jest wysyłane z launchera).
#[tauri::command]
async fn analyze_log(content: String, filename: String, instance_id: Option<String>) -> Result<Vec<log_analyzer::DiagnosticIssue>, String> {
    if content.len() > 16 * 1024 * 1024 {
        return Err("Log jest zbyt duży do analizy".into());
    }
    tauri::async_runtime::spawn_blocking(move || log_analyzer::analyze_text(&content, &filename, instance_id.as_deref()))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn build_ai_prompt(instance_id: String, settings: Settings) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let inst = instances::get(&instance_id)?;
        let analysis = log_analyzer::analyze_instance(&instance_id)?;
        let ram = inst.ram_gb.unwrap_or(settings.ram_gb);
        Ok::<_, anyhow::Error>(log_analyzer::build_ai_prompt(&inst, &analysis, ram))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(err)
}

#[tauri::command]
async fn analyze_hardware() -> Result<hardware::Analysis, String> {
    tauri::async_runtime::spawn_blocking(hardware::analyze).await.map_err(|e| e.to_string())
}

/// Adres `issues/new` z wypełnionym tytułem i zanonimizowanym podsumowaniem diagnostycznym profilu.
/// `log_url` (opcjonalny) to wcześniej, za zgodą użytkownika, udostępniony log na mclo.gs.
#[tauri::command]
async fn build_issue_url(instance_id: String, settings: Settings, log_url: Option<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let inst = instances::get(&instance_id)?;
        let analysis = log_analyzer::analyze_instance(&instance_id)?;
        let ram = inst.ram_gb.unwrap_or(settings.ram_gb);
        let summary = log_analyzer::build_ai_prompt(&inst, &analysis, ram);
        let os = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
        let title = analysis.issues.first().map(|i| format!("[{}] {}", inst.mc_version, i.title)).unwrap_or_else(|| format!("[{}] Problem z uruchomieniem gry", inst.mc_version));
        let body = report::compose_body(env!("CARGO_PKG_VERSION"), &os, &summary, log_url.as_deref());
        report::issue_url(&log_analyzer::sanitize(&title), &body)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(err)
}

#[tauri::command]
async fn find_mod_repair(
    state: State<'_, AppState>,
    instance_id: String,
    mod_id: String,
    required: Option<String>,
    kind: String,
) -> Result<mod_repair::RepairPlan, String> {
    mod_repair::find(&state.client, &instance_id, &mod_id, required.as_deref(), &kind).await.map_err(err)
}

#[tauri::command]
async fn apply_mod_repair(
    state: State<'_, AppState>,
    instance_id: String,
    candidate: mod_repair::RepairCandidate,
) -> Result<mod_repair::RepairResult, String> {
    if state.busy.load(Ordering::SeqCst) {
        return Err("Trwa instalacja lub gra jest uruchomiona – spróbuj ponownie po jej zakończeniu".into());
    }
    mod_repair::apply(&state.client, &instance_id, candidate).await.map_err(err)
}

#[tauri::command]
fn ram_advice(instance_id: String) -> Result<ram_advice::RamAdvice, String> {
    let inst = instances::get(&instance_id).map_err(err)?;
    Ok(ram_advice::for_instance(&inst, system_memory_gb()))
}

#[tauri::command]
async fn apply_global_game(settings: Settings, instance_id: Option<String>) -> Result<usize, String> {
    let g = settings.global_game.clone();
    tauri::async_runtime::spawn_blocking(move || match instance_id {
        Some(id) => game_options::apply_to_instance(&id, &g),
        None => game_options::apply_to_all(&g),
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(err)
}

/// Czy launcher jest zajęty (instalacja lub działająca gra) – do uzgadniania stanu przycisków w UI.
#[tauri::command]
fn is_busy(state: State<'_, AppState>) -> bool {
    state.busy.load(Ordering::SeqCst)
}

/// Serwery (`servers.dat`) i ostatnie światy (`saves/`) instancji dla ekranu głównego.
#[tauri::command]
async fn dashboard_extras(instance_id: String) -> Result<dashboard::Extras, String> {
    tauri::async_runtime::spawn_blocking(move || dashboard::extras(&instance_id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Liczba modów, zajętość i wolne miejsce na dysku instancji.
#[tauri::command]
async fn dashboard_stats() -> Result<dashboard::Stats, String> {
    tauri::async_runtime::spawn_blocking(dashboard::stats).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn stop_game(state: State<'_, AppState>) -> Result<(), String> {
    if let Some(c) = state.child.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        c.kill().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    paths::migrate(); // stary, rozproszony układ katalogów → instances/ runtime/ custom/ cache/
    locales::sync(); // custom/locales/*.csv: brakujące pliki i klucze (bez nadpisywania edycji)
    let client = net::build_client();

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState {
            client,
            busy: Arc::new(AtomicBool::new(false)),
            child: Arc::new(Mutex::new(None)),
            ms_gen: Arc::new(AtomicU64::new(0)),
        })
        .invoke_handler(tauri::generate_handler![
            get_versions,
            load_settings,
            save_settings,
            system_memory_gb,
            open_url,
            open_instance_dir,
            detect_java,
            install_java,
            install_java_bundle,
            remove_java,
            list_instances,
            duplicate_instance,
            create_instance,
            update_instance,
            delete_instance,
            list_content,
            toggle_content,
            remove_content,
            search_content,
            install_content,
            install_modpack,
            install_modpack_zip,
            missing_files,
            cf_builtin,
            check_launcher_update,
            list_launcher_releases,
            intro_enforced,
            install_launcher_update,
            app_restart,
            get_roadmap,
            is_notr_build,
            octohub_search,
            instance_groups,
            set_instances_dir,
            factory_reset,
            instance_groups_set,
            feed_seen,
            feed_mark_seen,
            list_screenshots,
            delete_screenshot,
            rename_screenshot,
            copy_screenshot_to_clipboard,
            reveal_in_file_manager,
            list_instance_logs,
            read_instance_log,
            preview_log_share,
            upload_log_to_mclogs,
            fav_packs_list,
            fav_pack_save,
            fav_pack_remove,
            fav_pack_preview,
            fav_pack_apply,
            fav_pack_create_instance,
            check_mod_updates,
            apply_mod_updates,
            favorites_list,
            favorite_add_file,
            favorite_add_project,
            favorite_update,
            favorite_remove,
            favorites_apply,
            missing_from_modrinth,
            missing_from_curseforge,
            set_instance_icon,
            clear_instance_icon,
            get_project,
            get_project_versions,
            get_changelog,
            accounts_list,
            account_set_active,
            account_remove,
            account_refresh,
            skin_library,
            skin_add,
            skin_add_path,
            skin_update,
            skin_delete,
            skin_apply,
            ms_begin_browser,
            ms_cancel,
            ms_skin,
            profile_skin,
            profile_history,
            list_locales,
            sync_locales,
            save_locale,
            list_themes,
            save_theme,
            delete_theme,
            write_export,
            app_info,
            open_data_dir,
            clear_cache,
            export_logs,
            play,
            stop_game,
            export_0cto,
            plan_0cto,
            inspect_archive,
            list_exports,
            download_server_pack,
            is_busy,
            game_metrics,
            diagnose_instance,
            analyze_log,
            build_ai_prompt,
            build_issue_url,
            analyze_hardware,
            find_mod_repair,
            apply_mod_repair,
            ram_advice,
            apply_global_game,
            dashboard_extras,
            dashboard_stats
        ])
        .setup(|app| {
            paths::set_instances_override(&config::load().instances_dir);
            // Linux/Wayland: ikona i plik .desktop (StartupWMClass = identyfikator okna Tauri)
            desktop::install_desktop_entry(&app.config().identifier);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("błąd uruchamiania aplikacji Tauri");
}

#[cfg(test)]
mod busy_tests {
    use super::*;

    #[test]
    fn guard_releases_flag_on_unwind_but_not_when_disarmed() {
        let flag = Arc::new(AtomicBool::new(true));
        let f2 = flag.clone();
        let r = std::panic::catch_unwind(move || {
            let _g = BusyGuard { flag: f2, armed: true };
            panic!("test");
        });
        assert!(r.is_err());
        assert!(!flag.load(Ordering::SeqCst));
        flag.store(true, Ordering::SeqCst);
        drop(BusyGuard { flag: flag.clone(), armed: false });
        assert!(flag.load(Ordering::SeqCst));
    }
}
