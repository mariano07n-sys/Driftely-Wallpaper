use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Kind of wallpaper rendered inside the Plasma plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperKind {
    Video,
    Web,
    Image,
}

impl WallpaperKind {
    /// Returns the string value expected by the Plasma KConfig `WallpaperType` field.
    pub fn as_plasma_str(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Web => "web",
            Self::Image => "image",
        }
    }
}

/// How the wallpaper entry was added to the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperSourceOrigin {
    LocalFile,
    YouTubeDownload,
    RemoteUrl,
    HtmlBundle,
    AdaptedVideo,
}

/// How video or image wallpapers scale inside a monitor frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FillMode {
    Stretch = 0,
    Fit = 1,
    Crop = 2,
    BlurFit = 3,
    #[default]
    Adaptive = 4,
}

impl FillMode {
    pub fn as_i32(self) -> i32 {
        self as i32
    }

    pub fn from_i32(value: i32) -> Self {
        match value {
            0 => Self::Stretch,
            1 => Self::Fit,
            2 => Self::Crop,
            3 => Self::BlurFit,
            _ => Self::Adaptive,
        }
    }
}

/// Import strategy when adding a URL or YouTube link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UrlImportMode {
    Download,
    Stream,
    WebPage,
}

/// Entry stored in the Driftely wallpaper library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WallpaperItem {
    pub id: String,
    pub title: String,
    pub kind: WallpaperKind,
    pub origin: WallpaperSourceOrigin,
    pub source: String,
    pub original_url: Option<String>,
    pub thumbnail_path: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_secs: Option<f64>,
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default)]
    pub fps: Option<f64>,
    pub created_at: DateTime<Utc>,
}

/// Wallpaper playback assignment for a monitor or `"all"`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenAssignment {
    pub screen_target: String,
    pub wallpaper_id: Option<String>,
    pub source: String,
    pub kind: WallpaperKind,
    pub fill_mode: FillMode,
    pub muted: bool,
    pub volume: f64,
    pub playback_rate: f64,
    pub loop_enabled: bool,
    pub web_interactive: bool,
    pub manual_paused: bool,
}

impl Default for ScreenAssignment {
    fn default() -> Self {
        Self {
            screen_target: "all".to_string(),
            wallpaper_id: None,
            source: String::new(),
            kind: WallpaperKind::Video,
            fill_mode: FillMode::Adaptive,
            muted: true,
            volume: 0.0,
            playback_rate: 1.0,
            loop_enabled: true,
            web_interactive: false,
            manual_paused: false,
        }
    }
}

impl ScreenAssignment {
    /// Builds an assignment from a library item while preserving existing playback preferences.
    pub fn from_item(item: &WallpaperItem, screen_target: impl Into<String>, base: Option<&Self>) -> Self {
        let mut assignment = base.cloned().unwrap_or_default();
        assignment.screen_target = screen_target.into();
        assignment.wallpaper_id = Some(item.id.clone());
        assignment.source = item.source.clone();
        assignment.kind = item.kind;
        assignment
    }
}

/// Global rules governing automatic wallpaper pausing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PausePolicy {
    pub pause_on_fullscreen: bool,
    pub pause_on_maximized: bool,
    pub pause_on_battery: bool,
    pub pause_on_screen_lock: bool,
}

impl Default for PausePolicy {
    fn default() -> Self {
        Self {
            pause_on_fullscreen: true,
            pause_on_maximized: false,
            pause_on_battery: false,
            pause_on_screen_lock: true,
        }
    }
}

/// User configuration persisted in `config.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub pause_policy: PausePolicy,
    #[serde(default)]
    pub active_assignments: BTreeMap<String, ScreenAssignment>,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default = "default_true")]
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub startup_restore: bool,
    #[serde(default = "default_download_quality")]
    pub download_quality: String,
}

fn default_true() -> bool {
    true
}

fn default_download_quality() -> String {
    "bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]/best[height<=1080][ext=mp4]/best[height<=1080]/best".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            pause_policy: PausePolicy::default(),
            active_assignments: BTreeMap::new(),
            minimize_to_tray: true,
            autostart: true,
            startup_restore: true,
            download_quality: default_download_quality(),
        }
    }
}

/// Library manifest persisted in `library.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryManifest {
    pub version: u32,
    pub items: Vec<WallpaperItem>,
}

impl Default for LibraryManifest {
    fn default() -> Self {
        Self {
            version: 1,
            items: Vec::new(),
        }
    }
}
