use anyhow::{Result, anyhow};
use clap::{Parser, Subcommand, ValueEnum};
use driftely_core::media::import_local_path;
use driftely_core::ytdlp::{ImportProgress, import_url};
use driftely_core::{
    AdaptProgress, DriftelyPaths, DriftelyStore, FillMode, ScreenAssignment, SystemSignals,
    UrlImportMode, VideoAdaptStrategy, WallpaperItem,
};
use driftely_kde::{
    PlasmaController, install_kpackages, resolve_repo_kwin_script_dir,
    resolve_repo_wallpaper_dir, spawn_daemon, sync_autostart_desktop_entry,
};
use std::path::PathBuf;
use tokio::sync::mpsc;

#[derive(Debug, Parser)]
#[command(
    name = "driftely",
    version,
    about = "Gestionnaire de fonds d'écran vidéo et web pour KDE Plasma 6"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Installe ou met à jour le plugin Plasma/Wallpaper et le script KWin 6
    InstallPlugin {
        #[arg(long)]
        wallpaper_dir: Option<PathBuf>,
        #[arg(long)]
        kwin_script_dir: Option<PathBuf>,
    },
    /// Liste les écrans KDE Plasma détectés
    Screens {
        #[arg(long)]
        json: bool,
    },
    /// Gère la bibliothèque locale de fonds d'écran
    Library {
        #[command(subcommand)]
        action: LibraryAction,
    },
    /// Importe un fichier local (vidéo, image, HTML, dossier ou ZIP)
    Import {
        path: PathBuf,
        #[arg(long, default_value_t = false)]
        copy: bool,
    },
    /// Importe une vidéo YouTube / URL ou une page Web
    ImportUrl {
        url: String,
        #[arg(long, value_enum, default_value_t = CliUrlMode::Download)]
        mode: CliUrlMode,
    },
    /// Applique un fond d'écran (ID de bibliothèque ou chemin local)
    Set {
        target: String,
        #[arg(long, default_value = "all")]
        screen: String,
        #[arg(long, value_enum)]
        fill: Option<CliFillMode>,
        #[arg(long)]
        volume: Option<u8>,
        #[arg(long)]
        mute: Option<bool>,
        #[arg(long)]
        speed: Option<f64>,
        #[arg(long)]
        interactive: Option<bool>,
    },
    /// Met en pause la lecture
    Pause {
        #[arg(long, default_value = "all")]
        screen: String,
    },
    /// Reprend la lecture
    Resume {
        #[arg(long, default_value = "all")]
        screen: String,
    },
    /// Restaure les fonds d'écran enregistrés sur les écrans Plasma
    Restore,
    /// Adapte une vidéo au format/résolution de l'écran du PC via ffmpeg
    Adapt {
        target: String,
        #[arg(long, default_value = "all")]
        screen: String,
        #[arg(long, value_enum, default_value_t = CliAdaptStrategy::Auto)]
        strategy: CliAdaptStrategy,
    },
    /// Active ou désactive le lancement automatique au démarrage de KDE
    Autostart {
        #[arg(long, conflicts_with = "disable")]
        enable: bool,
        #[arg(long, conflicts_with = "enable")]
        disable: bool,
    },
    /// Lance le daemon de pause intelligente (KWin, batterie, verrouillage)
    Daemon,
}

#[derive(Debug, Subcommand)]
enum LibraryAction {
    List {
        #[arg(long)]
        json: bool,
    },
    Remove {
        id: String,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliUrlMode {
    Download,
    Stream,
    Web,
}

impl From<CliUrlMode> for UrlImportMode {
    fn from(value: CliUrlMode) -> Self {
        match value {
            CliUrlMode::Download => UrlImportMode::Download,
            CliUrlMode::Stream => UrlImportMode::Stream,
            CliUrlMode::Web => UrlImportMode::WebPage,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliFillMode {
    Stretch,
    Fit,
    Crop,
    BlurFit,
    Adaptive,
}

impl From<CliFillMode> for FillMode {
    fn from(value: CliFillMode) -> Self {
        match value {
            CliFillMode::Stretch => FillMode::Stretch,
            CliFillMode::Fit => FillMode::Fit,
            CliFillMode::Crop => FillMode::Crop,
            CliFillMode::BlurFit => FillMode::BlurFit,
            CliFillMode::Adaptive => FillMode::Adaptive,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliAdaptStrategy {
    Auto,
    BlurFill,
    CropFill,
    FitPad,
    Stretch,
    Optimize,
}

impl From<CliAdaptStrategy> for VideoAdaptStrategy {
    fn from(value: CliAdaptStrategy) -> Self {
        match value {
            CliAdaptStrategy::Auto => VideoAdaptStrategy::Auto,
            CliAdaptStrategy::BlurFill => VideoAdaptStrategy::BlurFill,
            CliAdaptStrategy::CropFill => VideoAdaptStrategy::CropFill,
            CliAdaptStrategy::FitPad => VideoAdaptStrategy::FitPad,
            CliAdaptStrategy::Stretch => VideoAdaptStrategy::Stretch,
            CliAdaptStrategy::Optimize => VideoAdaptStrategy::OptimizeCodec,
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let paths = DriftelyPaths::resolve();
    let store = DriftelyStore::new(paths.clone());

    match cli.command {
        Commands::InstallPlugin {
            wallpaper_dir,
            kwin_script_dir,
        } => {
            let wp = wallpaper_dir
                .or_else(resolve_repo_wallpaper_dir)
                .ok_or_else(|| anyhow!("dossier plasma-wallpaper introuvable"))?;
            let kw = kwin_script_dir.or_else(resolve_repo_kwin_script_dir);
            install_kpackages(&wp, kw.as_deref())?;
            let cfg = store.load_config()?;
            if cfg.autostart {
                let _ = sync_autostart_desktop_entry(true, None);
            }
            println!("Plugin Driftely installé avec succès depuis {}", wp.display());
        }
        Commands::Screens { json } => {
            let screens = PlasmaController::list_screens()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&screens)?);
            } else if screens.is_empty() {
                println!("Aucun écran Plasma détecté.");
            } else {
                for s in screens {
                    println!(
                        "Écran {} ({}x{}) | plugin={} | type={} | paused={} | source={}",
                        s.screen,
                        s.width,
                        s.height,
                        s.wallpaper_plugin,
                        s.wallpaper_type,
                        s.paused,
                        s.media_source
                    );
                }
            }
        }
        Commands::Library { action } => match action {
            LibraryAction::List { json } => {
                let manifest = store.load_library()?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&manifest.items)?);
                } else if manifest.items.is_empty() {
                    println!("La bibliothèque Driftely est vide.");
                } else {
                    for item in manifest.items {
                        println!("{} | {:?} | {} | {}", item.id, item.kind, item.title, item.source);
                    }
                }
            }
            LibraryAction::Remove { id } => {
                if store.remove_item(&id)? {
                    println!("Élément supprimé : {id}");
                } else {
                    println!("Élément introuvable : {id}");
                }
            }
        },
        Commands::Import { path, copy } => {
            let item = import_local_path(&paths, &path, copy)?;
            store.upsert_item(item.clone())?;
            println!("Importé : {} (id={})", item.title, item.id);
        }
        Commands::ImportUrl { url, mode } => {
            let cfg = store.load_config()?;
            let (tx, mut rx) = mpsc::unbounded_channel::<ImportProgress>();
            let printer = tokio::spawn(async move {
                while let Some(evt) = rx.recv().await {
                    println!("{}", evt.stage);
                }
            });
            let item = import_url(&paths, &url, mode.into(), &cfg.download_quality, Some(tx)).await?;
            let _ = printer.await;
            store.upsert_item(item.clone())?;
            println!("Importé : {} (id={})", item.title, item.id);
        }
        Commands::Set {
            target,
            screen,
            fill,
            volume,
            mute,
            speed,
            interactive,
        } => {
            let mut cfg = store.load_config()?;
            let manifest = store.load_library()?;

            let item: WallpaperItem = if let Some(found) =
                manifest.items.iter().find(|i| i.id == target)
            {
                found.clone()
            } else {
                let imported = import_local_path(&paths, &PathBuf::from(&target), false)?;
                store.upsert_item(imported.clone())?;
                imported
            };

            let base = cfg.active_assignments.get(&screen);
            let mut assignment = ScreenAssignment::from_item(&item, &screen, base);
            if let Some(f) = fill {
                assignment.fill_mode = f.into();
            }
            if let Some(v) = volume {
                assignment.volume = f64::from(v.min(100)) / 100.0;
            }
            if let Some(m) = mute {
                assignment.muted = m;
            }
            if let Some(s) = speed {
                assignment.playback_rate = s.clamp(0.25, 4.0);
            }
            if let Some(i) = interactive {
                assignment.web_interactive = i;
            }
            assignment.manual_paused = false;

            let target_idx = parse_screen_target(&screen)?;
            PlasmaController::apply_assignment(target_idx, &assignment)?;
            cfg.active_assignments.insert(screen.clone(), assignment);
            store.save_config(&cfg)?;
            if cfg.autostart {
                let _ = sync_autostart_desktop_entry(true, None);
            }
            println!("Fond d'écran appliqué ({}) sur écran '{}'.", item.title, screen);
        }
        Commands::Pause { screen } => {
            set_manual_pause(&store, &screen, true)?;
            println!("Lecture mise en pause sur '{screen}'.");
        }
        Commands::Resume { screen } => {
            set_manual_pause(&store, &screen, false)?;
            println!("Lecture reprise sur '{screen}'.");
        }
        Commands::Restore => {
            let cfg = store.load_config()?;
            let restored =
                PlasmaController::restore_saved_wallpapers(&cfg, &SystemSignals::default())?;
            println!("Restauration terminée ({restored} écran(s) mis à jour).");
        }
        Commands::Adapt {
            target,
            screen,
            strategy,
        } => {
            let manifest = store.load_library()?;
            let item: WallpaperItem = if let Some(found) =
                manifest.items.iter().find(|i| i.id == target)
            {
                found.clone()
            } else {
                let imported = import_local_path(&paths, &PathBuf::from(&target), false)?;
                store.upsert_item(imported.clone())?;
                imported
            };

            let screens = PlasmaController::list_screens()?;
            let target_idx = parse_screen_target(&screen)?;
            let selected_screen = match target_idx {
                Some(idx) => screens.iter().find(|s| s.screen == idx),
                None => screens.first(),
            }
            .ok_or_else(|| anyhow!("aucun écran Plasma cible détecté pour '{screen}'"))?;

            let (tx, mut rx) = mpsc::unbounded_channel::<AdaptProgress>();
            let printer = tokio::spawn(async move {
                while let Some(evt) = rx.recv().await {
                    println!("{}", evt.stage);
                }
            });
            let adapted = driftely_core::adapt_video_for_screen(
                &paths,
                &item,
                selected_screen.width.max(320) as u32,
                selected_screen.height.max(240) as u32,
                strategy.into(),
                Some(tx),
            )
            .await?;
            let _ = printer.await;
            store.upsert_item(adapted.clone())?;
            println!("Vidéo adaptée : {} (id={})", adapted.title, adapted.id);
        }
        Commands::Autostart { enable, disable } => {
            let mut cfg = store.load_config()?;
            let next = if enable {
                true
            } else if disable {
                false
            } else {
                cfg.autostart
            };
            cfg.autostart = next;
            store.save_config(&cfg)?;
            let path = sync_autostart_desktop_entry(next, None)?;
            println!(
                "Lancement automatique au démarrage {} ({}).",
                if next { "activé" } else { "désactivé" },
                path.display()
            );
        }
        Commands::Daemon => {
            println!("Daemon Driftely KDE démarré (Ctrl+C pour quitter)...");
            let handle = spawn_daemon(paths);
            tokio::signal::ctrl_c().await?;
            handle.shutdown();
        }
    }

    Ok(())
}

fn parse_screen_target(raw: &str) -> Result<Option<i32>> {
    if raw.eq_ignore_ascii_case("all") {
        Ok(None)
    } else {
        let idx: i32 = raw
            .parse()
            .map_err(|_| anyhow!("cible écran invalide '{raw}' (attendu: entier ou 'all')"))?;
        Ok(Some(idx))
    }
}

fn set_manual_pause(store: &DriftelyStore, screen: &str, paused: bool) -> Result<()> {
    let target_idx = parse_screen_target(screen)?;
    PlasmaController::set_paused(target_idx, paused)?;
    let mut cfg = store.load_config()?;
    if let Some(assignment) = cfg.active_assignments.get_mut(screen) {
        assignment.manual_paused = paused;
        store.save_config(&cfg)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_screen_target_variants() {
        assert_eq!(parse_screen_target("all").unwrap(), None);
        assert_eq!(parse_screen_target("0").unwrap(), Some(0));
        assert!(parse_screen_target("invalid").is_err());
    }
}
