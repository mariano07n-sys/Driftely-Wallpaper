pub mod adapt;
pub mod error;
pub mod media;
pub mod models;
pub mod paths;
pub mod pause_engine;
pub mod storage;
pub mod ytdlp;

pub use adapt::{
    AdaptProgress, FormatAnalysis, FormatCompatibility, VideoAdaptStrategy,
    adapt_video_for_screen, analyze_format_compatibility, simplify_aspect_ratio,
};
pub use error::{DriftelyError, Result};
pub use models::{
    AppConfig, FillMode, LibraryManifest, PausePolicy, ScreenAssignment, UrlImportMode,
    WallpaperItem, WallpaperKind, WallpaperSourceOrigin,
};
pub use paths::DriftelyPaths;
pub use pause_engine::{EffectivePlayback, PauseEvaluator, PauseReason, SystemSignals};
pub use storage::DriftelyStore;
