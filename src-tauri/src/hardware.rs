//! Eksperymentalna analiza sprzętu PC (CPU / GPU / RAM / VRAM) i nienarzucane zalecenia globalnych ustawień gry.
//! Wszystko jest „best effort”: brak danych (np. GPU lub VRAM) nie jest błędem – pola są `None`,
//! a zalecenie opiera się wtedy na tym, co udało się odczytać.

use serde::Serialize;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub cpu_name: String,
    pub cpu_cores: usize,
    pub ram_gb: u32,
    pub gpu_name: Option<String>,
    pub vram_mb: Option<u64>,
    /// Zintegrowana karta graficzna (lub brak rozpoznania dedykowanej).
    pub gpu_integrated: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    /// "low" | "mid" | "high"
    pub tier: &'static str,
    pub render_distance: u32,
    pub fov: u32,
    pub max_fps: u32,
    pub sound_master: u32,
    pub sound_music: u32,
    /// 0 = auto
    pub gui_scale: u32,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub hardware: Hardware,
    pub recommendation: Recommendation,
}

/// Czy nazwa karty wskazuje na układ zintegrowany.
pub fn is_integrated(name: &str) -> bool {
    let n = name.to_lowercase();
    if n.contains("radeon graphics") || n.contains("radeon(tm) graphics") || n.contains("vega") && n.contains("graphics") {
        return true;
    }
    ["intel", "uhd", "iris", "hd graphics", "apple m", "apple gpu", "adreno", "llvmpipe", "software", "microsoft basic", "virtio", "vmware"].iter().any(|k| n.contains(k)) && !n.contains("arc a") && !n.contains("arc b")
}

/// Zalecenie na podstawie sprzętu. Wartości są ostrożne i zawsze mieszczą się w zakresach `GlobalGame`.
pub fn recommend(hw: &Hardware) -> Recommendation {
    let vram_gb = hw.vram_mb.map(|m| m as f64 / 1024.0);
    // punktacja: pamięć, rdzenie, rodzaj GPU
    let mut score: i32 = 0;
    score += match hw.ram_gb {
        0..=7 => 0,
        8..=15 => 1,
        _ => 2,
    };
    score += match hw.cpu_cores {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    };
    score += if hw.gpu_integrated {
        0
    } else {
        match vram_gb {
            Some(v) if v >= 8.0 => 3,
            Some(v) if v >= 4.0 => 2,
            Some(_) => 1,
            None => 1,
        }
    };
    let tier = match score {
        ..=2 => "low",
        3..=5 => "mid",
        _ => "high",
    };
    let (render_distance, max_fps, gui_scale) = match tier {
        "low" => (8, 60, 0),
        "mid" => (12, 120, 0),
        _ => (16, 240, 0),
    };
    Recommendation { tier, render_distance, fov: 80, max_fps, sound_master: 100, sound_music: 50, gui_scale }
}

pub fn analyze() -> Analysis {
    let hw = detect();
    let recommendation = recommend(&hw);
    Analysis { hardware: hw, recommendation }
}

pub fn detect() -> Hardware {
    use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
    let sys = System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing()).with_memory(MemoryRefreshKind::nothing().with_ram()));
    let cpu_name = sys.cpus().first().map(|c| c.brand().trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "?".into());
    let cpu_cores = System::physical_core_count().unwrap_or_else(|| sys.cpus().len());
    let ram_gb = (sys.total_memory() / (1024 * 1024 * 1024)) as u32;
    let (gpu_name, vram_mb) = std::panic::catch_unwind(gpu).unwrap_or((None, None));
    let gpu_integrated = gpu_name.as_deref().map(is_integrated).unwrap_or(true);
    Hardware { cpu_name, cpu_cores, ram_gb, gpu_name, vram_mb, gpu_integrated }
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let mut c = std::process::Command::new(cmd);
    c.args(args).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = c.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Wybiera „najlepszą” kartę: preferuje dedykowaną (o największym VRAM).
fn best(list: Vec<(String, Option<u64>)>) -> (Option<String>, Option<u64>) {
    let pick = list
        .into_iter()
        .max_by_key(|(n, v)| (!is_integrated(n), v.unwrap_or(0)));
    match pick {
        Some((n, v)) => (Some(n), v),
        None => (None, None),
    }
}

#[cfg(target_os = "linux")]
fn gpu() -> (Option<String>, Option<u64>) {
    // nazwy: lspci -mm (jeśli dostępne); VRAM: AMD (`mem_info_vram_total`)
    let mut names: Vec<String> = vec![];
    if let Some(out) = run("lspci", &["-mm"]) {
        names = parse_lspci(&out);
    }
    let mut vram: Option<u64> = None;
    if let Ok(rd) = std::fs::read_dir("/sys/class/drm") {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if !n.starts_with("card") || n.contains('-') {
                continue;
            }
            if let Ok(s) = std::fs::read_to_string(e.path().join("device/mem_info_vram_total")) {
                if let Ok(b) = s.trim().parse::<u64>() {
                    vram = vram.max(Some(b / (1024 * 1024)));
                }
            }
        }
    }
    if vram.is_none() {
        if let Some(out) = run("nvidia-smi", &["--query-gpu=memory.total", "--format=csv,noheader,nounits"]) {
            vram = out.lines().filter_map(|l| l.trim().parse::<u64>().ok()).max();
        }
    }
    let list: Vec<(String, Option<u64>)> = names.into_iter().map(|n| (n, None)).collect();
    let (name, _) = best(list);
    // VRAM z sysfs/nvidia-smi dotyczy dedykowanej karty – ignorujemy ją dla układu zintegrowanego
    let vram = if name.as_deref().is_some_and(is_integrated) && vram.is_none_or(|v| v < 1024) { None } else { vram };
    (name, vram)
}

#[cfg(target_os = "windows")]
fn gpu() -> (Option<String>, Option<u64>) {
    let out = run("powershell", &["-NoProfile", "-Command", "Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name + '|' + $_.AdapterRAM }"]).unwrap_or_default();
    let list = out
        .lines()
        .filter_map(|l| {
            let (n, r) = l.trim().split_once('|')?;
            Some((n.trim().to_string(), r.trim().parse::<u64>().ok().map(|b| b / (1024 * 1024))))
        })
        .collect();
    let (name, mut vram) = best(list);
    // AdapterRAM jest 32-bitowe (max 4 GB) – przy NVIDIA spróbuj nvidia-smi
    if let Some(out) = run("nvidia-smi", &["--query-gpu=memory.total", "--format=csv,noheader,nounits"]) {
        if let Some(v) = out.lines().filter_map(|l| l.trim().parse::<u64>().ok()).max() {
            vram = Some(v);
        }
    }
    (name, vram)
}

#[cfg(target_os = "macos")]
fn gpu() -> (Option<String>, Option<u64>) {
    let out = run("system_profiler", &["SPDisplaysDataType"]).unwrap_or_default();
    let name = out.lines().find_map(|l| l.trim().strip_prefix("Chipset Model:").map(|s| s.trim().to_string()));
    let vram = out.lines().find_map(|l| {
        let v = l.trim().strip_prefix("VRAM")?.split(':').nth(1)?.trim().to_string();
        let mut it = v.split_whitespace();
        let n: u64 = it.next()?.parse().ok()?;
        Some(if it.next().is_some_and(|u| u.eq_ignore_ascii_case("GB")) { n * 1024 } else { n })
    });
    (name, vram)
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn gpu() -> (Option<String>, Option<u64>) {
    (None, None)
}

/// Wyciąga nazwy kart graficznych z `lspci -mm` (pola w cudzysłowach: slot, klasa, producent, urządzenie, …).
pub fn parse_lspci(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| {
            let parts: Vec<&str> = l.split('"').collect();
            // [slot, class, "", vendor, "", device, ...] → indeksy 1, 3, 5
            let class = *parts.get(1)?;
            if !(class.contains("VGA") || class.contains("3D controller") || class.contains("Display controller")) {
                return None;
            }
            let vendor = parts.get(3).copied().unwrap_or("").trim();
            let device = parts.get(5).copied().unwrap_or("").trim();
            let device = device.rsplit_once('[').and_then(|(_, r)| r.strip_suffix(']')).unwrap_or(device);
            Some(format!("{vendor} {device}").trim().to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(ram: u32, cores: usize, gpu: Option<&str>, vram: Option<u64>) -> Hardware {
        Hardware { cpu_name: "cpu".into(), cpu_cores: cores, ram_gb: ram, gpu_name: gpu.map(Into::into), vram_mb: vram, gpu_integrated: gpu.map(is_integrated).unwrap_or(true) }
    }

    #[test]
    fn rozpoznaje_zintegrowane_gpu() {
        assert!(is_integrated("Intel(R) UHD Graphics 620"));
        assert!(is_integrated("AMD Radeon Graphics"));
        assert!(is_integrated("Apple M2"));
        assert!(!is_integrated("NVIDIA GeForce RTX 4070"));
        assert!(!is_integrated("AMD Radeon RX 7800 XT"));
        assert!(!is_integrated("Intel Arc A770"));
    }

    #[test]
    fn slaby_laptop_dostaje_niskie_ustawienia() {
        let r = recommend(&hw(4, 2, Some("Intel UHD Graphics"), None));
        assert_eq!(r.tier, "low");
        assert_eq!((r.render_distance, r.max_fps), (8, 60));
    }

    #[test]
    fn mocny_pc_dostaje_wysokie_ustawienia() {
        let r = recommend(&hw(32, 12, Some("NVIDIA GeForce RTX 4080"), Some(16384)));
        assert_eq!(r.tier, "high");
        assert!(r.render_distance >= 16);
    }

    #[test]
    fn brak_gpu_nie_psuje_zalecenia() {
        let r = recommend(&hw(16, 8, None, None));
        assert!(["low", "mid"].contains(&r.tier));
    }

    #[test]
    fn zalecenie_miesci_sie_w_zakresach_gry() {
        for h in [hw(2, 1, None, None), hw(64, 32, Some("NVIDIA RTX 5090"), Some(32768))] {
            let r = recommend(&h);
            assert!((2..=32).contains(&r.render_distance) && (30..=110).contains(&r.fov) && (10..=260).contains(&r.max_fps) && r.sound_master <= 100 && r.gui_scale <= 4);
        }
    }

    #[test]
    fn parsuje_lspci() {
        let out = "00:02.0 \"VGA compatible controller\" \"Intel Corporation\" \"Alder Lake-P GT2 [Iris Xe Graphics]\" -r0c -p00 \"Lenovo\" \"Device 22d5\"\n\
01:00.0 \"VGA compatible controller\" \"NVIDIA Corporation\" \"AD107M [GeForce RTX 4060 Max-Q / Mobile]\" -ra1 -p00 \"Lenovo\" \"Device 22d5\"\n\
00:1f.3 \"Audio device\" \"Intel Corporation\" \"Alder Lake PCH-P\" -r01 \"Lenovo\" \"x\"\n";
        let v = parse_lspci(out);
        assert_eq!(v, vec!["Intel Corporation Iris Xe Graphics", "NVIDIA Corporation GeForce RTX 4060 Max-Q / Mobile"]);
    }
}
