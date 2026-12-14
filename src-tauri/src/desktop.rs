//! Integracja z pulpitem Linuksa: ikona i plik `.desktop`, dzięki którym Wayland (KDE Plasma, GNOME)
//! pokazuje na pasku zadań logo Octopus Launchera zamiast domyślnej ikony.

#[cfg(target_os = "linux")]
pub fn install_desktop_entry(app_id: &str) {
    use std::fs;

    const ICON: &[u8] = include_bytes!("../icons/256x256.png");
    let Some(data) = dirs::data_dir() else { return };
    let write_if_changed = |path: &std::path::Path, bytes: &[u8]| {
        if fs::read(path).ok().as_deref() == Some(bytes) {
            return;
        }
        if let Some(p) = path.parent() {
            let _ = fs::create_dir_all(p);
        }
        let _ = fs::write(path, bytes);
    };

    write_if_changed(&data.join("icons/hicolor/256x256/apps/octopus-launcher.png"), ICON);

    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName=Octopus Launcher\nComment=Lekki launcher Minecrafta\nExec=\"{exe}\"\nIcon=octopus-launcher\nTerminal=false\nCategories=Game;\nStartupNotify=true\nStartupWMClass={app_id}\n"
    );
    write_if_changed(&data.join("applications/octopus-launcher.desktop"), desktop.as_bytes());
}

#[cfg(not(target_os = "linux"))]
pub fn install_desktop_entry(_app_id: &str) {}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn writes_icon_and_desktop_file() {
        let base = std::env::temp_dir().join(format!("octopus-desktop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::env::set_var("XDG_DATA_HOME", &base);
        super::install_desktop_entry("com.sqllmy.octopuslauncher");
        let d = std::fs::read_to_string(base.join("applications/octopus-launcher.desktop")).unwrap();
        assert!(d.contains("Icon=octopus-launcher") && d.contains("StartupWMClass=com.sqllmy.octopuslauncher"));
        assert!(base.join("icons/hicolor/256x256/apps/octopus-launcher.png").metadata().unwrap().len() > 1000);
        let _ = std::fs::remove_dir_all(&base);
    }
}
