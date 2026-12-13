use crate::error::Result;
use crate::models::{AppConfig, LibraryManifest, ScreenAssignment, WallpaperItem};
use crate::paths::DriftelyPaths;
use std::fs;
use std::path::Path;
use uuid::Uuid;

/// Handles atomic read/write persistence for configuration and wallpaper library.
#[derive(Debug, Clone)]
pub struct DriftelyStore {
    paths: DriftelyPaths,
}

impl DriftelyStore {
    pub fn new(paths: DriftelyPaths) -> Self {
        Self { paths }
    }

    pub fn paths(&self) -> &DriftelyPaths {
        &self.paths
    }

    pub fn load_config(&self) -> Result<AppConfig> {
        if !self.paths.config_file.exists() {
            return Ok(AppConfig::default());
        }
        let raw = fs::read_to_string(&self.paths.config_file)?;
        Ok(toml::from_str(&raw)?)
    }

    pub fn save_config(&self, config: &AppConfig) -> Result<()> {
        self.paths.ensure_dirs()?;
        let body = toml::to_string_pretty(config)?;
        atomic_write(&self.paths.config_file, body.as_bytes())
    }

    pub fn load_library(&self) -> Result<LibraryManifest> {
        if !self.paths.library_file.exists() {
            return Ok(LibraryManifest::default());
        }
        let raw = fs::read_to_string(&self.paths.library_file)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn save_library(&self, manifest: &LibraryManifest) -> Result<()> {
        self.paths.ensure_dirs()?;
        let body = serde_json::to_string_pretty(manifest)?;
        atomic_write(&self.paths.library_file, body.as_bytes())
    }

    /// Inserts or replaces a wallpaper entry by ID and persists the manifest.
    pub fn upsert_item(&self, item: WallpaperItem) -> Result<LibraryManifest> {
        let mut manifest = self.load_library()?;
        if let Some(existing) = manifest.items.iter_mut().find(|entry| entry.id == item.id) {
            *existing = item;
        } else {
            manifest.items.insert(0, item);
        }
        self.save_library(&manifest)?;
        Ok(manifest)
    }

    /// Removes a wallpaper from the manifest and deletes managed assets inside `wallpapers_dir` / `thumbnails_dir`.
    pub fn remove_item(&self, id: &str) -> Result<bool> {
        let mut manifest = self.load_library()?;
        let Some(pos) = manifest.items.iter().position(|entry| entry.id == id) else {
            return Ok(false);
        };
        let removed = manifest.items.remove(pos);
        self.save_library(&manifest)?;

        if let Some(thumb) = removed.thumbnail_path {
            let thumb_path = Path::new(&thumb);
            if thumb_path.starts_with(&self.paths.thumbnails_dir) && thumb_path.exists() {
                let _ = fs::remove_file(thumb_path);
            }
        }
        let source_path = Path::new(&removed.source);
        if source_path.starts_with(&self.paths.wallpapers_dir) && source_path.exists() {
            if source_path.is_dir() {
                let _ = fs::remove_dir_all(source_path);
            } else {
                let _ = fs::remove_file(source_path);
            }
        }
        Ok(true)
    }

    /// Saves a screen assignment in `config.toml` under its target key (`"all"`, `"0"`, ...).
    pub fn save_assignment(&self, assignment: ScreenAssignment) -> Result<AppConfig> {
        let mut config = self.load_config()?;
        config
            .active_assignments
            .insert(assignment.screen_target.clone(), assignment);
        self.save_config(&config)?;
        Ok(config)
    }
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("driftely"),
        Uuid::new_v4()
    ));
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{WallpaperKind, WallpaperSourceOrigin};
    use chrono::Utc;

    #[test]
    fn roundtrip_config_and_library() {
        let root = std::env::temp_dir().join(format!("driftely-store-test-{}", Uuid::new_v4()));
        let paths = DriftelyPaths::from_roots(&root.join("data"), &root.join("cfg"));
        let store = DriftelyStore::new(paths);

        let mut cfg = AppConfig::default();
        cfg.startup_restore = false;
        cfg.autostart = false;
        store.save_config(&cfg).unwrap();
        let loaded_cfg = store.load_config().unwrap();
        assert_eq!(cfg, loaded_cfg);

        let item = WallpaperItem {
            id: "wp-1".into(),
            title: "Cyber Loop".into(),
            kind: WallpaperKind::Video,
            origin: WallpaperSourceOrigin::LocalFile,
            source: "/tmp/video.mp4".into(),
            original_url: None,
            thumbnail_path: None,
            width: Some(1920),
            height: Some(1080),
            duration_secs: Some(12.5),
            codec: Some("h264".into()),
            fps: Some(60.0),
            created_at: Utc::now(),
        };
        let manifest = store.upsert_item(item.clone()).unwrap();
        assert_eq!(manifest.items.len(), 1);
        assert_eq!(manifest.items[0].id, "wp-1");

        assert!(store.remove_item("wp-1").unwrap());
        assert!(!store.remove_item("wp-1").unwrap());
        let _ = fs::remove_dir_all(root);
    }
}
