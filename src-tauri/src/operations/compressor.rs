use crate::engines::image_engine;
use crate::models::{FileFormat, FormatCategory};
use crate::operations::{audio_ops, pdf_ops, video_ops};
use crate::settings::CompressionPreset;
use image::imageops::FilterType;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub fn output_format(path: &Path, ffmpeg_path: &str) -> FileFormat {
    let Some(fmt) = FileFormat::detect(path) else {
        return FileFormat::Jpg;
    };
    match fmt.category() {
        FormatCategory::Image => match fmt {
            FileFormat::Png => {
                if let Ok(img) = image_engine::load_image(path, None, ffmpeg_path) {
                    if image_engine::has_transparency(&img) {
                        return FileFormat::Png;
                    }
                }
                FileFormat::Jpg
            }
            FileFormat::Bmp | FileFormat::Tiff | FileFormat::Svg | FileFormat::Ico => FileFormat::Jpg,
            FileFormat::Avif | FileFormat::Webp => fmt,
            FileFormat::Heic => FileFormat::Jpg,
            _ => fmt,
        },
        FormatCategory::Video => {
            if matches!(fmt, FileFormat::Mp4 | FileFormat::Mov | FileFormat::Mkv | FileFormat::Webm) {
                fmt
            } else {
                FileFormat::Mp4
            }
        }
        FormatCategory::Audio => {
            if matches!(fmt, FileFormat::Mp3 | FileFormat::M4a | FileFormat::Ogg | FileFormat::Opus) {
                fmt
            } else {
                FileFormat::M4a
            }
        }
        _ => fmt,
    }
}

pub fn compress(
    source: &Path,
    preset: CompressionPreset,
    resize_long_edge: u32,
    target_bytes: Option<u64>,
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    compress_with_options(
        source,
        preset,
        resize_long_edge,
        target_bytes,
        150.0,
        destination,
        ffmpeg_path,
        cancel,
        on_progress,
    )
}

pub fn compress_with_options(
    source: &Path,
    preset: CompressionPreset,
    resize_long_edge: u32,
    target_bytes: Option<u64>,
    pdf_dpi: f32,
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let fmt = FileFormat::detect(source).ok_or_else(|| format!("Could not read {}.", source.display()))?;
    match fmt.category() {
        FormatCategory::Image => compress_image(
            source,
            fmt,
            preset,
            resize_long_edge,
            target_bytes,
            destination,
            ffmpeg_path,
            on_progress,
        ),
        FormatCategory::Video => video_ops::compress(source, preset, target_bytes, destination, ffmpeg_path, cancel, on_progress),
        FormatCategory::Audio => audio_ops::compress(source, preset, target_bytes, destination, ffmpeg_path, cancel, on_progress),
        FormatCategory::Document if fmt == FileFormat::Pdf => {
            pdf_ops::compress_pdf_with_dpi(source, preset == CompressionPreset::Strong, pdf_dpi, destination)?;
            on_progress(1.0);
            Ok(())
        }
        _ => Err(format!("{} files cannot be compressed directly.", fmt.display_name())),
    }
}

fn compress_image(
    source: &Path,
    source_fmt: FileFormat,
    preset: CompressionPreset,
    resize_long_edge: u32,
    target_bytes: Option<u64>,
    destination: &Path,
    ffmpeg_path: &str,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let mut img = image_engine::load_image(source, None, ffmpeg_path)?;
    if resize_long_edge > 0 && img.width().max(img.height()) > resize_long_edge {
        img = img.resize(resize_long_edge, resize_long_edge, FilterType::Lanczos3);
    }

    let out_guess = output_format(source, ffmpeg_path);
    let final_fmt = if out_guess == FileFormat::Jpg && source_fmt == FileFormat::Png && image_engine::has_transparency(&img) {
        FileFormat::Png
    } else {
        out_guess
    };
    on_progress(0.2);

    let Some(target) = target_bytes else {
        if final_fmt == FileFormat::Png {
            let scaled = if preset == CompressionPreset::Strong {
                let le = ((img.width().max(img.height()) as f64) * 0.7).round().max(1.0) as u32;
                img.resize(le, le, FilterType::Lanczos3)
            } else {
                img
            };
            image_engine::write_image(&scaled, destination, FileFormat::Png, 1.0, ffmpeg_path)?;
        } else {
            image_engine::write_image(&img, destination, final_fmt, preset.image_quality(), ffmpeg_path)?;
        }
        on_progress(1.0);
        return Ok(());
    };

    if target == 0 {
        return Err("Target size must be greater than zero.".into());
    }

    if final_fmt == FileFormat::Png {
        let mut candidate = img;
        for attempt in 0..12 {
            image_engine::write_image(&candidate, destination, FileFormat::Png, 1.0, ffmpeg_path)?;
            if fs::metadata(destination).map(|m| m.len()).unwrap_or(u64::MAX) <= target {
                on_progress(1.0);
                return Ok(());
            }
            if candidate.width() <= 1 || candidate.height() <= 1 {
                break;
            }
            let nw = ((candidate.width() as f64) * 0.8).round().max(1.0) as u32;
            let nh = ((candidate.height() as f64) * 0.8).round().max(1.0) as u32;
            candidate = candidate.resize_exact(nw, nh, FilterType::Lanczos3);
            on_progress(0.2 + 0.7 * (attempt + 1) as f64 / 12.0);
        }
        return Err("The requested size is too small while preserving PNG transparency. Choose a larger target size.".into());
    }

    let mut low = 0.15_f64;
    let mut high = 0.95_f64;
    let mut candidate = img;
    let mut best: Option<f64> = None;

    for attempt in 0..12 {
        let q = (low + high) * 0.5;
        image_engine::write_image(&candidate, destination, final_fmt, q, ffmpeg_path)?;
        let size = fs::metadata(destination).map(|m| m.len()).unwrap_or(u64::MAX);
        on_progress(0.2 + 0.7 * (attempt + 1) as f64 / 12.0);

        if size <= target {
            best = Some(q);
            low = q;
            if (size as f64) > (target as f64) * 0.9 {
                break;
            }
        } else {
            high = q;
        }
        if high - low < 0.03 {
            if best.is_none() && candidate.width() > 64 {
                let nw = ((candidate.width() as f64) * 0.8).round().max(1.0) as u32;
                let nh = ((candidate.height() as f64) * 0.8).round().max(1.0) as u32;
                candidate = candidate.resize_exact(nw, nh, FilterType::Lanczos3);
                low = 0.15;
                high = 0.95;
            } else {
                break;
            }
        }
    }

    if let Some(best_q) = best {
        image_engine::write_image(&candidate, destination, final_fmt, best_q, ffmpeg_path)?;
    }
    on_progress(1.0);
    Ok(())
}
