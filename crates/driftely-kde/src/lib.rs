pub mod autostart;
pub mod daemon;
pub mod kwin;
pub mod plasma;

pub use autostart::{build_autostart_exec, sync_autostart_desktop_entry};
pub use daemon::{DaemonCommand, DaemonHandle, DaemonStatus, spawn_daemon};
pub use kwin::{load_kwin_watcher, unload_kwin_watcher};
pub use plasma::{
    DRIFTELY_PLUGIN_ID, KWIN_WATCHER_ID, PlasmaController, PlasmaScreen, assignment_needs_restore,
    install_kpackages, is_kpackage_installed, resolve_repo_kwin_script_dir,
    resolve_repo_wallpaper_dir,
};
