use anyhow::{Context, Result, anyhow};
use dbus::blocking::Connection;
use driftely_core::{AppConfig, DriftelyPaths, FillMode, PauseEvaluator, ScreenAssignment, SystemSignals};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static LIVE_SEQ_COUNTER: AtomicU64 = AtomicU64::new(0);

pub const DRIFTELY_PLUGIN_ID: &str = "org.driftely.wallpaper";
pub const KWIN_WATCHER_ID: &str = "driftely-fullscreen-watcher";

const DBUS_TIMEOUT: Duration = Duration::from_secs(5);

/// Representation of a Plasma desktop containment and its Driftely wallpaper state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlasmaScreen {
    pub containment_id: u32,
    pub screen: i32,
    pub geometry_key: String,
    pub width: i32,
    pub height: i32,
    pub wallpaper_plugin: String,
    pub wallpaper_type: String,
    pub media_source: String,
    pub fill_mode: i32,
    pub muted: bool,
    pub volume: f64,
    pub playback_rate: f64,
    pub loop_enabled: bool,
    pub paused: bool,
    pub web_interactive: bool,
}

impl PlasmaScreen {
    pub fn screen_match_keys(&self) -> [String; 2] {
        [self.screen.to_string(), self.geometry_key.clone()]
    }
}

/// Controls KDE Plasma 6 wallpaper containments over `org.kde.PlasmaShell`.
pub struct PlasmaController;

impl PlasmaController {
    /// Lists all active desktop containments and their current Driftely settings.
    pub fn list_screens() -> Result<Vec<PlasmaScreen>> {
        let script = build_list_desktops_script();
        let raw = evaluate_plasma_script(&script)?;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let screens: Vec<PlasmaScreen> = serde_json::from_str(trimmed)
            .with_context(|| format!("réponse JSON inattendue de PlasmaShell : {trimmed}"))?;
        Ok(screens)
    }

    /// Applies a full `ScreenAssignment` to one screen index (`Some(n)`) or all screens (`None`).
    pub fn apply_assignment(
        target_screen: Option<i32>,
        assignment: &ScreenAssignment,
    ) -> Result<()> {
        let script = build_apply_assignment_script(target_screen, assignment);
        evaluate_plasma_script(&script)?;
        let _ = sync_live_state();
        Ok(())
    }

    /// Updates only the `Paused` flag on one screen (`Some(n)`) or all screens (`None`).
    pub fn set_paused(target_screen: Option<i32>, paused: bool) -> Result<()> {
        let script = build_set_paused_script(target_screen, paused);
        evaluate_plasma_script(&script)?;
        let _ = sync_live_state();
        Ok(())
    }

    /// Updates audio/playback properties on active Driftely wallpapers without changing media source.
    pub fn update_controls(
        target_screen: Option<i32>,
        muted: bool,
        volume: f64,
        playback_rate: f64,
        fill_mode: FillMode,
        web_interactive: bool,
    ) -> Result<()> {
        let script = build_update_controls_script(
            target_screen,
            muted,
            volume,
            playback_rate,
            fill_mode,
            web_interactive,
        );
        evaluate_plasma_script(&script)?;
        let _ = sync_live_state();
        Ok(())
    }

    /// Restores saved `active_assignments` onto Plasma screens that are not yet running their configured wallpaper.
    pub fn restore_saved_wallpapers(config: &AppConfig, signals: &SystemSignals) -> Result<usize> {
        if config.active_assignments.is_empty() {
            return Ok(0);
        }
        let screens = Self::list_screens()?;
        let mut applied = 0usize;

        for screen in &screens {
            let screen_key = screen.screen.to_string();
            let Some(base_assignment) = config
                .active_assignments
                .get(&screen_key)
                .or_else(|| config.active_assignments.get("all"))
            else {
                continue;
            };
            if base_assignment.source.trim().is_empty() {
                continue;
            }
            if !assignment_needs_restore(screen, base_assignment) {
                continue;
            }

            let mut resolved = base_assignment.clone();
            let keys = screen.screen_match_keys();
            let key_refs = [keys[0].as_str(), keys[1].as_str()];
            let effective = PauseEvaluator::evaluate(
                &config.pause_policy,
                base_assignment,
                &key_refs,
                signals,
            );
            resolved.manual_paused = effective.paused;
            Self::apply_assignment(Some(screen.screen), &resolved)?;
            applied += 1;
        }

        Ok(applied)
    }
}

/// Checks whether a Plasma desktop containment differs from its configured Driftely assignment.
pub fn assignment_needs_restore(screen: &PlasmaScreen, assignment: &ScreenAssignment) -> bool {
    screen.wallpaper_plugin != DRIFTELY_PLUGIN_ID
        || screen.media_source != assignment.source
        || screen.wallpaper_type != assignment.kind.as_plasma_str()
        || screen.fill_mode != assignment.fill_mode.as_i32()
}

#[derive(Debug, Serialize)]
struct LiveStateSnapshot<'a> {
    seq: String,
    screens: BTreeMap<String, &'a PlasmaScreen>,
    geometry: BTreeMap<String, &'a PlasmaScreen>,
    by_size: BTreeMap<String, &'a PlasmaScreen>,
}

/// Captures active Plasma containment states and notifies QML `FolderListModel` watchers immediately.
pub fn sync_live_state() -> Result<()> {
    let screens = PlasmaController::list_screens()?;
    let paths = DriftelyPaths::resolve();
    write_live_state_snapshot(&paths.live_dir, &screens)
}

/// Writes `state.json` and rotates `rev-<seq>.sig` in `live_dir` for zero-flicker QML live reload.
pub fn write_live_state_snapshot(live_dir: &Path, screens: &[PlasmaScreen]) -> Result<()> {
    std::fs::create_dir_all(live_dir)?;
    let epoch_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let bump = LIVE_SEQ_COUNTER.fetch_add(1, Ordering::Relaxed);
    let seq = format!("{epoch_ms}-{bump}");

    let mut by_screen = BTreeMap::new();
    let mut by_geo = BTreeMap::new();
    let mut by_size = BTreeMap::new();
    for s in screens {
        by_screen.insert(s.screen.to_string(), s);
        by_geo.insert(s.geometry_key.clone(), s);
        by_size.insert(format!("{}x{}", s.width, s.height), s);
    }

    let snapshot = LiveStateSnapshot {
        seq: seq.clone(),
        screens: by_screen,
        geometry: by_geo,
        by_size,
    };
    let json_bytes = serde_json::to_vec_pretty(&snapshot)?;
    let tmp_path = live_dir.join(format!(".state.json.tmp-{seq}"));
    let target_path = live_dir.join("state.json");
    std::fs::write(&tmp_path, &json_bytes)?;
    std::fs::rename(&tmp_path, &target_path)?;

    let new_sig_name = format!("rev-{seq}.sig");
    let new_sig_path = live_dir.join(&new_sig_name);
    std::fs::write(&new_sig_path, seq.as_bytes())?;

    if let Ok(entries) = std::fs::read_dir(live_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with("rev-")
                && name_str.ends_with(".sig")
                && name_str != new_sig_name
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    Ok(())
}

/// Executes a PlasmaShell JavaScript snippet over D-Bus and returns stdout printed by `print(...)`.
pub fn evaluate_plasma_script(script: &str) -> Result<String> {
    let conn = Connection::new_session().context("connexion D-Bus session impossible")?;
    let proxy = conn.with_proxy("org.kde.plasmashell", "/PlasmaShell", DBUS_TIMEOUT);
    let (output,): (String,) = proxy
        .method_call("org.kde.PlasmaShell", "evaluateScript", (script,))
        .context("appel D-Bus org.kde.PlasmaShell.evaluateScript échoué")?;
    Ok(output)
}

/// Builds the PlasmaShell JS script returning JSON metadata for all desktop containments.
pub fn build_list_desktops_script() -> String {
    format!(
        r#"
var list = [];
var ds = desktops();
for (var i = 0; i < ds.length; i++) {{
    var d = ds[i];
    if (d.screen < 0) {{ continue; }}
    var g = screenGeometry(d.screen);
    var geoKey = Math.round(g.x) + "," + Math.round(g.y) + "," + Math.round(g.width) + "x" + Math.round(g.height);
    d.currentConfigGroup = ["Wallpaper", "{plugin}", "General"];
    list.push({{
        containment_id: d.id,
        screen: d.screen,
        geometry_key: geoKey,
        width: Math.round(g.width),
        height: Math.round(g.height),
        wallpaper_plugin: String(d.wallpaperPlugin || ""),
        wallpaper_type: String(d.readConfig("WallpaperType", "video")),
        media_source: String(d.readConfig("MediaSource", "")),
        fill_mode: Number(d.readConfig("FillMode", 4)),
        muted: String(d.readConfig("Muted", "true")) !== "false",
        volume: Number(d.readConfig("Volume", 0.0)),
        playback_rate: Number(d.readConfig("PlaybackRate", 1.0)),
        loop_enabled: String(d.readConfig("Loop", "true")) !== "false",
        paused: String(d.readConfig("Paused", "false")) === "true",
        web_interactive: String(d.readConfig("WebInteractive", "false")) === "true"
    }});
}}
print(JSON.stringify(list));
"#,
        plugin = DRIFTELY_PLUGIN_ID
    )
}

/// Builds the PlasmaShell JS script applying a full wallpaper assignment.
pub fn build_apply_assignment_script(
    target_screen: Option<i32>,
    assignment: &ScreenAssignment,
) -> String {
    let source_json = serde_json::to_string(&assignment.source).unwrap_or_else(|_| "\"\"".into());
    let kind_json =
        serde_json::to_string(assignment.kind.as_plasma_str()).unwrap_or_else(|_| "\"video\"".into());
    let screen_cond = match target_screen {
        Some(idx) => format!("d.screen === {idx}"),
        None => "d.screen >= 0".to_string(),
    };

    format!(
        r#"
var ds = desktops();
for (var i = 0; i < ds.length; i++) {{
    var d = ds[i];
    if (!({cond})) {{ continue; }}
    d.wallpaperPlugin = "{plugin}";
    d.currentConfigGroup = ["Wallpaper", "{plugin}", "General"];
    d.writeConfig("WallpaperType", {kind});
    d.writeConfig("MediaSource", {source});
    d.writeConfig("FillMode", {fill_mode});
    d.writeConfig("Volume", {volume});
    d.writeConfig("Muted", {muted});
    d.writeConfig("PlaybackRate", {rate});
    d.writeConfig("Loop", {loop_enabled});
    d.writeConfig("Paused", {paused});
    d.writeConfig("WebInteractive", {web_interactive});
    d.reloadConfig();
}}
"#,
        cond = screen_cond,
        plugin = DRIFTELY_PLUGIN_ID,
        kind = kind_json,
        source = source_json,
        fill_mode = assignment.fill_mode.as_i32(),
        volume = assignment.volume.clamp(0.0, 1.0),
        muted = assignment.muted,
        rate = assignment.playback_rate.clamp(0.25, 4.0),
        loop_enabled = assignment.loop_enabled,
        paused = assignment.manual_paused,
        web_interactive = assignment.web_interactive,
    )
}

/// Builds the PlasmaShell JS script updating only the `Paused` property on active Driftely desktops.
pub fn build_set_paused_script(target_screen: Option<i32>, paused: bool) -> String {
    let screen_cond = match target_screen {
        Some(idx) => format!("d.screen === {idx}"),
        None => "d.screen >= 0".to_string(),
    };

    format!(
        r#"
var ds = desktops();
for (var i = 0; i < ds.length; i++) {{
    var d = ds[i];
    if (!({cond})) {{ continue; }}
    if (d.wallpaperPlugin !== "{plugin}") {{ continue; }}
    d.currentConfigGroup = ["Wallpaper", "{plugin}", "General"];
    d.writeConfig("Paused", {paused});
    d.reloadConfig();
}}
"#,
        cond = screen_cond,
        plugin = DRIFTELY_PLUGIN_ID,
        paused = paused,
    )
}

/// Builds the PlasmaShell JS script updating live audio/playback controls.
pub fn build_update_controls_script(
    target_screen: Option<i32>,
    muted: bool,
    volume: f64,
    playback_rate: f64,
    fill_mode: FillMode,
    web_interactive: bool,
) -> String {
    let screen_cond = match target_screen {
        Some(idx) => format!("d.screen === {idx}"),
        None => "d.screen >= 0".to_string(),
    };

    format!(
        r#"
var ds = desktops();
for (var i = 0; i < ds.length; i++) {{
    var d = ds[i];
    if (!({cond})) {{ continue; }}
    if (d.wallpaperPlugin !== "{plugin}") {{ continue; }}
    d.currentConfigGroup = ["Wallpaper", "{plugin}", "General"];
    d.writeConfig("Muted", {muted});
    d.writeConfig("Volume", {volume});
    d.writeConfig("PlaybackRate", {rate});
    d.writeConfig("FillMode", {fill_mode});
    d.writeConfig("WebInteractive", {web_interactive});
    d.reloadConfig();
}}
"#,
        cond = screen_cond,
        plugin = DRIFTELY_PLUGIN_ID,
        muted = muted,
        volume = volume.clamp(0.0, 1.0),
        rate = playback_rate.clamp(0.25, 4.0),
        fill_mode = fill_mode.as_i32(),
        web_interactive = web_interactive,
    )
}

/// Checks via `kpackagetool6` if a given Plasma/KWin package is installed for the current user or system.
pub fn is_kpackage_installed(pkg_type: &str, plugin_id: &str) -> bool {
    Command::new("kpackagetool6")
        .args(["--type", pkg_type, "--show", plugin_id])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Installs or upgrades both the `Plasma/Wallpaper` plugin and optional `KWin/Script` using `kpackagetool6`.
pub fn install_kpackages(wallpaper_dir: &Path, kwin_script_dir: Option<&Path>) -> Result<()> {
    install_or_upgrade_kpackage("Plasma/Wallpaper", DRIFTELY_PLUGIN_ID, wallpaper_dir)?;
    if let Some(kwin_dir) = kwin_script_dir {
        if kwin_dir.exists() {
            install_or_upgrade_kpackage("KWin/Script", KWIN_WATCHER_ID, kwin_dir)?;
        }
    }
    Ok(())
}

fn install_or_upgrade_kpackage(pkg_type: &str, plugin_id: &str, dir: &Path) -> Result<()> {
    if !dir.exists() {
        return Err(anyhow!(
            "répertoire du package KDE introuvable : {}",
            dir.display()
        ));
    }

    let flag = if is_kpackage_installed(pkg_type, plugin_id) {
        "--upgrade"
    } else {
        "--install"
    };

    let output = Command::new("kpackagetool6")
        .args(["--type", pkg_type, flag])
        .arg(dir)
        .output()
        .context("impossible de lancer kpackagetool6")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(anyhow!(
            "kpackagetool6 ({pkg_type} {flag}) a échoué : {stderr} {stdout}"
        ));
    }
    Ok(())
}

/// Locates `plasma-wallpaper/` relative to current working directory or binary path.
pub fn resolve_repo_wallpaper_dir() -> Option<PathBuf> {
    locate_relative_dir("plasma-wallpaper")
}

/// Locates `kwin-script/` relative to current working directory or binary path.
pub fn resolve_repo_kwin_script_dir() -> Option<PathBuf> {
    locate_relative_dir("kwin-script")
}

fn locate_relative_dir(name: &str) -> Option<PathBuf> {
    if let Ok(cwd) = std::env::current_dir() {
        let candidate = cwd.join(name);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().take(5) {
            let candidate = ancestor.join(name);
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }
    let system_share = PathBuf::from("/usr/share/driftely").join(name);
    if system_share.is_dir() {
        return Some(system_share);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use driftely_core::WallpaperKind;

    #[test]
    fn generates_valid_plasma_scripts() {
        let mut assignment = ScreenAssignment::default();
        assignment.source = "/home/user/Videos/space \"4k\".mp4".to_string();
        assignment.kind = WallpaperKind::Video;
        assignment.muted = false;
        assignment.volume = 0.65;

        let script = build_apply_assignment_script(Some(1), &assignment);
        assert!(script.contains("d.screen === 1"));
        assert!(script.contains(r#"d.writeConfig("MediaSource", "/home/user/Videos/space \"4k\".mp4");"#));
        assert!(script.contains(r#"d.wallpaperPlugin = "org.driftely.wallpaper";"#));
        assert!(script.contains("d.reloadConfig();"));

        let pause_script = build_set_paused_script(None, true);
        assert!(pause_script.contains("d.screen >= 0"));
        assert!(pause_script.contains(r#"d.writeConfig("Paused", true);"#));

        let screen = PlasmaScreen {
            containment_id: 1,
            screen: 0,
            geometry_key: "0,0,1920x1080".into(),
            width: 1920,
            height: 1080,
            wallpaper_plugin: "org.kde.image".into(),
            wallpaper_type: "video".into(),
            media_source: String::new(),
            fill_mode: 4,
            muted: true,
            volume: 0.0,
            playback_rate: 1.0,
            loop_enabled: true,
            paused: false,
            web_interactive: false,
        };
        assert!(assignment_needs_restore(&screen, &assignment));

        let temp_live = std::env::temp_dir().join(format!("driftely-live-test-{}", std::process::id()));
        write_live_state_snapshot(&temp_live, &[screen.clone()]).unwrap();
        write_live_state_snapshot(&temp_live, &[screen]).unwrap();
        let state_raw = std::fs::read_to_string(temp_live.join("state.json")).unwrap();
        assert!(state_raw.contains("0,0,1920x1080"));
        let sig_count = std::fs::read_dir(&temp_live)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("rev-"))
            .count();
        assert_eq!(sig_count, 1);
        let _ = std::fs::remove_dir_all(temp_live);
    }
}
