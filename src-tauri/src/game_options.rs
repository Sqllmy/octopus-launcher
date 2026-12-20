//! Globalne ustawienia gry: bezpieczny „patcher” `options.txt` (klucz:wartość). Zmienia wyłącznie wskazane klucze,
//! zachowując pozostałe linie, opcje modów, skróty klawiszowe oraz styl końców linii.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::instances;

/// Globalne wartości domyślne; `None` = nie ruszaj tego klucza.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GlobalGame {
    /// Stosuj automatycznie przy każdym uruchomieniu gry.
    pub apply_on_launch: bool,
    /// 2–32
    pub render_distance: Option<u32>,
    /// 30–110 (stopnie)
    pub fov: Option<u32>,
    /// 0–100 (%)
    pub sound_master: Option<u32>,
    pub sound_music: Option<u32>,
    /// 10–260 (260 = bez limitu)
    pub max_fps: Option<u32>,
    pub fullscreen: Option<bool>,
    /// 0 (auto) – 4
    pub gui_scale: Option<u32>,
}

impl GlobalGame {
    /// Poprawia wartości spoza zakresów.
    pub fn sanitized(&self) -> GlobalGame {
        GlobalGame {
            apply_on_launch: self.apply_on_launch,
            render_distance: self.render_distance.map(|v| v.clamp(2, 32)),
            fov: self.fov.map(|v| v.clamp(30, 110)),
            sound_master: self.sound_master.map(|v| v.min(100)),
            sound_music: self.sound_music.map(|v| v.min(100)),
            max_fps: self.max_fps.map(|v| v.clamp(10, 260)),
            fullscreen: self.fullscreen,
            gui_scale: self.gui_scale.map(|v| v.min(4)),
        }
    }

    /// Pary (klucz, wartość) w formacie `options.txt` – tylko dla ustawionych pól.
    pub fn updates(&self) -> Vec<(&'static str, String)> {
        let g = self.sanitized();
        let mut u = vec![];
        if let Some(v) = g.render_distance {
            u.push(("renderDistance", v.to_string()));
        }
        if let Some(v) = g.fov {
            u.push(("fov", fov_to_option(v as f64)));
        }
        if let Some(v) = g.sound_master {
            u.push(("soundCategory_master", volume(v)));
        }
        if let Some(v) = g.sound_music {
            u.push(("soundCategory_music", volume(v)));
        }
        if let Some(v) = g.max_fps {
            u.push(("maxFps", v.to_string()));
        }
        if let Some(v) = g.fullscreen {
            u.push(("fullscreen", v.to_string()));
        }
        if let Some(v) = g.gui_scale {
            u.push(("guiScale", v.to_string()));
        }
        u
    }
}

fn trim_float(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0');
    if s.ends_with('.') {
        format!("{s}0")
    } else {
        s.to_string()
    }
}

/// FOV w stopniach → skala `options.txt`: `(fov - 70) / 40` (70 → 0.0, 90 → 0.5, 110 → 1.0).
pub fn fov_to_option(fov: f64) -> String {
    trim_float((fov - 70.0) / 40.0)
}

fn volume(percent: u32) -> String {
    trim_float(percent.min(100) as f64 / 100.0)
}

/// Podmienia wartości wskazanych kluczy; brakujące klucze dopisuje na końcu. Reszta pliku pozostaje bez zmian.
pub fn patch_options(content: &str, updates: &[(&str, String)]) -> String {
    let crlf = content.contains("\r\n");
    let eol = if crlf { "\r\n" } else { "\n" };
    let mut done = vec![false; updates.len()];
    let mut out = String::with_capacity(content.len() + 64);
    for raw in content.split_inclusive('\n') {
        let body = raw.trim_end_matches(['\n', '\r']);
        let ending = &raw[body.len()..];
        let key = body.split_once(':').map(|(k, _)| k);
        if let Some(i) = key.and_then(|k| updates.iter().position(|(uk, _)| *uk == k)) {
            if !done[i] {
                done[i] = true;
                out.push_str(&format!("{}:{}", updates[i].0, updates[i].1));
                out.push_str(ending);
                continue;
            }
        }
        out.push_str(raw);
    }
    let missing: Vec<usize> = (0..updates.len()).filter(|i| !done[*i]).collect();
    if !missing.is_empty() && !out.is_empty() && !out.ends_with('\n') {
        out.push_str(eol);
    }
    for i in missing {
        out.push_str(&format!("{}:{}{}", updates[i].0, updates[i].1, eol));
    }
    out
}

/// Stosuje globalne ustawienia do `options.txt` jednej instancji (zapis atomowy). Zwraca liczbę zmienianych kluczy.
pub fn apply_to_instance(inst_id: &str, g: &GlobalGame) -> Result<usize> {
    let updates = g.updates();
    if updates.is_empty() {
        return Ok(0);
    }
    let path = instances::dir(inst_id)?.join("options.txt");
    let current = std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let patched = patch_options(&current, &updates);
    if patched != current {
        crate::fsutil::write_atomic(&path, patched.as_bytes())?;
    }
    Ok(updates.len())
}

/// Stosuje do wszystkich instancji; zwraca liczbę zaktualizowanych profili.
pub fn apply_to_all(g: &GlobalGame) -> Result<usize> {
    let mut n = 0;
    for i in instances::list() {
        if apply_to_instance(&i.id, g).is_ok() {
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fov_konwersja() {
        assert_eq!(fov_to_option(70.0), "0.0");
        assert_eq!(fov_to_option(90.0), "0.5");
        assert_eq!(fov_to_option(110.0), "1.0");
        assert_eq!(fov_to_option(30.0), "-1.0");
        assert_eq!(fov_to_option(80.0), "0.25");
    }

    #[test]
    fn patch_zachowuje_reszte_pliku() {
        let src = "version:3465\nautoJump:false\nrenderDistance:12\nfov:0.0\nkey_key.attack:key.mouse.left\nmodoption:renderDistance:99\nsoundCategory_master:1.0\n";
        let up = [("renderDistance", "24".to_string()), ("fov", "0.5".to_string()), ("maxFps", "144".to_string())];
        let out = patch_options(src, &up);
        assert!(out.contains("renderDistance:24\n"));
        assert!(out.contains("fov:0.5\n"));
        assert!(out.contains("key_key.attack:key.mouse.left\n"));
        assert!(out.contains("modoption:renderDistance:99\n"), "klucz o innej nazwie nie może być ruszony");
        assert!(out.contains("autoJump:false\n") && out.contains("soundCategory_master:1.0\n"));
        assert!(out.ends_with("maxFps:144\n"));
        // pozostałe linie w tej samej kolejności
        let keep: Vec<&str> = src.lines().filter(|l| !l.starts_with("renderDistance") && !l.starts_with("fov")).collect();
        for l in keep {
            assert!(out.contains(l));
        }
    }

    #[test]
    fn patch_crlf_i_brak_konca_linii() {
        let src = "fov:0.0\r\nguiScale:2";
        let out = patch_options(src, &[("guiScale", "3".into()), ("fullscreen", "true".into())]);
        assert_eq!(out, "fov:0.0\r\nguiScale:3fullscreen:true\r\n".replace("guiScale:3fullscreen", "guiScale:3\r\nfullscreen"));
    }

    #[test]
    fn patch_pustego_pliku_i_idempotencja() {
        let up = [("renderDistance", "10".to_string())];
        let once = patch_options("", &up);
        assert_eq!(once, "renderDistance:10\n");
        assert_eq!(patch_options(&once, &up), once);
    }

    #[test]
    fn updates_tylko_dla_ustawionych_i_w_zakresie() {
        let g = GlobalGame { render_distance: Some(99), fov: Some(90), sound_master: Some(50), fullscreen: Some(true), ..Default::default() };
        let u = g.updates();
        let map: std::collections::HashMap<_, _> = u.iter().cloned().collect();
        assert_eq!(map["renderDistance"], "32");
        assert_eq!(map["fov"], "0.5");
        assert_eq!(map["soundCategory_master"], "0.5");
        assert_eq!(map["fullscreen"], "true");
        assert!(!map.contains_key("maxFps") && !map.contains_key("soundCategory_music"));
    }
}
