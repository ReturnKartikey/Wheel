use crate::engines::{audio_engine, ffmpeg, ConversionRequest};
use crate::models::FileFormat;
use crate::settings::HardwareAccel;
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn pick_h264_encoder(hw_accel: HardwareAccel, ffmpeg_path: &str) -> &'static str {
    if hw_accel == HardwareAccel::Cpu {
        return "libx264";
    }
    let Some(exe) = ffmpeg::resolve_ffmpeg(ffmpeg_path) else {
        return "libx264";
    };
    let encoders = ffmpeg::available_encoders(&exe);
    match hw_accel {
        HardwareAccel::Nvenc => {
            if encoders.contains("h264_nvenc") { "h264_nvenc" } else { "libx264" }
        }
        HardwareAccel::Qsv => {
            if encoders.contains("h264_qsv") { "h264_qsv" } else { "libx264" }
        }
        HardwareAccel::Amf => {
            if encoders.contains("h264_amf") { "h264_amf" } else { "libx264" }
        }
        HardwareAccel::Auto => {
            if encoders.contains("h264_nvenc") {
                "h264_nvenc"
            } else if encoders.contains("h264_qsv") {
                "h264_qsv"
            } else if encoders.contains("h264_amf") {
                "h264_amf"
            } else {
                "libx264"
            }
        }
        HardwareAccel::Cpu => "libx264",
    }
}

pub fn codec_arguments(target: FileFormat, video_bitrate: Option<u32>, audio_bitrate: Option<u32>) -> Vec<String> {
    codec_arguments_with_accel(target, video_bitrate, audio_bitrate, HardwareAccel::Cpu, "")
}

pub fn codec_arguments_with_accel(
    target: FileFormat,
    video_bitrate: Option<u32>,
    audio_bitrate: Option<u32>,
    hw_accel: HardwareAccel,
    ffmpeg_path: &str,
) -> Vec<String> {
    let v_codec = pick_h264_encoder(hw_accel, ffmpeg_path);
    let preset_args: &[&str] = if v_codec == "libx264" { &["-preset", "medium"] } else { &[] };
    let mut args: Vec<String> = match target {
        FileFormat::Mp4 | FileFormat::M4v => {
            let mut v = vec!["-c:v", v_codec];
            v.extend_from_slice(preset_args);
            v.extend_from_slice(&["-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart", "-f", "mp4"]);
            v
        }
        FileFormat::Ts => {
            let mut v = vec!["-c:v", v_codec];
            v.extend_from_slice(preset_args);
            v.extend_from_slice(&["-pix_fmt", "yuv420p", "-c:a", "aac", "-f", "mpegts"]);
            v
        }
        FileFormat::Mov => {
            let mut v = vec!["-c:v", v_codec];
            v.extend_from_slice(preset_args);
            v.extend_from_slice(&["-pix_fmt", "yuv420p", "-c:a", "aac", "-f", "mov"]);
            v
        }
        FileFormat::Mkv => {
            let mut v = vec!["-c:v", v_codec];
            v.extend_from_slice(preset_args);
            v.extend_from_slice(&["-pix_fmt", "yuv420p", "-c:a", "aac", "-f", "matroska"]);
            v
        }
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
    } else if matches!(target, FileFormat::Mp4 | FileFormat::M4v | FileFormat::Mov | FileFormat::Mkv | FileFormat::Ts) {
        if v_codec == "libx264" {
            args.extend(["-crf".into(), "20".into()]);
        } else {
            args.extend(["-b:v".into(), "6000k".into()]);
        }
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
    ffmpeg_convert_with_accel(
        ffmpeg_path,
        source,
        destination,
        target,
        video_filters,
        video_bitrate,
        audio_bitrate,
        HardwareAccel::Cpu,
        cancel,
        on_progress,
    )
}

pub fn ffmpeg_convert_with_accel(
    ffmpeg_path: &str,
    source: &Path,
    destination: &Path,
    target: FileFormat,
    video_filters: &[String],
    video_bitrate: Option<u32>,
    audio_bitrate: Option<u32>,
    hw_accel: HardwareAccel,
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
    args.extend(codec_arguments_with_accel(target, video_bitrate, audio_bitrate, hw_accel, ffmpeg_path));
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
    ffmpeg_convert_with_accel(
        &req.settings.ffmpeg_path,
        req.source,
        stage_path,
        req.target,
        &[],
        None,
        None,
        req.settings.hw_accel,
        req.cancel,
        req.on_progress,
    )
}
