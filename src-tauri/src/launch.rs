//! Budowa linii poleceń gry i uruchomienie procesu z przekazywaniem logów do UI.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use tauri::AppHandle;

use crate::auth::Session;
use crate::events;
use crate::meta::{rules_allow, Arg, ArgValue, VersionMeta};
use crate::paths;

pub struct Params<'a> {
    pub meta: &'a VersionMeta,
    pub session: &'a Session,
    pub java: &'a str,
    pub ram_gb: u32,
    pub ram_min_gb: u32,
    /// Rozdzielczość okna (0 = domyślna) i pełny ekran.
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub extra_jvm: &'a str,
    pub game_dir: &'a std::path::Path,
}

fn subst(s: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = s.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("${{{k}}}"), v);
    }
    out
}

fn flatten(args: &[Arg]) -> Vec<String> {
    let mut out = Vec::new();
    for a in args {
        match a {
            Arg::Plain(s) => out.push(s.clone()),
            Arg::Conditional { rules, value } if rules_allow(rules) => match value {
                ArgValue::One(s) => out.push(s.clone()),
                ArgValue::Many(v) => out.extend(v.iter().cloned()),
            },
            _ => {}
        }
    }
    out
}

pub fn build(p: &Params) -> Result<Command> {
    let meta = p.meta;
    let sep = if cfg!(windows) { ";" } else { ":" };

    let mut cp: Vec<String> = meta
        .active_libraries()
        .iter()
        .filter(|l| l.on_classpath)
        .map(|l| paths::libraries_dir().join(&l.rel_path).to_string_lossy().into_owned())
        .collect();
    cp.push(
        paths::version_dir(&meta.id)
            .join(format!("{}.jar", meta.id))
            .to_string_lossy()
            .into_owned(),
    );

    let assets_dir = paths::assets_dir();
    let game_dir = p.game_dir.to_path_buf();
    std::fs::create_dir_all(&game_dir)?;
    let s = |p: PathBuf| p.to_string_lossy().into_owned();

    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", p.session.username.clone());
    vars.insert("auth_uuid", p.session.uuid.clone());
    vars.insert("auth_access_token", p.session.access_token.clone());
    vars.insert("auth_session", p.session.access_token.clone());
    vars.insert("user_type", p.session.user_type.clone());
    vars.insert("user_properties", "{}".into());
    vars.insert("clientid", "0".into());
    vars.insert("auth_xuid", "0".into());
    vars.insert("version_name", meta.id.clone());
    vars.insert("version_type", meta.kind.clone());
    vars.insert("game_directory", s(game_dir.clone()));
    vars.insert("assets_root", s(assets_dir.clone()));
    vars.insert("game_assets", s(assets_dir.join("virtual").join("legacy")));
    vars.insert("assets_index_name", meta.asset_index.id.clone());
    vars.insert("natives_directory", s(paths::natives_dir(&meta.id)));
    vars.insert("library_directory", s(paths::libraries_dir()));
    vars.insert("classpath_separator", sep.into());
    vars.insert("classpath", cp.join(sep));
    vars.insert("launcher_name", "mc-launcher".into());
    vars.insert("launcher_version", env!("CARGO_PKG_VERSION").into());

    // Argumenty JVM
    let mut jvm: Vec<String> = vec![
        format!("-Xms{}M", p.ram_min_gb.clamp(1, p.ram_gb.max(1)) * 1024),
        format!("-Xmx{}G", p.ram_gb),
        "-XX:+UnlockExperimentalVMOptions".into(),
        "-XX:+UseG1GC".into(),
        "-XX:G1NewSizePercent=20".into(),
        "-XX:G1ReservePercent=20".into(),
        "-XX:MaxGCPauseMillis=50".into(),
        "-XX:G1HeapRegionSize=32M".into(),
    ];
    jvm.extend(p.extra_jvm.split_whitespace().map(String::from));
    match &meta.arguments {
        Some(a) => jvm.extend(flatten(&a.jvm)),
        None => jvm.extend([
            "-Djava.library.path=${natives_directory}".to_string(),
            "-Dminecraft.launcher.brand=${launcher_name}".to_string(),
            "-Dminecraft.launcher.version=${launcher_version}".to_string(),
            "-cp".to_string(),
            "${classpath}".to_string(),
        ]),
    }
    if let Some(lc) = meta.logging.as_ref().and_then(|l| l.client.as_ref()) {
        let path = s(paths::assets_dir().join("log_configs").join(&lc.file.id));
        jvm.push(lc.argument.replace("${path}", &path));
    }

    // Argumenty gry
    let game: Vec<String> = match (&meta.arguments, &meta.minecraft_arguments) {
        (Some(a), _) => flatten(&a.game),
        (None, Some(old)) => old.split_whitespace().map(String::from).collect(),
        _ => anyhow::bail!("Brak argumentów gry w JSON-ie wersji"),
    };

    let mut extra_game: Vec<String> = Vec::new();
    if p.fullscreen {
        extra_game.push("--fullscreen".into());
    } else if p.width >= 320 && p.height >= 240 {
        extra_game.extend(["--width".into(), p.width.to_string(), "--height".into(), p.height.to_string()]);
    }
    let mut cmd = Command::new(p.java);
    cmd.args(jvm.iter().map(|a| subst(a, &vars)))
        .arg(&meta.main_class)
        .args(game.iter().map(|a| subst(a, &vars)))
        .args(extra_game)
        .current_dir(&game_dir);
    Ok(cmd)
}

fn pump<R: Read + Send + 'static>(app: AppHandle, r: R, source: &'static str, mode: Arc<AtomicU8>) {
    std::thread::spawn(move || {
        for line in BufReader::new(r).split(b'\n').map_while(|l| l.ok()) {
            let text = String::from_utf8_lossy(&line).trim_end_matches('\r').to_string();
            crate::window_title::track_line(&mode, &text);
            events::log(&app, source, text);
        }
    });
}

/// Startuje proces gry; wątki przekazują stdout/stderr do UI, a wątek-strażnik
/// wysyła `game-exit` i zwalnia flagę `busy`.
pub fn spawn(
    app: &AppHandle,
    mut cmd: Command,
    slot: Arc<Mutex<Option<Child>>>,
    busy: Arc<AtomicBool>,
    instance_id: String,
    mc_version: String,
) -> Result<()> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().context("nie udało się uruchomić Javy")?;
    let mode = Arc::new(AtomicU8::new(crate::window_title::MODE_UNKNOWN));
    let stop_title = Arc::new(AtomicBool::new(false));
    if let Some(out) = child.stdout.take() {
        pump(app.clone(), out, "game", mode.clone());
    }
    if let Some(err) = child.stderr.take() {
        pump(app.clone(), err, "game", mode.clone());
    }
    crate::window_title::start(child.id(), mc_version, mode, stop_title.clone());
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);

    let app = app.clone();
    let started = std::time::Instant::now();
    std::thread::spawn(move || {
        let code = loop {
            std::thread::sleep(Duration::from_millis(250));
            let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
            match guard.as_mut() {
                Some(c) => match c.try_wait() {
                    Ok(Some(st)) => {
                        *guard = None;
                        break st.code();
                    }
                    Ok(None) => {}
                    Err(_) => {
                        *guard = None;
                        break None;
                    }
                },
                None => break None,
            }
        };
        stop_title.store(true, Ordering::Relaxed);
        let _ = crate::instances::add_playtime(&instance_id, started.elapsed().as_secs());
        busy.store(false, Ordering::SeqCst);
        events::game_exit(&app, code);
    });
    Ok(())
}
