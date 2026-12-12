use crate::error::{DriftelyError, Result};
use crate::media::finalize_local_item;
use crate::models::{FillMode, WallpaperItem, WallpaperKind, WallpaperSourceOrigin};
use crate::paths::DriftelyPaths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use uuid::Uuid;

/// Strategy used when transcoding or fitting a video to the target PC screen format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum VideoAdaptStrategy {
    #[default]
    Auto,
    BlurFill,
    CropFill,
    FitPad,
    Stretch,
    OptimizeCodec,
}

impl VideoAdaptStrategy {
    pub fn label_fr(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::BlurFill => "Fond flouté",
            Self::CropFill => "Recadré",
            Self::FitPad => "Ajusté",
            Self::Stretch => "Étiré",
            Self::OptimizeCodec => "Optimisé",
        }
    }
}

/// Compatibility classification between a media item and a target display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatCompatibility {
    ExactMatch,
    CloseMatch,
    RatioMismatch,
    Unknown,
}

/// Diagnostic comparing a video's native format against a target screen format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormatAnalysis {
    pub compatibility: FormatCompatibility,
    pub video_aspect_label: String,
    pub screen_aspect_label: String,
    pub ratio_delta: Option<f64>,
    pub recommended_fill_mode: FillMode,
    pub recommended_strategy: VideoAdaptStrategy,
    pub needs_transcode: bool,
    pub summary: String,
}

/// Progress update emitted while `ffmpeg` adapts a video to a screen format.
#[derive(Debug, Clone)]
pub struct AdaptProgress {
    pub percent: Option<f32>,
    pub stage: String,
}

/// Returns a human-friendly aspect ratio label (e.g. `"16:9"`, `"21:9"`, `"9:16"`).
pub fn simplify_aspect_ratio(width: u32, height: u32) -> String {
    if width == 0 || height == 0 {
        return "inconnu".to_string();
    }
    let ratio = f64::from(width) / f64::from(height);
    let known: &[(&str, f64)] = &[
        ("16:9", 16.0 / 9.0),
        ("16:10", 16.0 / 10.0),
        ("21:9", 21.0 / 9.0),
        ("32:9", 32.0 / 9.0),
        ("4:3", 4.0 / 3.0),
        ("5:4", 5.0 / 4.0),
        ("3:2", 3.0 / 2.0),
        ("1:1", 1.0),
        ("9:16", 9.0 / 16.0),
        ("10:16", 10.0 / 16.0),
        ("3:4", 3.0 / 4.0),
        ("2:3", 2.0 / 3.0),
    ];
    for (label, target) in known {
        if (ratio - *target).abs() / *target <= 0.035 {
            return (*label).to_string();
        }
    }
    let g = gcd(width, height);
    format!("{}:{}", width / g, height / g)
}

/// Evaluates how well a video matches a PC screen's aspect ratio, resolution, and codec.
pub fn analyze_format_compatibility(
    video_w: Option<u32>,
    video_h: Option<u32>,
    codec: Option<&str>,
    screen_w: u32,
    screen_h: u32,
) -> FormatAnalysis {
    let screen_aspect_label = simplify_aspect_ratio(screen_w, screen_h);
    let heavy_or_legacy_codec = codec.is_some_and(|c| {
        let lower = c.to_ascii_lowercase();
        !matches!(lower.as_str(), "h264" | "avc" | "avc1")
    });

    let (Some(vw), Some(vh)) = (video_w.filter(|w| *w > 0), video_h.filter(|h| *h > 0)) else {
        return FormatAnalysis {
            compatibility: FormatCompatibility::Unknown,
            video_aspect_label: "inconnu".to_string(),
            screen_aspect_label,
            ratio_delta: None,
            recommended_fill_mode: FillMode::Adaptive,
            recommended_strategy: VideoAdaptStrategy::BlurFill,
            needs_transcode: heavy_or_legacy_codec,
            summary: "Dimensions vidéo inconnues — mode adaptatif actif".to_string(),
        };
    };

    if screen_w == 0 || screen_h == 0 {
        return FormatAnalysis {
            compatibility: FormatCompatibility::Unknown,
            video_aspect_label: simplify_aspect_ratio(vw, vh),
            screen_aspect_label,
            ratio_delta: None,
            recommended_fill_mode: FillMode::Adaptive,
            recommended_strategy: VideoAdaptStrategy::OptimizeCodec,
            needs_transcode: heavy_or_legacy_codec,
            summary: "Résolution écran inconnue".to_string(),
        };
    }

    let video_aspect_label = simplify_aspect_ratio(vw, vh);
    let vr = f64::from(vw) / f64::from(vh);
    let sr = f64::from(screen_w) / f64::from(screen_h);
    let delta = (vr / sr).max(sr / vr);
    let oversized = vw > (screen_w * 3) / 2 || vh > (screen_h * 3) / 2;

    if delta <= 1.04 {
        let summary = if oversized || heavy_or_legacy_codec {
            format!(
                "Ratio {video_aspect_label} identique à l'écran ({screen_aspect_label}) • optimisation possible"
            )
        } else {
            format!("Format compatible ({video_aspect_label})")
        };
        FormatAnalysis {
            compatibility: FormatCompatibility::ExactMatch,
            video_aspect_label,
            screen_aspect_label,
            ratio_delta: Some(delta),
            recommended_fill_mode: FillMode::Crop,
            recommended_strategy: if oversized || heavy_or_legacy_codec {
                VideoAdaptStrategy::OptimizeCodec
            } else {
                VideoAdaptStrategy::CropFill
            },
            needs_transcode: oversized || heavy_or_legacy_codec,
            summary,
        }
    } else if delta <= 1.25 {
        FormatAnalysis {
            compatibility: FormatCompatibility::CloseMatch,
            video_aspect_label: video_aspect_label.clone(),
            screen_aspect_label: screen_aspect_label.clone(),
            ratio_delta: Some(delta),
            recommended_fill_mode: FillMode::Crop,
            recommended_strategy: VideoAdaptStrategy::CropFill,
            needs_transcode: oversized || heavy_or_legacy_codec,
            summary: format!(
                "Ratio proche ({video_aspect_label} → {screen_aspect_label}) • recadrage léger auto"
            ),
        }
    } else {
        FormatAnalysis {
            compatibility: FormatCompatibility::RatioMismatch,
            video_aspect_label: video_aspect_label.clone(),
            screen_aspect_label: screen_aspect_label.clone(),
            ratio_delta: Some(delta),
            recommended_fill_mode: FillMode::BlurFit,
            recommended_strategy: VideoAdaptStrategy::BlurFill,
            needs_transcode: true,
            summary: format!(
                "Format différent ({video_aspect_label} → {screen_aspect_label}) • fond flouté recommandé"
            ),
        }
    }
}

/// Resolves `VideoAdaptStrategy::Auto` into a concrete `ffmpeg` strategy for a screen.
pub fn resolve_auto_strategy(
    video_w: Option<u32>,
    video_h: Option<u32>,
    screen_w: u32,
    screen_h: u32,
) -> VideoAdaptStrategy {
    let analysis = analyze_format_compatibility(video_w, video_h, None, screen_w, screen_h);
    match analysis.compatibility {
        FormatCompatibility::ExactMatch | FormatCompatibility::CloseMatch => {
            VideoAdaptStrategy::CropFill
        }
        FormatCompatibility::RatioMismatch | FormatCompatibility::Unknown => {
            VideoAdaptStrategy::BlurFill
        }
    }
}

/// Builds the `ffmpeg` CLI argument list for adapting a video to `(target_w, target_h)`.
pub fn build_ffmpeg_adapt_args(
    input_path: &Path,
    output_path: &Path,
    target_w: u32,
    target_h: u32,
    strategy: VideoAdaptStrategy,
) -> Vec<String> {
    let w = even_dimension(target_w.max(320));
    let h = even_dimension(target_h.max(240));
    let resolved = if strategy == VideoAdaptStrategy::Auto {
        VideoAdaptStrategy::BlurFill
    } else {
        strategy
    };

    let mut args = vec![
        "-y".to_string(),
        "-i".to_string(),
        input_path.to_string_lossy().to_string(),
    ];

    match resolved {
        VideoAdaptStrategy::BlurFill => {
            let filter_complex = format!(
                "[0:v]split=2[bg][fg];\
                 [bg]scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},gblur=sigma=28,eq=brightness=-0.12:saturation=1.1,setsar=1[bgb];\
                 [fg]scale={w}:{h}:force_original_aspect_ratio=decrease,setsar=1[fgb];\
                 [bgb][fgb]overlay=(W-w)/2:(H-h)/2,format=yuv420p[vout]"
            );
            args.extend([
                "-filter_complex".to_string(),
                filter_complex,
                "-map".to_string(),
                "[vout]".to_string(),
                "-map".to_string(),
                "0:a?".to_string(),
            ]);
        }
        VideoAdaptStrategy::CropFill => {
            let vf = format!(
                "scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},setsar=1,format=yuv420p"
            );
            args.extend([
                "-vf".to_string(),
                vf,
                "-map".to_string(),
                "0:v:0".to_string(),
                "-map".to_string(),
                "0:a?".to_string(),
            ]);
        }
        VideoAdaptStrategy::FitPad => {
            let vf = format!(
                "scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=#0b0f17,setsar=1,format=yuv420p"
            );
            args.extend([
                "-vf".to_string(),
                vf,
                "-map".to_string(),
                "0:v:0".to_string(),
                "-map".to_string(),
                "0:a?".to_string(),
            ]);
        }
        VideoAdaptStrategy::Stretch => {
            let vf = format!("scale={w}:{h},setsar=1,format=yuv420p");
            args.extend([
                "-vf".to_string(),
                vf,
                "-map".to_string(),
                "0:v:0".to_string(),
                "-map".to_string(),
                "0:a?".to_string(),
            ]);
        }
        VideoAdaptStrategy::OptimizeCodec | VideoAdaptStrategy::Auto => {
            let vf = format!(
                "scale='min({w},iw)':'min({h},ih)':force_original_aspect_ratio=decrease,scale=trunc(iw/2)*2:trunc(ih/2)*2,setsar=1,format=yuv420p"
            );
            args.extend([
                "-vf".to_string(),
                vf,
                "-map".to_string(),
                "0:v:0".to_string(),
                "-map".to_string(),
                "0:a?".to_string(),
            ]);
        }
    }

    args.extend([
        "-c:v".to_string(),
        "libx264".to_string(),
        "-preset".to_string(),
        "medium".to_string(),
        "-crf".to_string(),
        "19".to_string(),
        "-c:a".to_string(),
        "aac".to_string(),
        "-b:a".to_string(),
        "160k".to_string(),
        "-movflags".to_string(),
        "+faststart".to_string(),
        "-progress".to_string(),
        "pipe:1".to_string(),
        "-nostats".to_string(),
        output_path.to_string_lossy().to_string(),
    ]);

    args
}

/// Transcodes/adapts a local video item to the target PC screen format using `ffmpeg`.
pub async fn adapt_video_for_screen(
    paths: &DriftelyPaths,
    item: &WallpaperItem,
    target_w: u32,
    target_h: u32,
    strategy: VideoAdaptStrategy,
    progress_tx: Option<mpsc::UnboundedSender<AdaptProgress>>,
) -> Result<WallpaperItem> {
    if item.kind != WallpaperKind::Video {
        return Err(DriftelyError::UnsupportedMedia(
            "seules les vidéos peuvent être ré-encodées au format de l'écran".to_string(),
        ));
    }

    let source_path = Path::new(&item.source);
    if !source_path.exists() {
        return Err(DriftelyError::NotFound(item.source.clone()));
    }

    paths.ensure_dirs()?;
    let concrete = if strategy == VideoAdaptStrategy::Auto {
        resolve_auto_strategy(item.width, item.height, target_w, target_h)
    } else {
        strategy
    };

    let w = even_dimension(target_w.max(320));
    let h = even_dimension(target_h.max(240));
    let new_id = Uuid::new_v4().to_string();
    let dest_path = paths.wallpapers_dir.join(format!("{new_id}.mp4"));

    emit_progress(
        &progress_tx,
        Some(0.0),
        &format!("Adaptation au format {w}×{h} ({})...", concrete.label_fr()),
    );

    let args = build_ffmpeg_adapt_args(source_path, &dest_path, w, h, concrete);
    let mut child = Command::new("ffmpeg")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                DriftelyError::MissingTool("ffmpeg".into())
            } else {
                DriftelyError::Io(e)
            }
        })?;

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

    let total_us = item
        .duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .map(|d| d * 1_000_000.0);

    let mut reader = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = reader.next_line().await {
        if let Some(raw_us) = line.strip_prefix("out_time_us=") {
            if let (Ok(cur_us), Some(tot)) = (raw_us.trim().parse::<f64>(), total_us) {
                let pct = ((cur_us / tot) * 100.0).clamp(0.0, 99.0) as f32;
                emit_progress(
                    &progress_tx,
                    Some(pct),
                    &format!("Adaptation {w}×{h} ({pct:.0}%)..."),
                );
            }
        }
    }

    let status = child.wait().await?;
    let stderr_text = stderr_task.await.unwrap_or_default();

    if !status.success() || !dest_path.exists() {
        let _ = fs::remove_file(&dest_path);
        return Err(DriftelyError::ExternalCommand {
            tool: "ffmpeg".into(),
            message: if stderr_text.trim().is_empty() {
                format!("code de sortie {status}")
            } else {
                stderr_text
                    .lines()
                    .rev()
                    .take(6)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n")
            },
        });
    }

    emit_progress(&progress_tx, Some(100.0), "Génération de la miniature...");
    let clean_title = item
        .title
        .split(" (")
        .next()
        .unwrap_or(&item.title)
        .trim();
    let adapted_title = format!("{clean_title} ({w}×{h} • {})", concrete.label_fr());

    finalize_local_item(
        paths,
        new_id,
        adapted_title,
        WallpaperKind::Video,
        WallpaperSourceOrigin::AdaptedVideo,
        &dest_path,
        item.original_url.clone(),
    )
}

fn emit_progress(
    tx: &Option<mpsc::UnboundedSender<AdaptProgress>>,
    percent: Option<f32>,
    stage: &str,
) {
    if let Some(sender) = tx {
        let _ = sender.send(AdaptProgress {
            percent,
            stage: stage.to_string(),
        });
    }
}

fn even_dimension(v: u32) -> u32 {
    let clamped = v.max(2);
    clamped - (clamped % 2)
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simplifies_common_aspect_ratios() {
        assert_eq!(simplify_aspect_ratio(1920, 1080), "16:9");
        assert_eq!(simplify_aspect_ratio(2560, 1600), "16:10");
        assert_eq!(simplify_aspect_ratio(3440, 1440), "21:9");
        assert_eq!(simplify_aspect_ratio(1080, 1920), "9:16");
        assert_eq!(simplify_aspect_ratio(1024, 768), "4:3");
    }

    #[test]
    fn evaluates_screen_compatibility_and_recommendations() {
        let exact = analyze_format_compatibility(Some(1920), Some(1080), Some("h264"), 2560, 1440);
        assert_eq!(exact.compatibility, FormatCompatibility::ExactMatch);
        assert_eq!(exact.recommended_fill_mode, FillMode::Crop);
        assert!(!exact.needs_transcode);

        let close = analyze_format_compatibility(Some(1920), Some(1080), Some("h264"), 1920, 1200);
        assert_eq!(close.compatibility, FormatCompatibility::CloseMatch);
        assert_eq!(close.recommended_fill_mode, FillMode::Crop);

        let mismatch =
            analyze_format_compatibility(Some(1080), Some(1920), Some("h264"), 1920, 1080);
        assert_eq!(mismatch.compatibility, FormatCompatibility::RatioMismatch);
        assert_eq!(mismatch.recommended_fill_mode, FillMode::BlurFit);
        assert_eq!(mismatch.recommended_strategy, VideoAdaptStrategy::BlurFill);
        assert!(mismatch.needs_transcode);
    }

    #[test]
    fn builds_valid_ffmpeg_filter_args() {
        let args = build_ffmpeg_adapt_args(
            Path::new("/tmp/in.mp4"),
            Path::new("/tmp/out.mp4"),
            1921,
            1081,
            VideoAdaptStrategy::BlurFill,
        );
        assert!(args.contains(&"-filter_complex".to_string()));
        assert!(args.iter().any(|a| a.contains("scale=1920:1080")));
        assert!(args.contains(&"libx264".to_string()));
    }
}
