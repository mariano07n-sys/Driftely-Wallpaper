use crate::plasma::KWIN_WATCHER_ID;
use anyhow::{Context, Result};
use dbus::blocking::Connection;
use std::path::Path;
use std::time::Duration;

const KWIN_TIMEOUT: Duration = Duration::from_secs(3);

/// Loads and starts the Driftely KWin 6 fullscreen/maximized watcher script over D-Bus.
pub fn load_kwin_watcher(script_js: &Path) -> Result<()> {
    if !script_js.exists() {
        anyhow::bail!("script KWin introuvable : {}", script_js.display());
    }

    let conn = Connection::new_session().context("connexion D-Bus session impossible")?;
    let proxy = conn.with_proxy("org.kde.KWin", "/Scripting", KWIN_TIMEOUT);

    let (already_loaded,): (bool,) = proxy
        .method_call("org.kde.kwin.Scripting", "isScriptLoaded", (KWIN_WATCHER_ID,))
        .unwrap_or((false,));

    if already_loaded {
        let _: () = proxy
            .method_call("org.kde.kwin.Scripting", "unloadScript", (KWIN_WATCHER_ID,))
            .unwrap_or(());
    }

    let path_str = script_js.to_string_lossy().to_string();
    let (script_id,): (i32,) = proxy
        .method_call(
            "org.kde.kwin.Scripting",
            "loadScript",
            (path_str, KWIN_WATCHER_ID),
        )
        .context("impossible de charger le script KWin via org.kde.kwin.Scripting")?;

    if script_id >= 0 {
        let script_path = format!("/Scripting/Script{script_id}");
        let script_proxy = conn.with_proxy("org.kde.KWin", script_path, KWIN_TIMEOUT);
        let _: () = script_proxy
            .method_call("org.kde.kwin.Script", "run", ())
            .context("impossible de démarrer le script KWin")?;
    } else {
        let _: () = proxy
            .method_call("org.kde.kwin.Scripting", "start", ())
            .unwrap_or(());
    }

    Ok(())
}

/// Unloads the KWin watcher script if currently loaded.
pub fn unload_kwin_watcher() -> Result<()> {
    let conn = Connection::new_session()?;
    let proxy = conn.with_proxy("org.kde.KWin", "/Scripting", KWIN_TIMEOUT);
    let _: () = proxy
        .method_call("org.kde.kwin.Scripting", "unloadScript", (KWIN_WATCHER_ID,))
        .unwrap_or(());
    Ok(())
}
