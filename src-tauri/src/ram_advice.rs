//! Informacyjne (nienarzucane) zalecenie RAM dla profilu – na podstawie liczby modów, shaderów i pamięci systemu.

use serde::Serialize;

use crate::instances::{self, Instance};

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RamAdvice {
    /// "light" | "medium" | "large" | "huge"
    pub tier: &'static str,
    pub mods: usize,
    pub shaders: bool,
    /// Minimum, poniżej którego gra będzie się dławić.
    pub min_gb: u32,
    /// Zakres zalecany (po uwzględnieniu pamięci systemu).
    pub rec_min_gb: u32,
    pub rec_max_gb: u32,
    pub system_gb: u32,
    /// Zalecenie zostało obniżone z powodu ograniczonej pamięci systemu.
    pub capped: bool,
    /// Wartości dużo powyżej 12 GB mogą pogarszać pauzy GC.
    pub warn_above_gb: Option<u32>,
}

/// Czy wersja MC jest „nowoczesna” (1.21+ lub nowe numerowanie roczne, np. 26.x).
pub fn is_modern(mc: &str) -> bool {
    let mut p = mc.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse::<u32>().unwrap_or(0));
    let (major, minor) = (p.next().unwrap_or(0), p.next().unwrap_or(0));
    major >= 2 || (major == 1 && minor >= 21)
}

pub fn recommend(mc: &str, mods: usize, shaders: bool, render_distance: Option<u32>, system_gb: u32) -> RamAdvice {
    let modern = is_modern(mc);
    let high_rd = render_distance.is_some_and(|d| d >= 24);
    let (tier, mut min, mut lo, mut hi) = match mods {
        0..=20 => ("light", if modern { 4 } else { 3 }, if modern { 6 } else { 4 }, if modern { 6 } else { 4 }),
        21..=100 => ("medium", 4, 6, 8),
        101..=250 => ("large", 6, 8, 10),
        _ => ("huge", 8, 10, 12),
    };
    let mut tier = tier;
    if shaders && matches!(tier, "light" | "medium") {
        tier = "large";
        (min, lo, hi) = (6, 8, 10);
    }
    if high_rd && tier == "light" {
        // wysoka odległość renderowania: nieco więcej
        (lo, hi) = (lo + 1, hi + 2);
    }
    // zapas dla systemu: min. 2 GB lub 25 % pamięci
    let spare = (system_gb / 4).max(2);
    let cap = system_gb.saturating_sub(spare).max(2);
    let capped = hi > cap || lo > cap;
    if capped {
        hi = hi.min(cap);
        lo = lo.min(hi);
        min = min.min(lo);
    }
    RamAdvice { tier, mods, shaders, min_gb: min, rec_min_gb: lo, rec_max_gb: hi, system_gb, capped, warn_above_gb: (tier == "huge").then_some(12) }
}

fn render_distance_of(inst_id: &str) -> Option<u32> {
    let txt = std::fs::read_to_string(instances::dir(inst_id).ok()?.join("options.txt")).ok()?;
    txt.lines().find_map(|l| l.strip_prefix("renderDistance:")).and_then(|v| v.trim().parse().ok())
}

pub fn for_instance(inst: &Instance, system_gb: u32) -> RamAdvice {
    let mods = crate::mods::count_mods(&inst.id);
    let shaders = crate::mods::list_content(&inst.id, "shaders").map(|l| l.iter().any(|f| f.enabled)).unwrap_or(false);
    recommend(&inst.mc_version, mods, shaders, render_distance_of(&inst.id), system_gb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nowoczesne_wersje() {
        assert!(is_modern("1.21"));
        assert!(is_modern("1.21.4"));
        assert!(is_modern("26.1"));
        assert!(!is_modern("1.20.1"));
        assert!(!is_modern("1.8.9"));
    }

    #[test]
    fn progi_zalecen() {
        let l = recommend("1.21.1", 10, false, None, 32);
        assert_eq!((l.tier, l.min_gb, l.rec_min_gb, l.rec_max_gb), ("light", 4, 6, 6));
        let m = recommend("1.20.1", 60, false, None, 32);
        assert_eq!((m.tier, m.rec_min_gb, m.rec_max_gb), ("medium", 6, 8));
        let big = recommend("1.20.1", 180, false, None, 32);
        assert_eq!((big.tier, big.rec_min_gb, big.rec_max_gb), ("large", 8, 10));
        let huge = recommend("1.20.1", 300, false, None, 64);
        assert_eq!((huge.tier, huge.rec_min_gb, huge.rec_max_gb, huge.warn_above_gb), ("huge", 10, 12, Some(12)));
    }

    #[test]
    fn shadery_podnosza_zalecenie() {
        let s = recommend("1.21.1", 5, true, None, 32);
        assert_eq!((s.tier, s.rec_min_gb, s.rec_max_gb), ("large", 8, 10));
    }

    #[test]
    fn ogranicenie_pamieci_systemu() {
        let r = recommend("1.20.1", 300, false, None, 8);
        assert!(r.capped);
        assert!(r.rec_max_gb <= 6, "system 8 GB zostawia zapas, rec_max = {}", r.rec_max_gb);
        assert!(r.rec_min_gb <= r.rec_max_gb && r.min_gb <= r.rec_min_gb);
        let tiny = recommend("1.21", 0, false, None, 4);
        assert!(tiny.rec_max_gb <= 2 + 1 && tiny.rec_max_gb >= 2);
    }
}
