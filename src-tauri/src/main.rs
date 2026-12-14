// Nie otwieraj konsoli na Windows w buildzie release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    mc_launcher_lib::run()
}
