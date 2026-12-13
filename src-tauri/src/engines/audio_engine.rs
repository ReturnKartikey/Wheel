use crate::engines::{ffmpeg, ConversionRequest};
use crate::models::FileFormat;
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub fn codec_arguments(target: FileFormat, bitrate: Option<u32>, encoders: &std::collections::HashSet<String>) -> Vec<String> {
    let br = bitrate.unwrap_or(192_000).to_string();
    match target {
        FileFormat::Mp3 => vec!["-c:a".into(), "libmp3lame".into(), "-b:a".into(), br],
        FileFormat::M4a => vec!["-c:a".into(), "aac".into(), "-b:a".into(), br, "-movflags".into(), "+faststart".into()],
        FileFormat::Aac => vec!["-c:a".into(), "aac".into(), "-b:a".into(), br],
        FileFormat::Wav => vec!["-c:a".into(), "pcm_s16le".into()],
        FileFormat::Aiff => vec!["-c:a".into(), "pcm_s16be".into()],
        FileFormat::Flac => vec!["-c:a".into(), "flac".into()],
        FileFormat::Ogg => {
            if !encoders.contains("libvorbis") && encoders.contains("libopus") {
                vec!["-c:a".into(), "libopus".into(), "-b:a".into(), bitrate.unwrap_or(128_000).to_string()]
            } else {
                vec!["-c:a".into(), "libvorbis".into(), "-q:a".into(), "5".into()]
            }
        }
        FileFormat::Opus => vec!["-c:a".into(), "libopus".into(), "-b:a".into(), bitrate.unwrap_or(128_000).to_string()],
        FileFormat::Wma => vec!["-c:a".into(), "wmav2".into(), "-b:a".into(), br],
        _ => vec![],
    }
}

pub fn container_arguments(target: FileFormat) -> Vec<String> {
    match target {
        FileFormat::M4a => vec!["-f".into(), "ipod".into()],
        FileFormat::Aac => vec!["-f".into(), "adts".into()],
        FileFormat::Ogg => vec!["-f".into(), "ogg".into()],
        FileFormat::Opus => vec!["-f".into(), "opus".into()],
        FileFormat::Wma => vec!["-f".into(), "asf".into()],
        FileFormat::Aiff => vec!["-f".into(), "aiff".into()],
        FileFormat::Wav => vec!["-f".into(), "wav".into()],
        FileFormat::Mp3 => vec!["-f".into(), "mp3".into()],
        FileFormat::Flac => vec!["-f".into(), "flac".into()],
        _ => vec![],
    }
}

pub fn ffmpeg_convert(
    ffmpeg_path: &str,
    source: &Path,
    destination: &Path,
    target: FileFormat,
    extra_filters: &[String],
    bitrate: Option<u32>,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let exe = ffmpeg::resolve_ffmpeg(ffmpeg_path).ok_or_else(|| {
        format!(
            "Converting to {} needs FFmpeg. Install it via Settings → Formats or choose ffmpeg.exe.",
            target.display_name()
        )
    })?;
    let encoders = ffmpeg::available_encoders(&exe);
    let duration = ffmpeg::probe_duration(ffmpeg_path, source);

    let mut args = vec![
        "-i".to_string(),
        source.to_string_lossy().to_string(),
        "-vn".to_string(),
        "-map_metadata".to_string(),
        "0".to_string(),
    ];
    if !extra_filters.is_empty() {
        args.push("-af".into());
        args.push(extra_filters.join(","));
    }
    args.extend(codec_arguments(target, bitrate, &encoders));
    args.extend(container_arguments(target));
    args.push(destination.to_string_lossy().to_string());

    ffmpeg::run_streaming(
        ffmpeg_path,
        &args,
        &format!("Converting to {}", target.display_name()),
        duration,
        cancel,
        on_progress,
    )
}

pub fn convert(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    ffmpeg_convert(
        &req.settings.ffmpeg_path,
        req.source,
        stage_path,
        req.target,
        &[],
        None,
        req.cancel,
        req.on_progress,
    )
}
