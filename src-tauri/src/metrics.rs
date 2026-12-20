//! Metryki procesu gry (CPU / RAM / czas sesji) do panelu obciążenia. Bez paniców:
//! gdy gra nie działa lub system nie udostępnia wartości, zwracamy zera / `None`.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use sysinfo::{Pid, ProcessesToUpdate, System};

/// PID działającej gry (0 = brak).
static GAME_PID: AtomicU32 = AtomicU32::new(0);
static SYS: OnceLock<Mutex<System>> = OnceLock::new();

pub fn set_game_pid(pid: u32) {
    GAME_PID.store(pid, Ordering::SeqCst);
}

pub fn clear_game_pid() {
    GAME_PID.store(0, Ordering::SeqCst);
}

#[derive(Serialize, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameMetrics {
    pub running: bool,
    /// CPU procesu gry w % całego procesora (0–100).
    pub cpu_percent: f32,
    /// CPU całego systemu w %.
    pub sys_cpu_percent: f32,
    /// Pamięć procesu gry (RSS) w MB.
    pub mem_mb: u64,
    pub sys_mem_used_mb: u64,
    pub sys_mem_total_mb: u64,
    /// Czas działania procesu gry w sekundach.
    pub session_secs: u64,
    /// Użycie GPU w % – `None`, gdy system nie udostępnia przenośnego odczytu.
    pub gpu_percent: Option<f32>,
}

/// Normalizuje wartość CPU procesu (suma po rdzeniach) do zakresu 0–100 % całego procesora.
pub fn normalize_cpu(raw: f32, cores: usize) -> f32 {
    if !raw.is_finite() || cores == 0 {
        return 0.0;
    }
    (raw / cores as f32).clamp(0.0, 100.0)
}

pub fn sample() -> GameMetrics {
    let pid = GAME_PID.load(Ordering::SeqCst);
    let sys = SYS.get_or_init(|| Mutex::new(System::new()));
    let mut sys = sys.lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    let cores = sys.cpus().len().max(1);
    let mut m = GameMetrics {
        sys_cpu_percent: sys.global_cpu_usage().clamp(0.0, 100.0),
        sys_mem_used_mb: sys.used_memory() / (1024 * 1024),
        sys_mem_total_mb: sys.total_memory() / (1024 * 1024),
        ..GameMetrics::default()
    };
    if pid == 0 {
        return m;
    }
    let p = Pid::from_u32(pid);
    sys.refresh_processes(ProcessesToUpdate::Some(&[p]), true);
    if let Some(proc_) = sys.process(p) {
        m.running = true;
        m.cpu_percent = normalize_cpu(proc_.cpu_usage(), cores);
        m.mem_mb = proc_.memory() / (1024 * 1024);
        m.session_secs = proc_.run_time();
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_jest_normalizowane_i_ograniczone() {
        assert_eq!(normalize_cpu(200.0, 4), 50.0);
        assert_eq!(normalize_cpu(900.0, 4), 100.0);
        assert_eq!(normalize_cpu(f32::NAN, 4), 0.0);
        assert_eq!(normalize_cpu(50.0, 0), 0.0);
    }

    #[test]
    fn bez_gry_metryki_sa_puste_bez_paniki() {
        clear_game_pid();
        let m = sample();
        assert!(!m.running);
        assert_eq!(m.mem_mb, 0);
        assert!(m.gpu_percent.is_none());
    }
}
