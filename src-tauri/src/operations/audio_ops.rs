use crate::engines::{audio_engine, ffmpeg};
use crate::models::FileFormat;
use crate::settings::CompressionPreset;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoudnessStats {
    pub integrated: f64,
    pub true_peak: f64,
    pub range: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChannelMode {
    Stereo,
    Mono,
    LeftOnly,
    RightOnly,
    Swap,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BleepRange {
    pub id: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VisualizerStyle {
    Waveform,
    Bars,
    StillImage,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VisualizerOrientation {
    Landscape,
    Portrait,
    Square,
}

impl VisualizerOrientation {
    pub fn size(self) -> (u32, u32) {
        match self {
            Self::Landscape => (1920, 1080),
            Self::Portrait => (1080, 1920),
            Self::Square => (1080, 1080),
        }
    }
}

pub fn output_format(path: &Path) -> FileFormat {
    match FileFormat::detect(path) {
        Some(f) if f.category() == crate::models::FormatCategory::Audio => f,
        _ => FileFormat::M4a,
    }
}

fn decode_pcm_8k_mono(source: &Path, ffmpeg_path: &str) -> Option<Vec<i16>> {
    let exe = ffmpeg::resolve_ffmpeg(ffmpeg_path)?;
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let out = cmd
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(source)
        .args(["-ac", "1", "-ar", "8000", "-f", "s16le", "pipe:1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let samples = out
        .stdout
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect();
    Some(samples)
}

pub fn waveform_buckets(source: &Path, buckets: usize, ffmpeg_path: &str) -> Vec<f32> {
    if buckets == 0 {
        return vec![];
    }
    let Some(samples) = decode_pcm_8k_mono(source, ffmpeg_path) else {
        return vec![];
    };
    if samples.is_empty() {
        return vec![];
    }
    let per = (samples.len() / buckets).max(1);
    (0..buckets)
        .map(|b| {
            let start = b * per;
            let end = (start + per).min(samples.len());
            if start >= end {
                return 0.0;
            }
            let step = (per / 64).max(1);
            let mut peak = 0.0_f32;
            let mut idx = start;
            while idx < end {
                peak = peak.max((samples[idx] as f32 / 32768.0).abs());
                idx += step;
            }
            peak.clamp(0.0, 1.0)
        })
        .collect()
}

pub fn detect_silence(source: &Path, threshold: f32, ffmpeg_path: &str) -> Option<(f64, f64)> {
    let samples = decode_pcm_8k_mono(source, ffmpeg_path)?;
    if samples.is_empty() {
        return None;
    }
    let mut first: Option<usize> = None;
    let mut last: Option<usize> = None;
    for (idx, &s) in samples.iter().enumerate() {
        if (s as f32 / 32768.0).abs() > threshold {
            if first.is_none() {
                first = Some(idx);
            }
            last = Some(idx);
        }
    }
    let f = first?;
    let l = last?;
    Some((f as f64 / 8000.0, (l + 1) as f64 / 8000.0))
}

pub fn measure_loudness(source: &Path, ffmpeg_path: &str) -> Option<LoudnessStats> {
    let args = vec![
        "-i".to_string(),
        source.to_string_lossy().to_string(),
        "-af".to_string(),
        "loudnorm=print_format=json".to_string(),
        "-f".to_string(),
        "null".to_string(),
        "-".to_string(),
    ];
    let (_out, err) = ffmpeg::run_capture(ffmpeg_path, &args, "Measuring loudness").ok()?;
    let start = err.find('{')?;
    let end = err.rfind('}')?;
    let json_slice = &err[start..=end];
    let v: serde_json::Value = serde_json::from_str(json_slice).ok()?;
    let parse_f = |k: &str, default: f64| -> f64 {
        v.get(k)
            .and_then(|x| x.as_str())
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|n| n.is_finite())
            .unwrap_or(default)
    };
    Some(LoudnessStats {
        integrated: parse_f("input_i", -23.0),
        true_peak: parse_f("input_tp", -2.0),
        range: parse_f("input_lra", 7.0),
    })
}

pub fn trim(
    source: &Path,
    start: f64,
    end: f64,
    destination: &Path,
    format: FileFormat,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    if !start.is_finite() || !end.is_finite() || end <= start || start < 0.0 {
        return Err("Choose a valid audio trim range.".into());
    }
    let exe = ffmpeg::resolve_ffmpeg(ffmpeg_path)
        .ok_or_else(|| "Trimming audio needs FFmpeg. Install it via Settings → Formats.".to_string())?;
    let encoders = ffmpeg::available_encoders(&exe);
    let mut args = vec![
        "-ss".into(),
        ffmpeg::timecode(start),
        "-to".into(),
        ffmpeg::timecode(end),
        "-i".into(),
        source.to_string_lossy().to_string(),
        "-vn".into(),
    ];
    args.extend(audio_engine::codec_arguments(format, None, &encoders));
    args.extend(audio_engine::container_arguments(format));
    args.push(destination.to_string_lossy().to_string());
    ffmpeg::run_streaming(ffmpeg_path, &args, "Trimming audio", Some(end - start), cancel, on_progress)
}

pub fn normalize(
    source: &Path,
    target_lufs: f64,
    range: f64,
    true_peak: f64,
    destination: &Path,
    format: FileFormat,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let filter = format!("loudnorm=I={target_lufs:.1}:LRA={range:.1}:TP={true_peak:.1}");
    audio_engine::ffmpeg_convert(
        ffmpeg_path,
        source,
        destination,
        format,
        &[filter],
        None,
        cancel,
        on_progress,
    )
}

pub fn convert_channels(
    source: &Path,
    mode: ChannelMode,
    left_gain: f64,
    right_gain: f64,
    destination: &Path,
    format: FileFormat,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let pan = match mode {
        ChannelMode::Stereo => format!("pan=stereo|c0={left_gain:.3}*c0|c1={right_gain:.3}*c1"),
        ChannelMode::Mono => format!("pan=mono|c0={:.3}*c0+{:.3}*c1", left_gain * 0.5, right_gain * 0.5),
        ChannelMode::LeftOnly => format!("pan=stereo|c0={left_gain:.3}*c0|c1={left_gain:.3}*c0"),
        ChannelMode::RightOnly => format!("pan=stereo|c0={right_gain:.3}*c1|c1={right_gain:.3}*c1"),
        ChannelMode::Swap => format!("pan=stereo|c0={right_gain:.3}*c1|c1={left_gain:.3}*c0"),
    };
    let filter = format!("aformat=channel_layouts=stereo,{pan}");
    audio_engine::ffmpeg_convert(
        ffmpeg_path,
        source,
        destination,
        format,
        &[filter],
        None,
        cancel,
        on_progress,
    )
}

pub fn bleep(
    source: &Path,
    ranges: &[BleepRange],
    frequency: f64,
    destination: &Path,
    format: FileFormat,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let mut sorted: Vec<&BleepRange> = ranges.iter().filter(|r| r.end > r.start).collect();
    sorted.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    if sorted.is_empty() {
        return Err("Add at least one bleep range.".into());
    }
    let exe = ffmpeg::resolve_ffmpeg(ffmpeg_path)
        .ok_or_else(|| "Bleep tone generation needs FFmpeg. Install it via Settings → Formats.".to_string())?;
    let encoders = ffmpeg::available_encoders(&exe);
    let duration = ffmpeg::probe_duration(ffmpeg_path, source);

    let expr: Vec<String> = sorted
        .iter()
        .map(|r| format!("between(t,{:.3},{:.3})", r.start, r.end))
        .collect();
    let cond = expr.join("+");
    let freq = frequency.round().clamp(100.0, 8000.0) as u32;
    let filter = format!(
        "[0:a]volume=enable='{cond}':volume=0[muted];sine=frequency={freq}:sample_rate=48000,volume=0.5,volume=enable='not({cond})':volume=0[tone];[muted][tone]amix=inputs=2:duration=first:dropout_transition=0,volume=2[out]"
    );

    let mut args = vec![
        "-i".into(),
        source.to_string_lossy().to_string(),
        "-filter_complex".into(),
        filter,
        "-map".into(),
        "[out]".into(),
    ];
    args.extend(audio_engine::codec_arguments(format, None, &encoders));
    args.extend(audio_engine::container_arguments(format));
    args.push(destination.to_string_lossy().to_string());

    ffmpeg::run_streaming(ffmpeg_path, &args, "Bleeping audio", duration, cancel, on_progress)
}

pub fn visualize(
    source: &Path,
    style: VisualizerStyle,
    orientation: VisualizerOrientation,
    accent_hex: &str,
    bg_hex: &str,
    still_image: Option<&Path>,
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let (w, h) = orientation.size();
    let duration = ffmpeg::probe_duration(ffmpeg_path, source);
    let accent = format!("0x{}", accent_hex.trim().trim_start_matches('#'));
    let bg = format!("0x{}", bg_hex.trim().trim_start_matches('#'));

    let mut args = vec!["-i".to_string(), source.to_string_lossy().to_string()];
    let filter = match style {
        VisualizerStyle::Waveform => format!(
            "[0:a]showwaves=s={w}x{}:mode=cline:colors={accent}:rate=30[w];color=c={bg}:s={w}x{h}:r=30[bg];[bg][w]overlay=0:(H-h)/2:shortest=1,format=yuv420p[v]",
            h / 3
        ),
        VisualizerStyle::Bars => format!(
            "[0:a]showfreqs=s={w}x{}:mode=bar:colors={accent}:fscale=log:ascale=sqrt:win_size=2048:rate=30[w];color=c={bg}:s={w}x{h}:r=30[bg];[bg][w]overlay=0:(H-h)/2:shortest=1,format=yuv420p[v]",
            h / 2
        ),
        VisualizerStyle::StillImage => {
            let img = still_image.ok_or_else(|| "Choose an image for the still-image visualizer.".to_string())?;
            args.extend(["-loop".into(), "1".into(), "-framerate".into(), "30".into(), "-i".into(), img.to_string_lossy().to_string()]);
            format!(
                "[1:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color={bg},format=yuv420p[v]"
            )
        }
    };

    if let Some(d) = duration {
        args.extend(["-t".into(), format!("{d:.3}")]);
    }
    args.extend([
        "-filter_complex".into(),
        filter,
        "-map".into(),
        "[v]".into(),
        "-map".into(),
        "0:a".into(),
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        "medium".into(),
        "-crf".into(),
        "20".into(),
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        "192k".into(),
        "-shortest".into(),
        "-movflags".into(),
        "+faststart".into(),
        destination.to_string_lossy().to_string(),
    ]);

    ffmpeg::run_streaming(ffmpeg_path, &args, "Creating visualizer", duration, cancel, on_progress)
}

pub fn compress(
    source: &Path,
    preset: CompressionPreset,
    target_bytes: Option<u64>,
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let duration = ffmpeg::probe_duration(ffmpeg_path, source).unwrap_or(0.0);
    let mut bitrate = preset.audio_bitrate();
    if let Some(tb) = target_bytes {
        if duration > 0.0 {
            let calc = ((tb as f64) * 8.0 * 0.96 / duration).round() as u32;
            bitrate = calc.clamp(32_000, 320_000);
        }
    }
    let out_fmt = match FileFormat::detect(destination) {
        Some(f) => f,
        None => FileFormat::M4a,
    };
    audio_engine::ffmpeg_convert(
        ffmpeg_path,
        source,
        destination,
        out_fmt,
        &[],
        Some(bitrate),
        cancel,
        on_progress,
    )
}
