use crate::error::Result;
use std::fs;
use std::path::{Path, PathBuf};

/// XDG paths used by Driftely to store library assets and configuration.
#[derive(Debug, Clone)]
pub struct DriftelyPaths {
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub wallpapers_dir: PathBuf,
    pub thumbnails_dir: PathBuf,
    pub live_dir: PathBuf,
    pub library_file: PathBuf,
    pub config_file: PathBuf,
}

impl DriftelyPaths {
    /// Resolves default XDG paths under the user's home directory.
    pub fn resolve() -> Self {
        let data_base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".local/share"));
        let config_base = dirs::config_dir().unwrap_or_else(|| PathBuf::from(".config"));
        Self::from_roots(&data_base.join("driftely"), &config_base.join("driftely"))
    }

    /// Builds paths from explicit root directories (useful for isolated tests).
    pub fn from_roots(data_dir: &Path, config_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_path_buf(),
            config_dir: config_dir.to_path_buf(),
            wallpapers_dir: data_dir.join("wallpapers"),
            thumbnails_dir: data_dir.join("thumbnails"),
            live_dir: data_dir.join("live"),
            library_file: data_dir.join("library.json"),
            config_file: config_dir.join("config.toml"),
        }
    }

    /// Ensures all required directories exist on disk.
    pub fn ensure_dirs(&self) -> Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        fs::create_dir_all(&self.config_dir)?;
        fs::create_dir_all(&self.wallpapers_dir)?;
        fs::create_dir_all(&self.thumbnails_dir)?;
        fs::create_dir_all(&self.live_dir)?;
        Ok(())
    }
}
