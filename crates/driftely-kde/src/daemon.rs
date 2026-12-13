use crate::kwin::{load_kwin_watcher, unload_kwin_watcher};
use crate::plasma::{PlasmaController, resolve_repo_kwin_script_dir};
use dbus::blocking::Connection;
use dbus::blocking::stdintf::org_freedesktop_dbus::{Properties, PropertiesPropertiesChanged};
use dbus::channel::{MatchingReceiver, Sender};
use dbus::message::MatchRule;
use driftely_core::{
    AppConfig, DriftelyPaths, DriftelyStore, PauseEvaluator, PauseReason, ScreenAssignment,
    SystemSignals,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc as std_mpsc};
use std::time::Duration;
use tokio::sync::mpsc;

pub const DAEMON_BUS_NAME: &str = "org.driftely.Daemon";
pub const DAEMON_OBJECT_PATH: &str = "/Daemon";

#[derive(Debug, Deserialize)]
struct KWinWindowPayload {
    #[serde(rename = "fullscreenScreens", default)]
    fullscreen_screens: Vec<String>,
    #[serde(rename = "maximizedScreens", default)]
    maximized_screens: Vec<String>,
}

/// Commands sent from the UI or CLI to the background KDE watcher daemon.
#[derive(Debug, Clone)]
pub enum DaemonCommand {
    ReloadConfig(Option<std_mpsc::SyncSender<()>>),
    ForceReevaluate(Option<std_mpsc::SyncSender<()>>),
    Shutdown,
}

/// Snapshot of live signals observed by the daemon.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DaemonStatus {
    pub kwin_watcher_active: bool,
    pub startup_restored: bool,
    pub on_battery: bool,
    pub screen_locked: bool,
    pub fullscreen_screens: Vec<String>,
    pub maximized_screens: Vec<String>,
    pub paused_screens: Vec<i32>,
    pub active_pause_reason: Option<PauseReason>,
}

#[derive(Clone)]
pub struct DaemonHandle {
    cmd_tx: mpsc::UnboundedSender<DaemonCommand>,
    status: Arc<Mutex<DaemonStatus>>,
}

impl DaemonHandle {
    pub fn reload_config(&self) {
        let _ = self.cmd_tx.send(DaemonCommand::ReloadConfig(None));
    }

    pub fn reload_config_and_wait(&self, timeout: Duration) {
        let (tx, rx) = std_mpsc::sync_channel(1);
        if self.cmd_tx.send(DaemonCommand::ReloadConfig(Some(tx))).is_ok() {
            let _ = rx.recv_timeout(timeout);
        }
    }

    pub fn reevaluate(&self) {
        let _ = self.cmd_tx.send(DaemonCommand::ForceReevaluate(None));
    }

    pub fn reevaluate_and_wait(&self, timeout: Duration) {
        let (tx, rx) = std_mpsc::sync_channel(1);
        if self.cmd_tx.send(DaemonCommand::ForceReevaluate(Some(tx))).is_ok() {
            let _ = rx.recv_timeout(timeout);
        }
    }

    pub fn shutdown(&self) {
        let _ = self.cmd_tx.send(DaemonCommand::Shutdown);
    }

    pub fn status(&self) -> DaemonStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }
}

/// Starts background D-Bus listeners for KWin window states, UPower battery, and ScreenSaver lock.
pub fn spawn_daemon(paths: DriftelyPaths) -> DaemonHandle {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<DaemonCommand>();
    let status = Arc::new(Mutex::new(DaemonStatus::default()));
    let status_clone = Arc::clone(&status);

    std::thread::spawn(move || {
        let store = DriftelyStore::new(paths.clone());
        let mut config = store.load_config().unwrap_or_default();
        let signals = Arc::new(Mutex::new(SystemSignals::default()));
        let dirty = Arc::new(Mutex::new(true));
        let mut last_paused_map: HashMap<i32, bool> = HashMap::new();

        // Try loading KWin watcher script if present (retried below if KWin is still starting).
        let kwin_script_file = find_kwin_main_js();
        let mut kwin_active = kwin_script_file
            .as_deref()
            .and_then(|p| load_kwin_watcher(p).ok())
            .is_some();
        let mut kwin_retry_ticks: u32 = 0;

        let mut startup_restore_pending =
            config.startup_restore && !config.active_assignments.is_empty();
        let mut plasma_retry_ticks: u32 = 0;
        let mut pause_eval_retry_pending = false;

        if let Ok(mut st) = status_clone.lock() {
            st.kwin_watcher_active = kwin_active;
            st.startup_restored = !startup_restore_pending;
        }

        // Session D-Bus listener (KWin script callbacks + ScreenSaver).
        let session_conn = Connection::new_session().ok();
        if let Some(ref conn) = session_conn {
            let _ = conn.request_name(DAEMON_BUS_NAME, false, true, false);

            let sig_ref = Arc::clone(&signals);
            let dirty_ref = Arc::clone(&dirty);
            let method_rule = MatchRule::new_method_call()
                .with_path(DAEMON_OBJECT_PATH)
                .with_interface(DAEMON_BUS_NAME)
                .with_member("ReportWindowState");

            conn.start_receive(
                method_rule,
                Box::new(move |msg, c| {
                    if let Some(json_str) = msg.get1::<String>() {
                        if let Ok(parsed) = serde_json::from_str::<KWinWindowPayload>(&json_str) {
                            if let Ok(mut s) = sig_ref.lock() {
                                s.fullscreen_screens = parsed.fullscreen_screens.into_iter().collect();
                                s.maximized_screens = parsed.maximized_screens.into_iter().collect();
                            }
                            if let Ok(mut d) = dirty_ref.lock() {
                                *d = true;
                            }
                        }
                    }
                    let _ = c.send(msg.method_return());
                    true
                }),
            );

            let sig_lock_ref = Arc::clone(&signals);
            let dirty_lock_ref = Arc::clone(&dirty);
            let lock_rule = MatchRule::new_signal("org.freedesktop.ScreenSaver", "ActiveChanged");
            if conn.add_match_no_cb(&lock_rule.match_str()).is_ok() {
                conn.start_receive(
                    lock_rule,
                    Box::new(move |msg, _| {
                        if let Some(locked) = msg.get1::<bool>() {
                            if let Ok(mut s) = sig_lock_ref.lock() {
                                s.screen_locked = locked;
                            }
                            if let Ok(mut d) = dirty_lock_ref.lock() {
                                *d = true;
                            }
                        }
                        true
                    }),
                );
            }
        }

        // System D-Bus listener (UPower battery status).
        let system_conn = Connection::new_system().ok();
        if let Some(ref sys_conn) = system_conn {
            let proxy = sys_conn.with_proxy(
                "org.freedesktop.UPower",
                "/org/freedesktop/UPower",
                Duration::from_secs(2),
            );
            if let Ok(on_battery) = proxy.get::<bool>("org.freedesktop.UPower", "OnBattery") {
                if let Ok(mut s) = signals.lock() {
                    s.on_battery = on_battery;
                }
                if let Ok(mut st) = status_clone.lock() {
                    st.on_battery = on_battery;
                }
            }

            let sig_bat_ref = Arc::clone(&signals);
            let dirty_bat_ref = Arc::clone(&dirty);
            let bat_rule = MatchRule::new_signal("org.freedesktop.DBus.Properties", "PropertiesChanged")
                .with_path("/org/freedesktop/UPower");
            let _ = sys_conn.add_match(
                bat_rule,
                move |changed: PropertiesPropertiesChanged, _, _| {
                    if changed.interface_name == "org.freedesktop.UPower" {
                        if let Some(val) = changed.changed_properties.get("OnBattery") {
                            if let Some(on_bat) = val.0.as_i64().map(|v| v != 0).or_else(|| {
                                // dbus RefArg::as_u64/as_i64 handles bools as 0/1 in dbus-rs
                                val.0.as_u64().map(|v| v != 0)
                            }) {
                                if let Ok(mut s) = sig_bat_ref.lock() {
                                    s.on_battery = on_bat;
                                }
                                if let Ok(mut d) = dirty_bat_ref.lock() {
                                    *d = true;
                                }
                            }
                        }
                    }
                    true
                },
            );
        }

        loop {
            let mut ack_waiters: Vec<std_mpsc::SyncSender<()>> = Vec::new();
            let mut should_shutdown = false;
            while let Ok(cmd) = cmd_rx.try_recv() {
                match cmd {
                    DaemonCommand::ReloadConfig(ack) => {
                        if let Ok(fresh) = store.load_config() {
                            config = fresh;
                        }
                        if let Ok(mut d) = dirty.lock() {
                            *d = true;
                        }
                        if let Some(tx) = ack {
                            ack_waiters.push(tx);
                        }
                    }
                    DaemonCommand::ForceReevaluate(ack) => {
                        if let Ok(mut d) = dirty.lock() {
                            *d = true;
                        }
                        if let Some(tx) = ack {
                            ack_waiters.push(tx);
                        }
                    }
                    DaemonCommand::Shutdown => {
                        should_shutdown = true;
                    }
                }
            }
            if should_shutdown {
                for tx in ack_waiters {
                    let _ = tx.send(());
                }
                let _ = unload_kwin_watcher();
                break;
            }

            if !kwin_active {
                kwin_retry_ticks = kwin_retry_ticks.saturating_add(1);
                if kwin_retry_ticks % 32 == 0 && kwin_retry_ticks <= 32 * 30 {
                    if let Some(path) = kwin_script_file.as_deref() {
                        if load_kwin_watcher(path).is_ok() {
                            kwin_active = true;
                            if let Ok(mut st) = status_clone.lock() {
                                st.kwin_watcher_active = true;
                            }
                            if let Ok(mut d) = dirty.lock() {
                                *d = true;
                            }
                        }
                    }
                }
            }

            if startup_restore_pending || pause_eval_retry_pending {
                plasma_retry_ticks = plasma_retry_ticks.saturating_add(1);
            }

            if startup_restore_pending && (plasma_retry_ticks == 1 || plasma_retry_ticks % 24 == 0) {
                let current_signals = signals.lock().map(|s| s.clone()).unwrap_or_default();
                if PlasmaController::restore_saved_wallpapers(&config, &current_signals).is_ok() {
                    startup_restore_pending = false;
                    last_paused_map.clear();
                    if let Ok(mut st) = status_clone.lock() {
                        st.startup_restored = true;
                    }
                    if let Ok(mut d) = dirty.lock() {
                        *d = true;
                    }
                }
            }

            let mut needs_eval = dirty
                .lock()
                .map(|mut d| {
                    let was = *d;
                    *d = false;
                    was
                })
                .unwrap_or(false);

            if pause_eval_retry_pending && plasma_retry_ticks % 24 == 0 {
                needs_eval = true;
            }

            if needs_eval {
                let current_signals = signals.lock().map(|s| s.clone()).unwrap_or_default();
                match apply_effective_pause_states(&config, &current_signals, &mut last_paused_map)
                {
                    Ok((paused_screens, active_pause_reason)) => {
                        pause_eval_retry_pending = false;
                        if let Ok(mut st) = status_clone.lock() {
                            st.on_battery = current_signals.on_battery;
                            st.screen_locked = current_signals.screen_locked;
                            st.fullscreen_screens =
                                current_signals.fullscreen_screens.into_iter().collect();
                            st.maximized_screens =
                                current_signals.maximized_screens.into_iter().collect();
                            st.paused_screens = paused_screens;
                            st.active_pause_reason = active_pause_reason;
                        }
                    }
                    Err(_) => {
                        // PlasmaShell may still be booting during KDE login; retry shortly.
                        pause_eval_retry_pending = true;
                    }
                }
            }

            for tx in ack_waiters {
                let _ = tx.send(());
            }

            if let Some(ref conn) = session_conn {
                let _ = conn.process(Duration::from_millis(50));
            } else {
                std::thread::sleep(Duration::from_millis(50));
            }
            if let Some(ref sys_conn) = system_conn {
                let _ = sys_conn.process(Duration::from_millis(10));
            }
        }
    });

    DaemonHandle { cmd_tx, status }
}

fn apply_effective_pause_states(
    config: &AppConfig,
    signals: &SystemSignals,
    last_paused_map: &mut HashMap<i32, bool>,
) -> anyhow::Result<(Vec<i32>, Option<PauseReason>)> {
    let screens = PlasmaController::list_screens()?;
    let mut paused_screens = Vec::new();
    let mut active_indices = HashSet::new();
    let mut primary_reason: Option<PauseReason> = None;

    for screen in &screens {
        if screen.wallpaper_plugin != crate::plasma::DRIFTELY_PLUGIN_ID {
            continue;
        }
        active_indices.insert(screen.screen);

        let screen_key = screen.screen.to_string();
        let assignment = config
            .active_assignments
            .get(&screen_key)
            .or_else(|| config.active_assignments.get("all"))
            .cloned()
            .unwrap_or_else(|| ScreenAssignment {
                manual_paused: screen.paused,
                ..Default::default()
            });

        let keys = screen.screen_match_keys();
        let key_refs = [keys[0].as_str(), keys[1].as_str()];
        let effective =
            PauseEvaluator::evaluate(&config.pause_policy, &assignment, &key_refs, signals);

        if effective.paused {
            paused_screens.push(screen.screen);
            if primary_reason.is_none() {
                primary_reason = effective.reason;
            }
        }

        let changed = last_paused_map
            .get(&screen.screen)
            .copied()
            .map(|prev| prev != effective.paused)
            .unwrap_or_else(|| screen.paused != effective.paused);

        if changed {
            if PlasmaController::set_paused(Some(screen.screen), effective.paused).is_ok() {
                last_paused_map.insert(screen.screen, effective.paused);
            }
        } else {
            last_paused_map.insert(screen.screen, effective.paused);
        }
    }

    last_paused_map.retain(|idx, _| active_indices.contains(idx));
    Ok((paused_screens, primary_reason))
}

fn find_kwin_main_js() -> Option<PathBuf> {
    if let Some(dir) = resolve_repo_kwin_script_dir() {
        let candidate = dir.join("contents/code/main.js");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    if let Some(data_dir) = dirs_kwin_script_path() {
        if data_dir.exists() {
            return Some(data_dir);
        }
    }
    None
}

fn dirs_kwin_script_path() -> Option<PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(home.join("kwin/scripts/driftely-fullscreen-watcher/contents/code/main.js"))
}
