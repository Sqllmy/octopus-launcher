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

/// Żądanie szybkiego wejścia do gry: `kind` = "server" (adres `host[:port]`) albo "world" (nazwa katalogu w `saves/`).
#[derive(serde::Deserialize, Clone, Debug)]
pub struct QuickPlay {
    pub kind: String,
    pub value: String,
}

/// Czy wersja MC obsługuje natywny Quick Play (`--quickPlay*`): 1.20+ oraz snapshoty od 23w14a;
/// nowe numery roczne (np. 26.1) też.
pub fn supports_quick_play(mc: &str) -> bool {
    if let Some((yy, rest)) = mc.split_once('w') {
        // snapshot RRwTTx
        let (Ok(y), Ok(w)) = (yy.parse::<u32>(), rest.chars().take(2).collect::<String>().parse::<u32>()) else { return false };
        return (y, w) >= (23, 14);
    }
    let mut it = mc.split(['.', '-']).map(|p| p.parse::<u32>().ok());
    match (it.next().flatten(), it.next().flatten()) {
        (Some(1), Some(minor)) => minor >= 20,
        (Some(major), _) => major > 1,
        _ => false,
    }
}

/// Rozdziela `host[:port]` (także `[IPv6]:port`) i sprawdza znaki; odrzuca adresy zaczynające się od `-`.
pub(crate) fn parse_server_address(addr: &str) -> Result<(String, Option<u16>)> {
    let a = addr.trim();
    if a.is_empty() || a.len() > 260 || a.starts_with('-') || a.chars().any(|c| c.is_control() || c.is_whitespace()) {
        anyhow::bail!("Niepoprawny adres serwera");
    }
    let (host, port) = if let Some(rest) = a.strip_prefix('[') {
        let (h, tail) = rest.split_once(']').ok_or_else(|| anyhow::anyhow!("Niepoprawny adres serwera"))?;
        (format!("[{h}]"), tail.strip_prefix(':'))
    } else if a.matches(':').count() == 1 {
        let (h, p) = a.split_once(':').unwrap_or((a, ""));
        (h.to_string(), Some(p))
    } else {
        (a.to_string(), None)
    };
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '[' | ']')) {
        anyhow::bail!("Niepoprawny adres serwera");
    }
    let port = match port {
        Some(p) if !p.is_empty() => Some(p.parse::<u16>().ok().filter(|p| *p > 0).ok_or_else(|| anyhow::anyhow!("Niepoprawny port serwera"))?),
        _ => None,
    };
    Ok((host, port))
}

/// Argumenty gry dla szybkiego wejścia. Świat singleplayer wymaga MC 1.20+ i istniejącego katalogu w `saves/`.
pub fn quick_args(mc: &str, q: &QuickPlay, game_dir: &std::path::Path) -> Result<Vec<String>> {
    let modern = supports_quick_play(mc);
    match q.kind.as_str() {
        "server" => {
            let (host, port) = parse_server_address(&q.value)?;
            if modern {
                let addr = port.map_or(host.clone(), |p| format!("{host}:{p}"));
                Ok(vec!["--quickPlayMultiplayer".into(), addr])
            } else {
                Ok(vec!["--server".into(), host, "--port".into(), port.unwrap_or(25565).to_string()])
            }
        }
        "world" => {
            if !modern {
                anyhow::bail!("Bezpośrednie wejście na świat wymaga Minecrafta 1.20 lub nowszego");
            }
            let n = q.value.as_str();
            if n.is_empty() || n == "." || n == ".." || n.len() > 255 || n.chars().any(|c| c.is_control() || matches!(c, '/' | '\\')) {
                anyhow::bail!("Niepoprawna nazwa świata");
            }
            if !game_dir.join("saves").join(n).join("level.dat").is_file() {
                anyhow::bail!("Nie znaleziono świata „{n}”");
            }
            Ok(vec!["--quickPlaySingleplayer".into(), n.to_string()])
        }
        k => anyhow::bail!("Nieznany typ szybkiego wejścia: {k}"),
    }
}

pub struct Params<'a> {
    pub meta: &'a VersionMeta,
    /// Wersja Minecrafta instancji (np. "1.20.1") – decyduje o składni quick play.
    pub mc_version: &'a str,
    pub quick: Option<&'a QuickPlay>,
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
    if let Some(q) = p.quick {
        extra_game.extend(quick_args(p.mc_version, q, &game_dir)?);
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
    crate::metrics::set_game_pid(child.id());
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
        crate::metrics::clear_game_pid();
        let _ = crate::instances::add_playtime(&instance_id, started.elapsed().as_secs());
        busy.store(false, Ordering::SeqCst);
        events::game_exit(&app, code);
    });
    Ok(())
}

#[cfg(test)]
mod quick_tests {
    use super::*;

    #[test]
    fn version_support() {
        for v in ["1.20", "1.20.1", "1.21.4", "26.1", "23w14a", "24w05b"] {
            assert!(supports_quick_play(v), "{v}");
        }
        for v in ["1.19.4", "1.12.2", "1.7.10", "23w13a", "b1.7.3", ""] {
            assert!(!supports_quick_play(v), "{v}");
        }
    }

    #[test]
    fn server_args_by_version() {
        let q = QuickPlay { kind: "server".into(), value: "mc.example.com:25570".into() };
        let d = std::path::Path::new("/nonexistent");
        assert_eq!(quick_args("1.20.1", &q, d).unwrap(), ["--quickPlayMultiplayer", "mc.example.com:25570"]);
        assert_eq!(quick_args("1.19.2", &q, d).unwrap(), ["--server", "mc.example.com", "--port", "25570"]);
        let bare = QuickPlay { kind: "server".into(), value: "play.example.org".into() };
        assert_eq!(quick_args("1.12.2", &bare, d).unwrap(), ["--server", "play.example.org", "--port", "25565"]);
        assert_eq!(quick_args("1.21", &bare, d).unwrap(), ["--quickPlayMultiplayer", "play.example.org"]);
    }

    #[test]
    fn rejects_bad_input() {
        let d = std::path::Path::new("/nonexistent");
        for bad in ["-evil", "a b", "", "host:0", "host:99999", "ho$t"] {
            let q = QuickPlay { kind: "server".into(), value: bad.into() };
            assert!(quick_args("1.20.1", &q, d).is_err(), "{bad}");
        }
        let w = QuickPlay { kind: "world".into(), value: "../x".into() };
        assert!(quick_args("1.20.1", &w, d).is_err());
        let w = QuickPlay { kind: "world".into(), value: "Swiat".into() };
        assert!(quick_args("1.19.2", &w, d).is_err()); // starsza wersja
        assert!(quick_args("1.20.1", &w, d).is_err()); // brak katalogu
    }

    #[test]
    fn world_ok_when_level_dat_exists() {
        let d = std::env::temp_dir().join(format!("octo-qp-{}", std::process::id()));
        std::fs::create_dir_all(d.join("saves/Swiat")).unwrap();
        std::fs::write(d.join("saves/Swiat/level.dat"), b"x").unwrap();
        let w = QuickPlay { kind: "world".into(), value: "Swiat".into() };
        assert_eq!(quick_args("1.20.4", &w, &d).unwrap(), ["--quickPlaySingleplayer", "Swiat"]);
        let _ = std::fs::remove_dir_all(d);
    }
}
