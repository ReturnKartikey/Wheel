use crate::engines::{ffmpeg, image_engine, video_engine};
use crate::models::{FileFormat, MediaInfoData, RedactionBox, RedactionStyle};
use crate::paths::{file_name, stripped_base_name, unique_url};
use crate::settings::CompressionPreset;
use image::DynamicImage;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub fn probe_media_info(path: &Path, ffmpeg_path: &str) -> MediaInfoData {
    let mut info = MediaInfoData::default();
    let Some(probe) = ffmpeg::resolve_ffprobe(ffmpeg_path) else {
        return info;
    };
    let mut cmd = Command::new(probe);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let Ok(out) = cmd
        .args(["-v", "error", "-show_format", "-show_streams", "-of", "json"])
        .arg(path)
        .output()
    else {
        return info;
    };
    if !out.status.success() {
        return info;
    }
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return info;
    };
    if let Some(fmt) = json.get("format") {
        if let Some(dur) = fmt.get("duration").and_then(|v| v.as_str()).and_then(|s| s.parse::<f64>().ok()) {
            if dur.is_finite() {
                info.duration = dur;
            }
        }
        if let Some(br) = fmt.get("bit_rate").and_then(|v| v.as_str()).and_then(|s| s.parse::<f64>().ok()) {
            if br.is_finite() {
                info.estimated_bitrate = br;
            }
        }
    }
    if let Some(streams) = json.get("streams").and_then(|v| v.as_array()) {
        for s in streams {
            match s.get("codec_type").and_then(|v| v.as_str()) {
                Some("video") if !info.has_video => {
                    info.has_video = true;
                    info.width = s.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    info.height = s.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    if let Some(rate) = s.get("r_frame_rate").and_then(|v| v.as_str()) {
                        if let Some((num, den)) = rate.split_once('/') {
                            let n: f64 = num.parse().unwrap_or(0.0);
                            let d: f64 = den.parse().unwrap_or(1.0);
                            if d > 0.0 {
                                info.frame_rate = n / d;
                            }
                        }
                    }
                }
                Some("audio") if !info.has_audio => {
                    info.has_audio = true;
                    info.channel_count = s.get("channels").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    info.sample_rate = s
                        .get("sample_rate")
                        .and_then(|v| v.as_str())
                        .and_then(|x| x.parse::<f64>().ok())
                        .unwrap_or(48000.0);
                }
                _ => {}
            }
        }
    }
    info
}

pub fn trim(
    source: &Path,
    start: f64,
    end: f64,
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    if !start.is_finite() || !end.is_finite() || start < 0.0 || end <= start {
        return Err("Choose a valid trim range.".into());
    }
    let fmt = FileFormat::detect(source).unwrap_or(FileFormat::Mp4);
    let mut args = vec![
        "-ss".into(),
        ffmpeg::timecode(start),
        "-i".into(),
        source.to_string_lossy().to_string(),
        "-t".into(),
        ffmpeg::timecode(end - start),
    ];
    args.extend(video_engine::codec_arguments(fmt, None, None));
    args.push(destination.to_string_lossy().to_string());
    ffmpeg::run_streaming(ffmpeg_path, &args, "Trimming video", Some(end - start), cancel, on_progress)
}

pub fn split(
    source: &Path,
    points: &[f64],
    duration: f64,
    folder: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<Vec<PathBuf>, String> {
    let mut sorted: Vec<f64> = vec![0.0];
    let mut middle: Vec<f64> = points.iter().copied().filter(|&p| p > 0.0 && p < duration).collect();
    middle.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    sorted.extend(middle);
    sorted.push(duration);

    fs::create_dir_all(folder).map_err(|e| format!("Failed creating output folder: {e}"))?;
    let base = stripped_base_name(&file_name(source));
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .unwrap_or("mp4");
    let count = (sorted.len().saturating_sub(1)).max(1);
    let mut outputs = Vec::new();

    for i in 0..(sorted.len() - 1) {
        crate::engines::check_cancel(cancel)?;
        let start = sorted[i];
        let end = sorted[i + 1];
        if end - start <= 0.05 {
            continue;
        }
        let out = unique_url(folder, &base, &format!("part {}", i + 1), ext, &HashSet::new());
        let part_cb = |p: f64| {
            on_progress((i as f64 + p) / count as f64);
        };
        trim(source, start, end, &out, ffmpeg_path, cancel, &part_cb)?;
        outputs.push(out);
    }
    Ok(outputs)
}

pub fn crop(
    source: &Path,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    out_w: Option<u32>,
    out_h: Option<u32>,
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let ew = (w / 2 * 2).max(2);
    let eh = (h / 2 * 2).max(2);
    let mut filters = vec![format!("crop={ew}:{eh}:{x}:{y}")];
    if let (Some(ow), Some(oh)) = (out_w, out_h) {
        filters.push(format!("scale={}:{}", (ow / 2 * 2).max(2), (oh / 2 * 2).max(2)));
    }
    video_engine::ffmpeg_convert(
        ffmpeg_path,
        source,
        destination,
        FileFormat::Mp4,
        &filters,
        None,
        None,
        cancel,
        on_progress,
    )
}

pub fn atempo_chain(factor: f64) -> String {
    if !factor.is_finite() || factor <= 0.0 {
        return "anull".into();
    }
    let mut remaining = factor;
    let mut parts = Vec::new();
    while remaining > 2.0 {
        parts.push("atempo=2.0".to_string());
        remaining /= 2.0;
    }
    while remaining < 0.5 {
        parts.push("atempo=0.5".to_string());
        remaining /= 0.5;
    }
    parts.push(format!("atempo={remaining:.4}"));
    parts.join(",")
}

pub fn change_speed(
    source: &Path,
    factor: f64,
    preserve_pitch: bool,
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    if !factor.is_finite() || factor <= 0.0 {
        return Err("Speed must be greater than zero.".into());
    }
    let info = probe_media_info(source, ffmpeg_path);
    let sr = if info.sample_rate > 0.0 { info.sample_rate } else { 48000.0 };
    let v_filter = format!("setpts={}*PTS", 1.0 / factor);
    let a_filter = if preserve_pitch {
        atempo_chain(factor)
    } else {
        format!("asetrate={sr:.0}*{factor:.4},aresample={sr:.0}")
    };
    let duration = if info.duration > 0.0 {
        Some(info.duration / factor)
    } else {
        None
    };

    let mut args = vec![
        "-i".to_string(),
        source.to_string_lossy().to_string(),
        "-vf".to_string(),
        v_filter,
    ];
    if info.has_audio {
        args.extend(["-af".into(), a_filter]);
    }
    args.extend(video_engine::codec_arguments(FileFormat::Mp4, None, None));
    args.push(destination.to_string_lossy().to_string());
    ffmpeg::run_streaming(ffmpeg_path, &args, "Changing speed", duration, cancel, on_progress)
}

pub fn join_videos(
    sources: &[PathBuf],
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    if sources.is_empty() {
        return Err("Choose at least one video to join.".into());
    }
    let first = probe_media_info(&sources[0], ffmpeg_path);
    let w = (first.width.max(320) / 2 * 2).max(2);
    let h = (first.height.max(240) / 2 * 2).max(2);

    let mut args = Vec::new();
    let mut filter = String::new();
    let mut total_dur = 0.0_f64;

    for (idx, path) in sources.iter().enumerate() {
        args.push("-i".into());
        args.push(path.to_string_lossy().to_string());
        let info = probe_media_info(path, ffmpeg_path);
        total_dur += info.duration;
        filter.push_str(&format!(
            "[{idx}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=30,setpts=PTS-STARTPTS[v{idx}];"
        ));
        if info.has_audio {
            filter.push_str(&format!(
                "[{idx}:a]aresample=48000,aformat=channel_layouts=stereo,asetpts=PTS-STARTPTS[a{idx}];"
            ));
        } else {
            let dur = info.duration.max(0.1);
            filter.push_str(&format!(
                "anullsrc=r=48000:cl=stereo,atrim=duration={dur:.3}[a{idx}];"
            ));
        }
    }
    for idx in 0..sources.len() {
        filter.push_str(&format!("[v{idx}][a{idx}]"));
    }
    filter.push_str(&format!("concat=n={}:v=1:a=1[v][a]", sources.len()));

    args.extend(["-filter_complex".into(), filter, "-map".into(), "[v]".into(), "-map".into(), "[a]".into()]);
    args.extend(video_engine::codec_arguments(FileFormat::Mp4, None, None));
    args.push(destination.to_string_lossy().to_string());

    ffmpeg::run_streaming(
        ffmpeg_path,
        &args,
        "Joining videos",
        if total_dur > 0.0 { Some(total_dur) } else { None },
        cancel,
        on_progress,
    )
}

pub fn snapshot(source: &Path, seconds: f64, ffmpeg_path: &str) -> Result<DynamicImage, String> {
    let tmp = std::env::temp_dir().join(format!("ot-frame-{}.png", uuid::Uuid::new_v4()));
    let args = vec![
        "-ss".into(),
        ffmpeg::timecode(seconds),
        "-i".into(),
        source.to_string_lossy().to_string(),
        "-frames:v".into(),
        "1".into(),
        tmp.to_string_lossy().to_string(),
    ];
    let res = ffmpeg::run_capture(ffmpeg_path, &args, "Extracting frame");
    let loaded = res.and_then(|_| image_engine::load_image(&tmp, None, ffmpeg_path));
    let _ = fs::remove_file(&tmp);
    loaded
}

pub fn redact(
    source: &Path,
    redactions: &[RedactionBox],
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    if redactions.is_empty() {
        return Err("Add at least one redaction area.".into());
    }
    let info = probe_media_info(source, ffmpeg_path);
    let vw = info.width.max(2) as f64;
    let vh = info.height.max(2) as f64;

    let mut filters = Vec::new();
    for (idx, r) in redactions.iter().enumerate() {
        let x = (r.rect.x * vw).round().clamp(0.0, vw - 1.0) as u32;
        let y = (r.rect.y * vh).round().clamp(0.0, vh - 1.0) as u32;
        let w = (r.rect.width * vw).round().max(2.0).min(vw - x as f64) as u32;
        let h = (r.rect.height * vh).round().max(2.0).min(vh - y as f64) as u32;
        let enable = match r.end {
            Some(end) if end.is_finite() => format!(":enable='between(t,{:.3},{:.3})'", r.start.max(0.0), end),
            _ => format!(":enable='gte(t,{:.3})'", r.start.max(0.0)),
        };
        match r.style {
            RedactionStyle::Solid => {
                let col = r.color.trim().trim_start_matches('#');
                filters.push(format!("drawbox=x={x}:y={y}:w={w}:h={h}:color=0x{col}:t=fill{enable}"));
            }
            RedactionStyle::Blur => {
                let rad = (w.min(h) / 8).clamp(2, 32);
                filters.push(format!(
                    "split[base{idx}][reg{idx}];[reg{idx}]crop={w}:{h}:{x}:{y},boxblur=luma_radius={rad}:luma_power=2[p{idx}];[base{idx}][p{idx}]overlay={x}:{y}{enable}"
                ));
            }
            RedactionStyle::Pixelate => {
                let sw = (w / 12).max(2);
                let sh = (h / 12).max(2);
                filters.push(format!(
                    "split[base{idx}][reg{idx}];[reg{idx}]crop={w}:{h}:{x}:{y},scale={sw}:{sh},scale={w}:{h}:flags=neighbor[p{idx}];[base{idx}][p{idx}]overlay={x}:{y}{enable}"
                ));
            }
        }
    }

    video_engine::ffmpeg_convert(
        ffmpeg_path,
        source,
        destination,
        FileFormat::Mp4,
        &filters,
        None,
        None,
        cancel,
        on_progress,
    )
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
    let info = probe_media_info(source, ffmpeg_path);
    let out_fmt = FileFormat::detect(destination).unwrap_or(FileFormat::Mp4);

    if let Some(tb) = target_bytes {
        if info.duration > 0.0 {
            let total_bits = (tb as f64) * 8.0 * 0.94;
            let audio_bits = (preset.audio_bitrate().min(128_000)) as f64;
            let video_bits = (total_bits / info.duration - audio_bits).max(150_000.0) as u32;
            let mut filters = Vec::new();
            let scale = preset.video_scale();
            if scale < 1.0 {
                filters.push(format!("scale=trunc(iw*{scale}/2)*2:trunc(ih*{scale}/2)*2"));
            }
            return video_engine::ffmpeg_convert(
                ffmpeg_path,
                source,
                destination,
                out_fmt,
                &filters,
                Some(video_bits),
                Some(audio_bits as u32),
                cancel,
                on_progress,
            );
        }
    }

    let base_br = if info.estimated_bitrate > 0.0 {
        info.estimated_bitrate
    } else {
        2_000_000.0
    };
    let vbr = (base_br * preset.video_bitrate_factor()).max(300_000.0) as u32;
    let mut filters = Vec::new();
    let scale = preset.video_scale();
    if scale < 1.0 {
        filters.push(format!("scale=trunc(iw*{scale}/2)*2:trunc(ih*{scale}/2)*2"));
    }
    video_engine::ffmpeg_convert(
        ffmpeg_path,
        source,
        destination,
        out_fmt,
        &filters,
        Some(vbr),
        Some(preset.audio_bitrate()),
        cancel,
        on_progress,
    )
}
