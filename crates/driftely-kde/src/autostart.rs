use anyhow::Result;
use std::path::{Path, PathBuf};

/// Synchronizes `~/.config/autostart/driftely.desktop` so Driftely starts automatically at KDE login.
pub fn sync_autostart_desktop_entry(enabled: bool, preferred_exe: Option<&Path>) -> Result<PathBuf> {
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"));
    let autostart_dir = config_dir.join("autostart");
    let desktop_file = autostart_dir.join("driftely.desktop");
    let system_autostart = Path::new("/etc/xdg/autostart/driftely.desktop");

    sync_autostart_at(&desktop_file, system_autostart, enabled, preferred_exe)?;
    Ok(desktop_file)
}

fn sync_autostart_at(
    desktop_file: &Path,
    system_autostart: &Path,
    enabled: bool,
    preferred_exe: Option<&Path>,
) -> Result<()> {
    if !enabled {
        if system_autostart.exists() {
            if let Some(parent) = desktop_file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let hidden_entry = "[Desktop Entry]\nType=Application\nName=Driftely Wallpaper\nHidden=true\n";
            std::fs::write(desktop_file, hidden_entry)?;
        } else if desktop_file.exists() {
            let _ = std::fs::remove_file(desktop_file);
        }
        return Ok(());
    }

    if let Some(parent) = desktop_file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let exec_cmd = build_autostart_exec(preferred_exe);
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Driftely Wallpaper\n\
         Comment=Lecteur de fonds d'écran vidéo et web pour KDE Plasma 6\n\
         Exec={exec_cmd}\n\
         Icon=driftely\n\
         Terminal=false\n\
         Categories=Utility;Qt;\n\
         X-KDE-autostart-after=panel\n\
         X-GNOME-Autostart-enabled=true\n"
    );
    std::fs::write(desktop_file, content)?;
    Ok(())
}

/// Builds the XDG `Exec=` command line for Driftely autostart (`driftely-ui --minimized` or `driftely daemon`).
pub fn build_autostart_exec(preferred_exe: Option<&Path>) -> String {
    if let Some(ui_exe) = resolve_ui_executable(preferred_exe) {
        return format!("{} --minimized", quote_desktop_exec(&ui_exe));
    }
    if let Some(cli_exe) = preferred_exe.filter(|p| p.exists()) {
        return format!("{} daemon", quote_desktop_exec(cli_exe));
    }
    "driftely-ui --minimized".to_string()
}

fn resolve_ui_executable(preferred_exe: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = preferred_exe {
        if p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("driftely-ui"))
        {
            return Some(p.to_path_buf());
        }
        if let Some(parent) = p.parent() {
            let sibling = parent.join("driftely-ui");
            if sibling.exists() {
                return Some(sibling);
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if exe
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("driftely-ui"))
        {
            return Some(exe);
        }
        if let Some(parent) = exe.parent() {
            let sibling = parent.join("driftely-ui");
            if sibling.exists() {
                return Some(sibling);
            }
        }
    }
    None
}

fn quote_desktop_exec(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if raw.contains([' ', '\t', '"', '\'']) {
        let escaped = raw.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    } else {
        raw.into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_minimized_ui_exec_command() {
        let cmd = build_autostart_exec(Some(Path::new("/usr/local/bin/driftely-ui")));
        assert_eq!(cmd, "/usr/local/bin/driftely-ui --minimized");

        let quoted = build_autostart_exec(Some(Path::new("/tmp/My Apps/driftely-ui")));
        assert_eq!(quoted, "\"/tmp/My Apps/driftely-ui\" --minimized");

        let root = std::env::temp_dir().join(format!("driftely-autostart-test-{}", std::process::id()));
        let user_file = root.join("user/driftely.desktop");
        let sys_file = root.join("sys/driftely.desktop");
        std::fs::create_dir_all(sys_file.parent().unwrap()).unwrap();
        std::fs::write(&sys_file, "[Desktop Entry]\n").unwrap();

        sync_autostart_at(&user_file, &sys_file, false, None).unwrap();
        let body = std::fs::read_to_string(&user_file).unwrap();
        assert!(body.contains("Hidden=true"));

        let _ = std::fs::remove_dir_all(root);
    }
}
