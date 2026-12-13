#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use driftely_core::media::import_local_path;
use driftely_core::ytdlp::{ImportProgress, import_url};
use driftely_core::{
    AdaptProgress, AppConfig, DriftelyPaths, DriftelyStore, FillMode, LibraryManifest,
    PausePolicy, ScreenAssignment, SystemSignals, UrlImportMode, VideoAdaptStrategy,
    WallpaperItem, WallpaperKind, adapt_video_for_screen, analyze_format_compatibility,
};
use driftely_kde::{
    DRIFTELY_PLUGIN_ID, DaemonHandle, KWIN_WATCHER_ID, PlasmaController, PlasmaScreen,
    install_kpackages, is_kpackage_installed, resolve_repo_kwin_script_dir,
    resolve_repo_wallpaper_dir, spawn_daemon, sync_autostart_desktop_entry,
};
use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tokio::sync::mpsc;

struct AppState {
    paths: DriftelyPaths,
    store: DriftelyStore,
    daemon: Mutex<Option<DaemonHandle>>,
}

#[derive(Debug, Serialize)]
struct ToolsStatus {
    kpackagetool6: bool,
    ffmpeg: bool,
    ffprobe: bool,
    yt_dlp: bool,
    kdialog: bool,
}

#[derive(Debug, Serialize)]
struct BootstrapState {
    config: AppConfig,
    library: LibraryManifest,
    screens: Vec<PlasmaScreen>,
    screens_error: Option<String>,
    plugin_installed: bool,
    kwin_installed: bool,
    daemon_status: driftely_kde::DaemonStatus,
    tools: ToolsStatus,
}

#[derive(Debug, Clone, Serialize)]
struct ImportProgressPayload {
    percent: Option<f32>,
    stage: String,
}

#[derive(Debug, Serialize)]
struct LocalImportResult {
    library: LibraryManifest,
    imported: Vec<WallpaperItem>,
}

#[derive(Debug, Serialize)]
struct AdaptWallpaperResult {
    library: LibraryManifest,
    item: WallpaperItem,
}

#[tauri::command]
fn get_bootstrap_state(state: State<'_, AppState>) -> Result<BootstrapState, String> {
    let config = state.store.load_config().map_err(|e| e.to_string())?;
    let library = state.store.load_library().map_err(|e| e.to_string())?;
    let (screens, screens_error) = match PlasmaController::list_screens() {
        Ok(list) => (list, None),
        Err(err) => (Vec::new(), Some(err.to_string())),
    };
    let daemon_status = state
        .daemon
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|d| d.status()))
        .unwrap_or_default();

    Ok(BootstrapState {
        config,
        library,
        screens,
        screens_error,
        plugin_installed: is_kpackage_installed("Plasma/Wallpaper", DRIFTELY_PLUGIN_ID),
        kwin_installed: is_kpackage_installed("KWin/Script", KWIN_WATCHER_ID),
        daemon_status,
        tools: ToolsStatus {
            kpackagetool6: command_exists("kpackagetool6"),
            ffmpeg: command_exists("ffmpeg"),
            ffprobe: command_exists("ffprobe"),
            yt_dlp: command_exists("yt-dlp"),
            kdialog: command_exists("kdialog"),
        },
    })
}

#[tauri::command]
fn list_screens() -> Result<Vec<PlasmaScreen>, String> {
    PlasmaController::list_screens().map_err(|e| e.to_string())
}

#[tauri::command]
fn browse_local_paths(mode: String) -> Result<Vec<String>, String> {
    open_native_file_dialog(&mode)
}

#[tauri::command]
fn import_local_files(
    state: State<'_, AppState>,
    paths: Vec<String>,
    copy_into_library: bool,
) -> Result<LocalImportResult, String> {
    let mut imported = Vec::new();
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cleaned = trimmed.strip_prefix("file://").unwrap_or(trimmed);
        let p = PathBuf::from(cleaned);
        let item =
            import_local_path(&state.paths, &p, copy_into_library).map_err(|e| e.to_string())?;
        state
            .store
            .upsert_item(item.clone())
            .map_err(|e| e.to_string())?;
        imported.push(item);
    }
    if imported.is_empty() {
        return Err("aucun chemin valide sélectionné".to_string());
    }
    let library = state.store.load_library().map_err(|e| e.to_string())?;
    Ok(LocalImportResult { library, imported })
}

#[tauri::command]
fn pick_media_files(
    state: State<'_, AppState>,
    mode: String,
    copy_into_library: Option<bool>,
) -> Result<Option<LocalImportResult>, String> {
    let selected = open_native_file_dialog(&mode)?;
    if selected.is_empty() {
        return Ok(None);
    }
    let copy = copy_into_library.unwrap_or(true);
    let mut imported = Vec::new();
    for raw in selected {
        let item = import_local_path(&state.paths, &PathBuf::from(&raw), copy)
            .map_err(|e| e.to_string())?;
        state
            .store
            .upsert_item(item.clone())
            .map_err(|e| e.to_string())?;
        imported.push(item);
    }
    let library = state.store.load_library().map_err(|e| e.to_string())?;
    Ok(Some(LocalImportResult { library, imported }))
}

#[tauri::command]
async fn adapt_wallpaper_to_screen(
    app: AppHandle,
    state: State<'_, AppState>,
    item_id: String,
    screen_target: String,
    strategy: VideoAdaptStrategy,
    only_if_needed: bool,
    replace_original: bool,
) -> Result<AdaptWallpaperResult, String> {
    let manifest = state.store.load_library().map_err(|e| e.to_string())?;
    let item = manifest
        .items
        .iter()
        .find(|i| i.id == item_id)
        .cloned()
        .ok_or_else(|| format!("wallpaper introuvable : {item_id}"))?;

    if item.kind != WallpaperKind::Video {
        return Err("seules les vidéos peuvent être adaptées via ffmpeg".to_string());
    }

    let (target_w, target_h) = resolve_screen_dimensions(&screen_target);

    if only_if_needed {
        let analysis = analyze_format_compatibility(
            item.width,
            item.height,
            item.codec.as_deref(),
            target_w,
            target_h,
        );
        if !analysis.needs_transcode {
            return Ok(AdaptWallpaperResult {
                library: manifest,
                item,
            });
        }
    }

    let (tx, mut rx) = mpsc::unbounded_channel::<AdaptProgress>();
    let app_clone = app.clone();
    let forwarder = tokio::spawn(async move {
        while let Some(evt) = rx.recv().await {
            let _ = app_clone.emit(
                "driftely://adapt-progress",
                ImportProgressPayload {
                    percent: evt.percent,
                    stage: evt.stage,
                },
            );
        }
    });

    let adapted = adapt_video_for_screen(
        &state.paths,
        &item,
        target_w,
        target_h,
        strategy,
        Some(tx),
    )
    .await
    .map_err(|e| e.to_string())?;
    let _ = forwarder.await;

    state
        .store
        .upsert_item(adapted.clone())
        .map_err(|e| e.to_string())?;
    if replace_original && adapted.id != item.id {
        let _ = state.store.remove_item(&item.id);
    }
    let library = state.store.load_library().map_err(|e| e.to_string())?;
    Ok(AdaptWallpaperResult {
        library,
        item: adapted,
    })
}

#[tauri::command]
async fn import_url_media(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    mode: UrlImportMode,
) -> Result<WallpaperItem, String> {
    let cfg = state.store.load_config().map_err(|e| e.to_string())?;
    let (tx, mut rx) = mpsc::unbounded_channel::<ImportProgress>();

    let app_clone = app.clone();
    let forwarder = tokio::spawn(async move {
        while let Some(evt) = rx.recv().await {
            let _ = app_clone.emit(
                "driftely://import-progress",
                ImportProgressPayload {
                    percent: evt.percent,
                    stage: evt.stage,
                },
            );
        }
    });

    let item = import_url(&state.paths, &url, mode, &cfg.download_quality, Some(tx))
        .await
        .map_err(|e| e.to_string())?;
    let _ = forwarder.await;

    state.store.upsert_item(item.clone()).map_err(|e| e.to_string())?;
    Ok(item)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn apply_wallpaper(
    state: State<'_, AppState>,
    item_id: String,
    screen_target: String,
    fill_mode: FillMode,
    muted: bool,
    volume: f64,
    playback_rate: f64,
    loop_enabled: bool,
    web_interactive: bool,
) -> Result<AppConfig, String> {
    let manifest = state.store.load_library().map_err(|e| e.to_string())?;
    let item = manifest
        .items
        .iter()
        .find(|i| i.id == item_id)
        .ok_or_else(|| format!("wallpaper introuvable : {item_id}"))?;

    let mut assignment = ScreenAssignment::from_item(item, &screen_target, None);
    assignment.fill_mode = fill_mode;
    assignment.muted = muted;
    assignment.volume = volume.clamp(0.0, 1.0);
    assignment.playback_rate = playback_rate.clamp(0.25, 4.0);
    assignment.loop_enabled = loop_enabled;
    assignment.web_interactive = web_interactive;
    assignment.manual_paused = false;

    let screen_idx = parse_screen_target(&screen_target)?;
    PlasmaController::apply_assignment(screen_idx, &assignment).map_err(|e| e.to_string())?;

    let cfg = state
        .store
        .save_assignment(assignment)
        .map_err(|e| e.to_string())?;
    if cfg.autostart {
        let exe = std::env::current_exe().ok();
        let _ = sync_autostart_desktop_entry(true, exe.as_deref());
    }
    notify_daemon(&state, true);
    Ok(cfg)
}

#[tauri::command]
fn update_live_controls(
    state: State<'_, AppState>,
    screen_target: String,
    muted: bool,
    volume: f64,
    playback_rate: f64,
    fill_mode: FillMode,
    web_interactive: bool,
) -> Result<AppConfig, String> {
    let screen_idx = parse_screen_target(&screen_target)?;
    PlasmaController::update_controls(
        screen_idx,
        muted,
        volume,
        playback_rate,
        fill_mode,
        web_interactive,
    )
    .map_err(|e| e.to_string())?;

    let mut cfg = state.store.load_config().map_err(|e| e.to_string())?;
    if let Some(assignment) = cfg.active_assignments.get_mut(&screen_target) {
        assignment.muted = muted;
        assignment.volume = volume.clamp(0.0, 1.0);
        assignment.playback_rate = playback_rate.clamp(0.25, 4.0);
        assignment.fill_mode = fill_mode;
        assignment.web_interactive = web_interactive;
        state.store.save_config(&cfg).map_err(|e| e.to_string())?;
        notify_daemon(&state, true);
    }
    Ok(cfg)
}

#[tauri::command]
fn set_manual_pause(
    state: State<'_, AppState>,
    screen_target: String,
    paused: bool,
) -> Result<AppConfig, String> {
    let screen_idx = parse_screen_target(&screen_target)?;
    PlasmaController::set_paused(screen_idx, paused).map_err(|e| e.to_string())?;

    let mut cfg = state.store.load_config().map_err(|e| e.to_string())?;
    if let Some(assignment) = cfg.active_assignments.get_mut(&screen_target) {
        assignment.manual_paused = paused;
        state.store.save_config(&cfg).map_err(|e| e.to_string())?;
    }
    notify_daemon(&state, true);
    Ok(cfg)
}

#[tauri::command]
fn remove_wallpaper(state: State<'_, AppState>, item_id: String) -> Result<LibraryManifest, String> {
    state.store.remove_item(&item_id).map_err(|e| e.to_string())?;
    state.store.load_library().map_err(|e| e.to_string())
}

#[tauri::command]
fn update_settings(
    state: State<'_, AppState>,
    pause_policy: PausePolicy,
    minimize_to_tray: bool,
    autostart: bool,
    startup_restore: bool,
    download_quality: String,
) -> Result<AppConfig, String> {
    let mut cfg = state.store.load_config().map_err(|e| e.to_string())?;
    cfg.pause_policy = pause_policy;
    cfg.minimize_to_tray = minimize_to_tray;
    cfg.autostart = autostart;
    cfg.startup_restore = startup_restore;
    if !download_quality.trim().is_empty() {
        cfg.download_quality = download_quality;
    }
    state.store.save_config(&cfg).map_err(|e| e.to_string())?;
    let exe = std::env::current_exe().ok();
    sync_autostart_desktop_entry(autostart, exe.as_deref()).map_err(|e| e.to_string())?;
    notify_daemon(&state, true);
    Ok(cfg)
}

#[tauri::command]
fn restore_wallpapers_now(state: State<'_, AppState>) -> Result<usize, String> {
    let cfg = state.store.load_config().map_err(|e| e.to_string())?;
    let count = PlasmaController::restore_saved_wallpapers(&cfg, &SystemSignals::default())
        .map_err(|e| e.to_string())?;
    notify_daemon(&state, false);
    Ok(count)
}

#[tauri::command]
fn install_kde_plugins() -> Result<(), String> {
    let wp = resolve_repo_wallpaper_dir()
        .ok_or_else(|| "dossier plasma-wallpaper introuvable depuis le binaire".to_string())?;
    let kw = resolve_repo_kwin_script_dir();
    install_kpackages(&wp, kw.as_deref()).map_err(|e| e.to_string())
}

fn resolve_screen_dimensions(screen_target: &str) -> (u32, u32) {
    let Ok(screens) = PlasmaController::list_screens() else {
        return (1920, 1080);
    };
    let chosen = if let Ok(Some(idx)) = parse_screen_target(screen_target) {
        screens.iter().find(|s| s.screen == idx)
    } else {
        screens.first()
    };
    chosen
        .map(|s| (s.width.max(320) as u32, s.height.max(240) as u32))
        .unwrap_or((1920, 1080))
}

fn open_native_file_dialog(mode: &str) -> Result<Vec<String>, String> {
    let home = home_dir_str();
    let output = if command_exists("kdialog") {
        if mode == "folder" {
            Command::new("kdialog")
                .args([
                    "--getexistingdirectory",
                    &home,
                    "--title",
                    "Sélectionner un dossier HTML Driftely",
                ])
                .output()
        } else {
            Command::new("kdialog")
                .args([
                    "--getopenfilename",
                    &home,
                    "Vidéos et fonds animés (*.mp4 *.webm *.mkv *.mov *.avi *.m4v *.ogv *.ts *.flv *.wmv *.mpg *.mpeg *.3gp *.gif *.html *.htm *.zip *.png *.jpg *.jpeg *.webp);;Vidéos (*.mp4 *.webm *.mkv *.mov *.avi *.m4v *.ogv *.gif);;Tous les fichiers (*)",
                    "--multiple",
                    "--separate-output",
                    "--title",
                    "Importer des vidéos ou fonds d'écran dans Driftely",
                ])
                .output()
        }
        .map_err(|e| format!("kdialog indisponible : {e}"))?
    } else if command_exists("zenity") {
        let mut cmd = Command::new("zenity");
        cmd.arg("--file-selection");
        if mode == "folder" {
            cmd.args(["--directory", "--title=Sélectionner un dossier HTML Driftely"]);
        } else {
            cmd.args([
                "--multiple",
                "--separator=\n",
                "--title=Importer des vidéos ou fonds d'écran dans Driftely",
            ]);
        }
        cmd.output()
            .map_err(|e| format!("zenity indisponible : {e}"))?
    } else {
        return Err(
            "Aucun sélecteur graphique natif (kdialog ou zenity) trouvé — saisissez le chemin directement."
                .to_string(),
        );
    };

    if !output.status.success() {
        return Ok(Vec::new());
    }

    let raw = String::from_utf8_lossy(&output.stdout);
    Ok(raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(ToString::to_string)
        .collect())
}

fn parse_screen_target(raw: &str) -> Result<Option<i32>, String> {
    if raw.eq_ignore_ascii_case("all") {
        Ok(None)
    } else {
        raw.parse::<i32>()
            .map(Some)
            .map_err(|_| format!("cible écran invalide : {raw}"))
    }
}

fn notify_daemon(state: &State<'_, AppState>, reload: bool) {
    let handle = state.daemon.lock().ok().and_then(|guard| guard.clone());
    if let Some(handle) = handle {
        let timeout = std::time::Duration::from_millis(500);
        if reload {
            handle.reload_config_and_wait(timeout);
        } else {
            handle.reevaluate_and_wait(timeout);
        }
    }
}

fn command_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn home_dir_str() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/".to_string())
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItemBuilder::with_id("show", "Ouvrir Driftely").build(app)?;
    let pause_item = MenuItemBuilder::with_id("pause", "Mettre en pause").build(app)?;
    let resume_item = MenuItemBuilder::with_id("resume", "Reprendre la lecture").build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", "Quitter").build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&show_item)
        .separator()
        .item(&pause_item)
        .item(&resume_item)
        .separator()
        .item(&quit_item)
        .build()?;

    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))?;

    TrayIconBuilder::with_id("driftely-tray")
        .icon(icon)
        .tooltip("Driftely Wallpaper")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
            "pause" => {
                let _ = PlasmaController::set_paused(None, true);
                let _ = app.emit("driftely://tray-pause", true);
            }
            "resume" => {
                let _ = PlasmaController::set_paused(None, false);
                let _ = app.emit("driftely://tray-pause", false);
            }
            "quit" => {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(guard) = state.daemon.lock() {
                        if let Some(handle) = guard.as_ref() {
                            handle.shutdown();
                        }
                    }
                }
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}

fn main() {
    let paths = DriftelyPaths::resolve();
    let store = DriftelyStore::new(paths.clone());
    let start_minimized = std::env::args().any(|a| a == "--minimized" || a == "--background");

    tauri::Builder::default()
        .manage(AppState {
            paths: paths.clone(),
            store,
            daemon: Mutex::new(None),
        })
        .setup(move |app| {
            let state = app.state::<AppState>();
            if let Ok(cfg) = state.store.load_config() {
                if cfg.autostart {
                    let exe = std::env::current_exe().ok();
                    let _ = sync_autostart_desktop_entry(true, exe.as_deref());
                }
            }

            let daemon_handle = spawn_daemon(paths.clone());
            if let Ok(mut guard) = state.daemon.lock() {
                *guard = Some(daemon_handle);
            }

            let tray_ok = match build_tray(app.handle()) {
                Ok(()) => true,
                Err(err) => {
                    eprintln!("Avertissement tray icon : {err}");
                    false
                }
            };

            if !start_minimized || !tray_ok {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.app_handle().state::<AppState>();
                let minimize = state
                    .store
                    .load_config()
                    .map(|c| c.minimize_to_tray)
                    .unwrap_or(true);
                if minimize {
                    api.prevent_close();
                    let _ = window.hide();
                } else if let Ok(guard) = state.daemon.lock() {
                    if let Some(handle) = guard.as_ref() {
                        handle.shutdown();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            list_screens,
            browse_local_paths,
            import_local_files,
            pick_media_files,
            adapt_wallpaper_to_screen,
            import_url_media,
            apply_wallpaper,
            update_live_controls,
            set_manual_pause,
            remove_wallpaper,
            update_settings,
            restore_wallpapers_now,
            install_kde_plugins,
        ])
        .run(tauri::generate_context!())
        .expect("erreur fatale lors du lancement de Driftely UI");
}
