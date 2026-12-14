//! Zdarzenia Tauri wysyłane do UI.

use serde::Serialize;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone)]
pub struct LogLine {
    /// "launcher" | "game" | "error"
    pub source: &'static str,
    pub message: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stage: String,
    pub done: usize,
    pub total: usize,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

#[derive(Serialize, Clone)]
pub struct GameExit {
    pub code: Option<i32>,
}

#[derive(Serialize, Clone)]
pub struct JavaProgress {
    pub major: u32,
    /// "download" | "extract" | "done" | "error"
    pub stage: String,
    pub done: u64,
    pub total: u64,
}

#[derive(Serialize, Clone)]
pub struct MsLogin {
    pub ok: bool,
    pub username: Option<String>,
    pub uuid: Option<String>,
    pub error: Option<String>,
}

pub fn log(app: &AppHandle, source: &'static str, message: impl Into<String>) {
    let _ = app.emit(
        "launcher-log",
        LogLine {
            source,
            message: message.into(),
        },
    );
}

pub fn progress(app: &AppHandle, stage: &str, done: usize, total: usize, bytes_done: u64, bytes_total: u64) {
    let _ = app.emit(
        "install-progress",
        Progress {
            stage: stage.to_string(),
            done,
            total,
            bytes_done,
            bytes_total,
        },
    );
}

pub fn game_exit(app: &AppHandle, code: Option<i32>) {
    let _ = app.emit("game-exit", GameExit { code });
}

pub fn java_progress(app: &AppHandle, major: u32, stage: &str, done: u64, total: u64) {
    let _ = app.emit(
        "java-progress",
        JavaProgress {
            major,
            stage: stage.to_string(),
            done,
            total,
        },
    );
}

pub fn ms_login(app: &AppHandle, ev: MsLogin) {
    let _ = app.emit("ms-login", ev);
}
