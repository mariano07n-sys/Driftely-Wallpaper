use crate::kwin::unload_kwin_watcher;
use crate::plasma::PlasmaController;
use driftely_core::{DriftelyPaths, DriftelyStore};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, mpsc as std_mpsc};
use std::time::Duration;
use tokio::sync::mpsc;

/// Commands sent from the UI or CLI to the background KDE startup/sync daemon.
#[derive(Debug, Clone)]
pub enum DaemonCommand {
    ReloadConfig(Option<std_mpsc::SyncSender<()>>),
    ForceReevaluate(Option<std_mpsc::SyncSender<()>>),
    Shutdown,
}

/// Snapshot of daemon status.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DaemonStatus {
    pub startup_restored: bool,
    pub active_screens: usize,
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

/// Starts the background daemon that restores saved wallpapers at KDE startup.
pub fn spawn_daemon(paths: DriftelyPaths) -> DaemonHandle {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<DaemonCommand>();
    let status = Arc::new(Mutex::new(DaemonStatus::default()));
    let status_clone = Arc::clone(&status);

    std::thread::spawn(move || {
        // Ensure any previously installed KWin fullscreen pause script is unloaded.
        let _ = unload_kwin_watcher();

        let store = DriftelyStore::new(paths.clone());
        let mut config = store.load_config().unwrap_or_default();
        let mut startup_restore_pending =
            config.startup_restore && !config.active_assignments.is_empty();
        let mut retry_ticks: u32 = 0;

        if let Ok(mut st) = status_clone.lock() {
            st.startup_restored = !startup_restore_pending;
            if let Ok(screens) = PlasmaController::list_screens() {
                st.active_screens = screens.len();
            }
        }

        loop {
            let mut ack_waiters: Vec<std_mpsc::SyncSender<()>> = Vec::new();
            let mut should_shutdown = false;
            let mut refresh_screens = false;

            while let Ok(cmd) = cmd_rx.try_recv() {
                match cmd {
                    DaemonCommand::ReloadConfig(ack) => {
                        if let Ok(fresh) = store.load_config() {
                            config = fresh;
                        }
                        refresh_screens = true;
                        if let Some(tx) = ack {
                            ack_waiters.push(tx);
                        }
                    }
                    DaemonCommand::ForceReevaluate(ack) => {
                        refresh_screens = true;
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
                break;
            }

            if startup_restore_pending {
                if retry_ticks == 0 || retry_ticks % 12 == 0 {
                    if PlasmaController::restore_saved_wallpapers(&config).is_ok() {
                        startup_restore_pending = false;
                        refresh_screens = true;
                        if let Ok(mut st) = status_clone.lock() {
                            st.startup_restored = true;
                        }
                    }
                }
                retry_ticks = retry_ticks.saturating_add(1);
            }

            if refresh_screens {
                if let Ok(screens) = PlasmaController::list_screens() {
                    if let Ok(mut st) = status_clone.lock() {
                        st.active_screens = screens.len();
                    }
                }
            }

            for tx in ack_waiters {
                let _ = tx.send(());
            }

            std::thread::sleep(Duration::from_millis(80));
        }
    });

    DaemonHandle { cmd_tx, status }
}
