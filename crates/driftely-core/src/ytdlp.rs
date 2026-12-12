use crate::error::{DriftelyError, Result};
use crate::media::finalize_local_item;
use crate::models::{UrlImportMode, WallpaperItem, WallpaperKind, WallpaperSourceOrigin};
use crate::paths::DriftelyPaths;
use chrono::Utc;
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use url::Url;
use uuid::Uuid;

/// Progress notification emitted while `yt-dlp` downloads or resolves a URL.
#[derive(Debug, Clone)]
pub struct ImportProgress {
    pub percent: Option<f32>,
    pub stage: String,
}

/// Parses a `yt-dlp --newline` stdout line to extract percentage progress if present.
pub fn parse_ytdlp_progress(line: &str) -> Option<f32> {
    let trimmed = line.trim();
    if !trimmed.starts_with("[download]") {
        return None;
    }
    for token in trimmed.split_whitespace() {
        if let Some(raw_num) = token.strip_suffix('%') {
            if let Ok(val) = raw_num.parse::<f32>() {
                return Some(val.clamp(0.0, 100.0));
            }
        }
    }
    None
}

/// Validates that an input string is a well-formed HTTP/HTTPS URL.
pub fn validate_http_url(raw: &str) -> Result<Url> {
    let parsed = Url::parse(raw.trim()).map_err(|_| DriftelyError::InvalidUrl(raw.to_string()))?;
    match parsed.scheme() {
        "http" | "https" => Ok(parsed),
        _ => Err(DriftelyError::InvalidUrl(raw.to_string())),
    }
}

/// Imports a URL as a downloaded video (`yt-dlp`), resolved stream (`yt-dlp -g`), or Web/HTML wallpaper.
pub async fn import_url(
    paths: &DriftelyPaths,
    raw_url: &str,
    mode: UrlImportMode,
    quality: &str,
    progress_tx: Option<mpsc::UnboundedSender<ImportProgress>>,
) -> Result<WallpaperItem> {
    let url = validate_http_url(raw_url)?;
    paths.ensure_dirs()?;
    let id = Uuid::new_v4().to_string();

    match mode {
        UrlImportMode::WebPage => {
            let title = url
                .host_str()
                .map(|h| format!("Web — {h}"))
                .unwrap_or_else(|| "Fond Web".to_string());

            Ok(WallpaperItem {
                id,
                title,
                kind: WallpaperKind::Web,
                origin: WallpaperSourceOrigin::RemoteUrl,
                source: url.to_string(),
                original_url: Some(url.to_string()),
                thumbnail_path: None,
                width: None,
                height: None,
                duration_secs: None,
                codec: None,
                fps: None,
                created_at: Utc::now(),
            })
        }
        UrlImportMode::Stream => {
            emit_progress(&progress_tx, None, "Résolution du flux via yt-dlp...");
            let title = fetch_ytdlp_title(url.as_str()).await.unwrap_or_else(|| {
                url.host_str().unwrap_or("Flux vidéo").to_string()
            });

            let output = Command::new("yt-dlp")
                .args(["-g", "--no-playlist", "-f", "best[ext=mp4]/best"])
                .arg(url.as_str())
                .output()
                .await
                .map_err(|e| map_ytdlp_spawn_err(e))?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(DriftelyError::ExternalCommand {
                    tool: "yt-dlp".into(),
                    message: stderr,
                });
            }

            let resolved = String::from_utf8_lossy(&output.stdout)
                .lines()
                .find(|l| !l.trim().is_empty())
                .map(|l| l.trim().to_string())
                .ok_or_else(|| DriftelyError::ExternalCommand {
                    tool: "yt-dlp".into(),
                    message: "aucune URL de flux retournée".into(),
                })?;

            Ok(WallpaperItem {
                id,
                title,
                kind: WallpaperKind::Video,
                origin: WallpaperSourceOrigin::RemoteUrl,
                source: resolved,
                original_url: Some(url.to_string()),
                thumbnail_path: None,
                width: None,
                height: None,
                duration_secs: None,
                codec: None,
                fps: None,
                created_at: Utc::now(),
            })
        }
        UrlImportMode::Download => {
            emit_progress(&progress_tx, Some(0.0), "Récupération des informations...");
            let title = fetch_ytdlp_title(url.as_str())
                .await
                .unwrap_or_else(|| format!("YouTube {id}"));

            let template = paths
                .wallpapers_dir
                .join(format!("{id}.%(ext)s"))
                .to_string_lossy()
                .to_string();

            let mut child = Command::new("yt-dlp")
                .args([
                    "--newline",
                    "--no-playlist",
                    "-f",
                    quality,
                    "--merge-output-format",
                    "mp4",
                    "-o",
                    &template,
                    "--print",
                    "after_move:filepath",
                ])
                .arg(url.as_str())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(map_ytdlp_spawn_err)?;

            let stdout = child.stdout.take().expect("stdout piped");
            let stderr = child.stderr.take().expect("stderr piped");

            let stderr_task = tokio::spawn(async move {
                let mut reader = BufReader::new(stderr).lines();
                let mut lines = Vec::new();
                while let Ok(Some(line)) = reader.next_line().await {
                    lines.push(line);
                }
                lines.join("\n")
            });

            let mut reader = BufReader::new(stdout).lines();
            let mut downloaded_path: Option<PathBuf> = None;

            while let Ok(Some(line)) = reader.next_line().await {
                if let Some(pct) = parse_ytdlp_progress(&line) {
                    emit_progress(
                        &progress_tx,
                        Some(pct),
                        &format!("Téléchargement ({pct:.0}%)..."),
                    );
                } else if !line.starts_with('[') && !line.trim().is_empty() {
                    let candidate = PathBuf::from(line.trim());
                    if candidate.exists() {
                        downloaded_path = Some(candidate);
                    }
                }
            }

            let status = child.wait().await?;
            let stderr_text = stderr_task.await.unwrap_or_default();

            if !status.success() {
                return Err(DriftelyError::ExternalCommand {
                    tool: "yt-dlp".into(),
                    message: if stderr_text.is_empty() {
                        format!("code de sortie {status}")
                    } else {
                        stderr_text
                    },
                });
            }

            let final_path = downloaded_path.ok_or_else(|| DriftelyError::ExternalCommand {
                tool: "yt-dlp".into(),
                message: "fichier téléchargé introuvable après exécution".into(),
            })?;

            emit_progress(&progress_tx, Some(100.0), "Génération de la miniature...");
            finalize_local_item(
                paths,
                id,
                title,
                WallpaperKind::Video,
                WallpaperSourceOrigin::YouTubeDownload,
                &final_path,
                Some(url.to_string()),
            )
        }
    }
}

async fn fetch_ytdlp_title(url: &str) -> Option<String> {
    let output = Command::new("yt-dlp")
        .args(["--no-playlist", "--get-title"])
        .arg(url)
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout)
        .ok()
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
        .filter(|s| !s.is_empty())
}

fn emit_progress(
    tx: &Option<mpsc::UnboundedSender<ImportProgress>>,
    percent: Option<f32>,
    stage: &str,
) {
    if let Some(sender) = tx {
        let _ = sender.send(ImportProgress {
            percent,
            stage: stage.to_string(),
        });
    }
}

fn map_ytdlp_spawn_err(err: std::io::Error) -> DriftelyError {
    if err.kind() == std::io::ErrorKind::NotFound {
        DriftelyError::MissingTool("yt-dlp".into())
    } else {
        DriftelyError::Io(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ytdlp_percentage_lines() {
        assert_eq!(
            parse_ytdlp_progress("[download]  47.2% of ~  21.40MiB at    2.14MiB/s ETA 00:05"),
            Some(47.2)
        );
        assert_eq!(
            parse_ytdlp_progress("[download] 100% of   15.00MiB in 00:00:02"),
            Some(100.0)
        );
        assert_eq!(parse_ytdlp_progress("[Merger] Merging formats"), None);
    }

    #[test]
    fn validates_http_urls() {
        assert!(validate_http_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ").is_ok());
        assert!(validate_http_url("file:///etc/passwd").is_err());
        assert!(validate_http_url("not a url").is_err());
    }
}
