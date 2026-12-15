//! Tytuł okna gry: `Octopus Launcher - <tryb> - <wersja>` (bez ingerencji w pliki Minecrafta).
//!
//! Wątek pomocniczy co chwilę znajduje okno procesu gry po PID i ustawia jego tytuł, jeśli gra
//! go nadpisała. Tryb (jeden gracz / wiele graczy) wynika z linii logów gry. Wszystko jest
//! „best effort”: brak okna, brak wsparcia platformy czy błąd systemu nigdy nie przerywa gry.
//! Obsługa: Windows (WinAPI) i Linux/X11 (także przez XWayland); macOS i natywny Wayland nie
//! pozwalają zmieniać tytułu cudzego okna, więc tam moduł nic nie robi.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const MODE_UNKNOWN: u8 = 0;
pub const MODE_SINGLE: u8 = 1;
pub const MODE_MULTI: u8 = 2;

/// Aktualizuje tryb na podstawie linii logu gry.
pub fn track_line(mode: &AtomicU8, line: &str) {
    if line.contains("Starting integrated minecraft server") {
        mode.store(MODE_SINGLE, Ordering::Relaxed);
    } else if line.contains("Connecting to ") && line.contains(", ") && !line.contains("integrated") {
        mode.store(MODE_MULTI, Ordering::Relaxed);
    } else if line.contains("Stopping server") || line.contains("Stopping singleplayer server") || line.contains("Disconnected from server") {
        mode.store(MODE_UNKNOWN, Ordering::Relaxed);
    }
}

/// Wynikowy tytuł; bez znanego trybu: `Octopus Launcher - <wersja>`.
pub fn title_for(version: &str, mode: u8) -> String {
    match mode {
        MODE_SINGLE => format!("Octopus Launcher - Singleplayer - {version}"),
        MODE_MULTI => format!("Octopus Launcher - Multiplayer - {version}"),
        _ => format!("Octopus Launcher - {version}"),
    }
}

enum Applied {
    Done,
    NotFound,
    Unsupported,
}

/// Uruchamia wątek utrzymujący tytuł okna procesu `pid`, dopóki `stop` nie zostanie ustawione.
pub fn start(pid: u32, version: String, mode: Arc<AtomicU8>, stop: Arc<AtomicBool>) {
    let _ = std::thread::Builder::new().name("window-title".into()).spawn(move || {
        let began = Instant::now();
        let mut platform = platform::Platform::default();
        let mut found = false;
        while !stop.load(Ordering::Relaxed) {
            let title = title_for(&version, mode.load(Ordering::Relaxed));
            // błąd lub panika w warstwie systemowej nie może wpłynąć na grę
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| platform.apply(pid, &title)));
            match r {
                Ok(Applied::Done) => found = true,
                Ok(Applied::NotFound) => {}
                Ok(Applied::Unsupported) | Err(_) => return,
            }
            // szybciej na starcie (okno jeszcze nie istnieje), potem spokojnie
            let wait = if !found && began.elapsed() < Duration::from_secs(120) { 400 } else { 1000 };
            std::thread::sleep(Duration::from_millis(wait));
        }
    });
}

#[cfg(windows)]
mod platform {
    use super::Applied;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, SetWindowTextW, GW_OWNER};

    #[derive(Default)]
    pub struct Platform;

    struct Ctx {
        pid: u32,
        title: Vec<u16>,
        found: bool,
    }

    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut Ctx);
        let mut owner_pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut owner_pid);
        if owner_pid != ctx.pid || IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() {
            return 1;
        }
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 {
            return 1; // okna bez tytułu (pomocnicze) pomijamy
        }
        ctx.found = true;
        let want = &ctx.title[..ctx.title.len() - 1];
        if &buf[..n as usize] != want {
            SetWindowTextW(hwnd, ctx.title.as_ptr());
        }
        1
    }

    impl Platform {
        pub fn apply(&mut self, pid: u32, title: &str) -> Applied {
            let mut ctx = Ctx { pid, title: title.encode_utf16().chain(std::iter::once(0)).collect(), found: false };
            unsafe {
                EnumWindows(Some(each), &mut ctx as *mut Ctx as LPARAM);
            }
            if ctx.found { Applied::Done } else { Applied::NotFound }
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::Applied;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    #[derive(Default)]
    pub struct Platform {
        conn: Option<(RustConnection, usize, [u32; 4])>,
        fails: u32,
    }

    impl Platform {
        fn connect(&mut self) -> bool {
            if self.conn.is_some() {
                return true;
            }
            let Ok((conn, screen)) = RustConnection::connect(None) else { return false };
            let atoms = (|| -> Option<[u32; 4]> {
                let a = |n: &[u8]| conn.intern_atom(false, n).ok()?.reply().ok().map(|r| r.atom);
                Some([a(b"_NET_CLIENT_LIST")?, a(b"_NET_WM_PID")?, a(b"_NET_WM_NAME")?, a(b"UTF8_STRING")?])
            })();
            match atoms {
                Some(a) => {
                    self.conn = Some((conn, screen, a));
                    true
                }
                None => false,
            }
        }

        fn try_apply(&mut self, pid: u32, title: &str) -> Option<bool> {
            let (conn, screen, [list, pid_atom, name_atom, utf8]) = self.conn.as_ref()?;
            let root = conn.setup().roots.get(*screen)?.root;
            let clients = conn.get_property(false, root, *list, AtomEnum::WINDOW, 0, 8192).ok()?.reply().ok()?;
            let mut found = false;
            for w in clients.value32()? {
                let Some(p) = conn.get_property(false, w, *pid_atom, AtomEnum::CARDINAL, 0, 1).ok().and_then(|c| c.reply().ok()) else { continue };
                if p.value32().and_then(|mut v| v.next()) != Some(pid) {
                    continue;
                }
                found = true;
                let cur = conn.get_property(false, w, *name_atom, *utf8, 0, 256).ok().and_then(|c| c.reply().ok());
                if cur.as_ref().is_some_and(|c| c.value == title.as_bytes()) {
                    continue;
                }
                conn.change_property8(PropMode::REPLACE, w, *name_atom, *utf8, title.as_bytes()).ok()?;
                conn.change_property8(PropMode::REPLACE, w, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes()).ok()?;
            }
            conn.flush().ok()?;
            Some(found)
        }

        pub fn apply(&mut self, pid: u32, title: &str) -> Applied {
            if !self.connect() {
                // brak serwera X (np. czysty Wayland) – nic tu nie zdziałamy
                self.fails += 1;
                return if self.fails > 3 { Applied::Unsupported } else { Applied::NotFound };
            }
            match self.try_apply(pid, title) {
                Some(true) => Applied::Done,
                Some(false) => Applied::NotFound,
                None => {
                    // połączenie mogło paść – spróbuj od nowa przy następnym obrocie
                    self.conn = None;
                    self.fails += 1;
                    if self.fails > 20 { Applied::Unsupported } else { Applied::NotFound }
                }
            }
        }
    }
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
mod platform {
    use super::Applied;
    #[derive(Default)]
    pub struct Platform;
    impl Platform {
        pub fn apply(&mut self, _pid: u32, _title: &str) -> Applied {
            Applied::Unsupported
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(title_for("26.4", MODE_SINGLE), "Octopus Launcher - Singleplayer - 26.4");
        assert_eq!(title_for("1.20.1", MODE_MULTI), "Octopus Launcher - Multiplayer - 1.20.1");
        assert_eq!(title_for("1.20.1", MODE_UNKNOWN), "Octopus Launcher - 1.20.1");
    }

    #[test]
    fn detects_mode() {
        let m = AtomicU8::new(MODE_UNKNOWN);
        track_line(&m, "[12:00:00] [Render thread/INFO]: Connecting to play.example.com, 25565");
        assert_eq!(m.load(Ordering::Relaxed), MODE_MULTI);
        track_line(&m, "[12:00:01] [Server thread/INFO]: Stopping server");
        assert_eq!(m.load(Ordering::Relaxed), MODE_UNKNOWN);
        track_line(&m, "[Render thread/INFO]: Starting integrated minecraft server version 1.20.1");
        assert_eq!(m.load(Ordering::Relaxed), MODE_SINGLE);
        track_line(&m, "[Render thread/INFO]: Connecting to localhost, 25565");
        assert_eq!(m.load(Ordering::Relaxed), MODE_MULTI);
    }
}
