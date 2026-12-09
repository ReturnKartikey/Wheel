use crate::engines::{audio_engine, ffmpeg, ConversionRequest};
use crate::models::FileFormat;
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub fn codec_arguments(target: FileFormat, video_bitrate: Option<u32>, audio_bitrate: Option<u32>) -> Vec<String> {
    let mut args: Vec<String> = match target {
        FileFormat::Mp4 => vec![
            "-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart", "-f", "mp4",
        ],
        FileFormat::Mov => vec![
            "-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p", "-c:a", "aac", "-f", "mov",
        ],
        FileFormat::Mkv => vec![
            "-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p", "-c:a", "aac", "-f", "matroska",
        ],
        FileFormat::Webm => vec![
            "-c:v", "libvpx-vp9", "-b:v", "0", "-crf", "32", "-row-mt", "1", "-c:a", "libopus", "-f", "webm",
        ],
        FileFormat::Avi => vec![
            "-c:v", "mpeg4", "-vtag", "xvid", "-q:v", "4", "-c:a", "libmp3lame", "-f", "avi",
        ],
        FileFormat::Wmv => vec![
            "-c:v", "wmv2", "-q:v", "4", "-c:a", "wmav2", "-f", "asf",
        ],
        _ => vec![],
    }
    .into_iter()
    .map(String::from)
    .collect();

    if let Some(vbr) = video_bitrate {
        if !matches!(target, FileFormat::Webm | FileFormat::Avi | FileFormat::Wmv) {
            args.extend([
                "-b:v".into(),
                vbr.to_string(),
                "-maxrate".into(),
                (((vbr as f64) * 1.4) as u32).to_string(),
                "-bufsize".into(),
                (vbr * 2).to_string(),
            ]);
        }
    } else if matches!(target, FileFormat::Mp4 | FileFormat::Mov | FileFormat::Mkv) {
        args.extend(["-crf".into(), "20".into()]);
    }

    if let Some(abr) = audio_bitrate {
        if !matches!(target, FileFormat::Avi | FileFormat::Wmv) {
            args.extend(["-b:a".into(), abr.to_string()]);
        }
    }
    args
}

pub fn ffmpeg_convert(
    ffmpeg_path: &str,
    source: &Path,
    destination: &Path,
    target: FileFormat,
    video_filters: &[String],
    video_bitrate: Option<u32>,
    audio_bitrate: Option<u32>,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let duration = ffmpeg::probe_duration(ffmpeg_path, source);

    if target == FileFormat::Gif {
        let mut filters = video_filters.to_vec();
        filters.extend([
            "fps=12".into(),
            "scale='min(640,iw)':-2:flags=lanczos".into(),
            "split[s0][s1];[s0]palettegen=stats_mode=diff[p];[s1][p]paletteuse=dither=bayer:bayer_scale=5".into(),
        ]);
        let args = vec![
            "-i".into(),
            source.to_string_lossy().to_string(),
            "-vf".into(),
            filters.join(","),
            "-loop".into(),
            "0".into(),
            "-f".into(),
            "gif".into(),
            destination.to_string_lossy().to_string(),
        ];
        return ffmpeg::run_streaming(ffmpeg_path, &args, "Creating GIF", duration, cancel, on_progress);
    }

    let mut args = vec![
        "-i".into(),
        source.to_string_lossy().to_string(),
        "-map_metadata".into(),
        "0".into(),
    ];
    let mut filters = video_filters.to_vec();
    if matches!(target, FileFormat::Mp4 | FileFormat::Mov | FileFormat::Mkv | FileFormat::Webm) {
        filters.push("scale=trunc(iw/2)*2:trunc(ih/2)*2".into());
    }
    if !filters.is_empty() {
        args.push("-vf".into());
        args.push(filters.join(","));
    }
    args.extend(codec_arguments(target, video_bitrate, audio_bitrate));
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
    if req.target == FileFormat::Mp3 {
        return audio_engine::ffmpeg_convert(
            &req.settings.ffmpeg_path,
            req.source,
            stage_path,
            FileFormat::Mp3,
            &[],
            None,
            req.cancel,
            req.on_progress,
        );
    }
    ffmpeg_convert(
        &req.settings.ffmpeg_path,
        req.source,
        stage_path,
        req.target,
        &[],
        None,
        None,
        req.cancel,
        req.on_progress,
    )
}
