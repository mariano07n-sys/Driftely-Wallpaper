use crate::error::{DriftelyError, Result};
use crate::models::{WallpaperItem, WallpaperKind, WallpaperSourceOrigin};
use crate::paths::DriftelyPaths;
use chrono::Utc;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use uuid::Uuid;
use walkdir::WalkDir;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MediaMetadata {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_secs: Option<f64>,
    pub codec: Option<String>,
    pub fps: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct FfprobeOutput {
    #[serde(default)]
    streams: Vec<FfprobeStream>,
    format: Option<FfprobeFormat>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
    r_frame_rate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    duration: Option<String>,
}

/// Detects wallpaper type from file extension or directory (`index.html`).
pub fn detect_kind_from_path(path: &Path) -> Result<WallpaperKind> {
    if path.is_dir() {
        if path.join("index.html").exists() || path.join("index.htm").exists() {
            return Ok(WallpaperKind::Web);
        }
        return Err(DriftelyError::UnsupportedMedia(format!(
            "dossier sans index.html : {}",
            path.display()
        )));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "mp4" | "webm" | "mkv" | "mov" | "avi" | "m4v" | "ogv" | "gif" | "ts" | "mts"
        | "m2ts" | "flv" | "wmv" | "mpg" | "mpeg" | "3gp" => Ok(WallpaperKind::Video),
        "html" | "htm" | "zip" => Ok(WallpaperKind::Web),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" => Ok(WallpaperKind::Image),
        _ => Err(DriftelyError::UnsupportedMedia(path.display().to_string())),
    }
}

/// Parses `ffprobe -print_format json` output into `MediaMetadata`.
pub fn parse_ffprobe_output(raw_json: &str) -> Result<MediaMetadata> {
    let parsed: FfprobeOutput = serde_json::from_str(raw_json)?;
    let video_stream = parsed
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("video"))
        .or_else(|| parsed.streams.first());

    let duration_secs = parsed
        .format
        .and_then(|f| f.duration)
        .and_then(|d| d.parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d > 0.0);

    let fps = video_stream
        .and_then(|s| {
            s.avg_frame_rate
                .as_deref()
                .and_then(parse_frame_rate)
                .or_else(|| s.r_frame_rate.as_deref().and_then(parse_frame_rate))
        });

    Ok(MediaMetadata {
        width: video_stream.and_then(|s| s.width),
        height: video_stream.and_then(|s| s.height),
        duration_secs,
        codec: video_stream.and_then(|s| s.codec_name.clone()),
        fps,
    })
}

fn parse_frame_rate(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "0/0" {
        return None;
    }
    if let Some((num_s, den_s)) = trimmed.split_once('/') {
        let num = num_s.parse::<f64>().ok()?;
        let den = den_s.parse::<f64>().ok()?;
        if den > 0.0 && num > 0.0 {
            let val = num / den;
            return val.is_finite().then_some(val);
        }
        return None;
    }
    let val = trimmed.parse::<f64>().ok()?;
    (val.is_finite() && val > 0.0).then_some(val)
}

/// Runs `ffprobe` on a local media file; returns empty metadata if `ffprobe` is unavailable.
pub fn probe_media(path: &Path) -> MediaMetadata {
    let Ok(output) = Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()
    else {
        return MediaMetadata::default();
    };

    if !output.status.success() {
        return MediaMetadata::default();
    }

    String::from_utf8(output.stdout)
        .ok()
        .and_then(|s| parse_ffprobe_output(&s).ok())
        .unwrap_or_default()
}

/// Generates a 480px wide PNG thumbnail using `ffmpeg`.
pub fn generate_thumbnail(source_path: &Path, dest_png: &Path) -> Result<bool> {
    if let Some(parent) = dest_png.parent() {
        fs::create_dir_all(parent)?;
    }

    for seek in ["00:00:01", "00:00:00"] {
        let output = Command::new("ffmpeg")
            .args(["-y", "-ss", seek, "-i"])
            .arg(source_path)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale='min(640,iw)':-2",
                "-update",
                "1",
            ])
            .arg(dest_png)
            .output();

        match output {
            Ok(out) if out.status.success() && dest_png.exists() => return Ok(true),
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(DriftelyError::MissingTool("ffmpeg".into()));
            }
            Err(e) => return Err(DriftelyError::Io(e)),
        }
    }

    Ok(false)
}

/// Imports a local video, image, HTML file, HTML directory, or `.zip` HTML wallpaper bundle.
pub fn import_local_path(
    paths: &DriftelyPaths,
    input: &Path,
    copy_into_library: bool,
) -> Result<WallpaperItem> {
    if !input.exists() {
        return Err(DriftelyError::NotFound(input.display().to_string()));
    }
    paths.ensure_dirs()?;

    let id = Uuid::new_v4().to_string();
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "zip" {
        return import_html_zip(paths, input, &id);
    }

    let kind = detect_kind_from_path(input)?;
    let title = input
        .file_stem()
        .or_else(|| input.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("Wallpaper")
        .to_string();

    let (resolved_source, origin) = if input.is_dir() {
        let entry = if copy_into_library {
            let dest_dir = paths.wallpapers_dir.join(&id);
            copy_dir_recursive(input, &dest_dir)?;
            find_html_entry(&dest_dir)?
        } else {
            find_html_entry(input)?
        };
        (entry, WallpaperSourceOrigin::HtmlBundle)
    } else if copy_into_library {
        let file_name = if ext.is_empty() {
            id.clone()
        } else {
            format!("{id}.{ext}")
        };
        let dest_file = paths.wallpapers_dir.join(file_name);
        fs::copy(input, &dest_file)?;
        (dest_file, WallpaperSourceOrigin::LocalFile)
    } else {
        (input.canonicalize()?, WallpaperSourceOrigin::LocalFile)
    };

    finalize_local_item(paths, id, title, kind, origin, &resolved_source, None)
}

pub(crate) fn finalize_local_item(
    paths: &DriftelyPaths,
    id: String,
    title: String,
    kind: WallpaperKind,
    origin: WallpaperSourceOrigin,
    resolved_source: &Path,
    original_url: Option<String>,
) -> Result<WallpaperItem> {
    let metadata = if kind == WallpaperKind::Video || kind == WallpaperKind::Image {
        probe_media(resolved_source)
    } else {
        MediaMetadata::default()
    };

    let thumbnail_path = if kind == WallpaperKind::Video || kind == WallpaperKind::Image {
        let thumb = paths.thumbnails_dir.join(format!("{id}.png"));
        match generate_thumbnail(resolved_source, &thumb) {
            Ok(true) => Some(thumb.to_string_lossy().to_string()),
            _ => None,
        }
    } else {
        None
    };

    Ok(WallpaperItem {
        id,
        title,
        kind,
        origin,
        source: resolved_source.to_string_lossy().to_string(),
        original_url,
        thumbnail_path,
        width: metadata.width,
        height: metadata.height,
        duration_secs: metadata.duration_secs,
        codec: metadata.codec,
        fps: metadata.fps,
        created_at: Utc::now(),
    })
}

fn import_html_zip(paths: &DriftelyPaths, zip_path: &Path, id: &str) -> Result<WallpaperItem> {
    let dest_dir = paths.wallpapers_dir.join(id);
    fs::create_dir_all(&dest_dir)?;

    let status = Command::new("unzip")
        .args(["-oq"])
        .arg(zip_path)
        .arg("-d")
        .arg(&dest_dir)
        .status();

    match status {
        Ok(st) if st.success() => {}
        Ok(st) => {
            let _ = fs::remove_dir_all(&dest_dir);
            return Err(DriftelyError::ExternalCommand {
                tool: "unzip".into(),
                message: format!("code de sortie {st}"),
            });
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let _ = fs::remove_dir_all(&dest_dir);
            return Err(DriftelyError::MissingTool("unzip".into()));
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&dest_dir);
            return Err(DriftelyError::Io(e));
        }
    }

    let html_entry = find_html_entry(&dest_dir)?;
    let title = zip_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Web Wallpaper")
        .to_string();

    finalize_local_item(
        paths,
        id.to_string(),
        title,
        WallpaperKind::Web,
        WallpaperSourceOrigin::HtmlBundle,
        &html_entry,
        None,
    )
}

fn find_html_entry(dir: &Path) -> Result<PathBuf> {
    for candidate in ["index.html", "index.htm"] {
        let direct = dir.join(candidate);
        if direct.exists() {
            return Ok(direct);
        }
    }
    for entry in WalkDir::new(dir).max_depth(3).into_iter().flatten() {
        if entry.file_type().is_file() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name == "index.html" || name == "index.htm" {
                return Ok(entry.path().to_path_buf());
            }
        }
    }
    Err(DriftelyError::UnsupportedMedia(format!(
        "aucun index.html trouvé dans {}",
        dir.display()
    )))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    for entry in WalkDir::new(src).into_iter().flatten() {
        let rel = entry.path().strip_prefix(src).unwrap_or(entry.path());
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ffprobe_json() {
        let sample = r#"{
            "streams": [
                {"codec_type": "audio"},
                {"codec_type": "video", "codec_name": "h264", "width": 2560, "height": 1440, "avg_frame_rate": "60/1"}
            ],
            "format": {"duration": "24.750000"}
        }"#;
        let meta = parse_ffprobe_output(sample).unwrap();
        assert_eq!(meta.width, Some(2560));
        assert_eq!(meta.height, Some(1440));
        assert_eq!(meta.duration_secs, Some(24.75));
        assert_eq!(meta.codec.as_deref(), Some("h264"));
        assert_eq!(meta.fps, Some(60.0));
    }

    #[test]
    fn detects_media_kinds() {
        assert_eq!(
            detect_kind_from_path(Path::new("loop.mp4")).unwrap(),
            WallpaperKind::Video
        );
        assert_eq!(
            detect_kind_from_path(Path::new("shader.html")).unwrap(),
            WallpaperKind::Web
        );
        assert_eq!(
            detect_kind_from_path(Path::new("frame.webp")).unwrap(),
            WallpaperKind::Image
        );
        assert!(detect_kind_from_path(Path::new("notes.txt")).is_err());
    }
}
