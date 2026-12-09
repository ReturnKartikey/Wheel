use wheel_lib::engines::{convert_file, ffmpeg, ConversionRequest};
use wheel_lib::models::{FileFormat, MetadataField, RectNorm, RedactionBox, RedactionStyle};
use wheel_lib::operations::audio_ops::{
    self, BleepRange, ChannelMode, VisualizerOrientation, VisualizerStyle,
};
use wheel_lib::operations::{compressor, metadata_ops, video_ops};
use wheel_lib::settings::{AppSettings, CompressionPreset};
use std::fs;
use std::process::Command;
use std::sync::atomic::AtomicBool;

/// Run manually via `cargo test --test ffmpeg_live_e2e -- --ignored --nocapture`
#[test]
#[ignore]
fn ffmpeg_download_and_real_av_pipelines() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let ffmpeg_exe = match ffmpeg::resolve_ffmpeg("") {
        Some(p) if ffmpeg::check_health(&p.to_string_lossy()).status == "ready" => p,
        _ => rt
            .block_on(ffmpeg::download_ffmpeg(|p, msg| {
                println!("[dl {:.0}%] {msg}", p * 100.0);
            }))
            .expect("download_ffmpeg failed"),
    };
    let ff = ffmpeg_exe.to_string_lossy().to_string();
    let health = ffmpeg::check_health(&ff);
    assert_eq!(health.status, "ready", "FFmpeg health: {:?}", health);
    println!("Verified FFmpeg {} with {} encoders", health.version.as_deref().unwrap_or("?"), health.encoders.len());

    let dir = std::env::temp_dir().join(format!("ot-av-e2e-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    let cancel = AtomicBool::new(false);
    let mut cfg = AppSettings::default();
    cfg.ffmpeg_path = ff.clone();

    // Synthesize 2-second test audio WAV (stereo sine) and 2-second test video MP4 (colorbars + sine)
    let wav_src = dir.join("tone.wav");
    let st = Command::new(&ffmpeg_exe)
        .args(["-y", "-f", "lavfi", "-i", "sine=frequency=440:duration=2", "-ac", "2", wav_src.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(st.status.success(), "generate wav: {}", String::from_utf8_lossy(&st.stderr));

    let mp4_src = dir.join("clip.mp4");
    let st2 = Command::new(&ffmpeg_exe)
        .args([
            "-y",
            "-f", "lavfi", "-i", "testsrc=duration=2:size=320x240:rate=24",
            "-f", "lavfi", "-i", "sine=frequency=523:duration=2",
            "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest",
            mp4_src.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(st2.status.success(), "generate mp4: {}", String::from_utf8_lossy(&st2.stderr));

    // Audio format conversions
    for &(fmt, ext) in &[
        (FileFormat::Mp3, "mp3"),
        (FileFormat::M4a, "m4a"),
        (FileFormat::Flac, "flac"),
        (FileFormat::Ogg, "ogg"),
        (FileFormat::Opus, "opus"),
    ] {
        let dest = dir.join(format!("out.{ext}"));
        let out = convert_file(ConversionRequest {
            source: &wav_src,
            source_format: FileFormat::Wav,
            target: fmt,
            destination: &dest,
            settings: &cfg,
            cancel: &cancel,
            on_progress: &|_| {},
        })
        .unwrap();
        assert!(fs::metadata(&out).unwrap().len() > 200, "empty {ext}");
    }

    // Audio tools: loudness, waveform, normalize, trim, channels, bleep, visualizer
    let loud = audio_ops::measure_loudness(&wav_src, &ff).unwrap();
    assert!(loud.integrated.is_finite());
    let wave = audio_ops::waveform_buckets(&wav_src, 32, &ff);
    assert_eq!(wave.len(), 32);

    let norm_out = dir.join("norm.m4a");
    audio_ops::normalize(&wav_src, -14.0, 11.0, -1.0, &norm_out, FileFormat::M4a, &ff, &cancel, &|_| {}).unwrap();
    assert!(norm_out.is_file());

    let trim_a = dir.join("trim.m4a");
    audio_ops::trim(&wav_src, 0.2, 1.4, &trim_a, FileFormat::M4a, &ff, &cancel, &|_| {}).unwrap();
    assert!(trim_a.is_file());

    let chan_a = dir.join("mono.m4a");
    audio_ops::convert_channels(&wav_src, ChannelMode::Mono, 1.0, 1.0, &chan_a, FileFormat::M4a, &ff, &cancel, &|_| {}).unwrap();
    assert!(chan_a.is_file());

    let bleep_a = dir.join("bleep.m4a");
    audio_ops::bleep(&wav_src, &[BleepRange { id: "1".into(), start: 0.4, end: 0.9 }], 1000.0, &bleep_a, FileFormat::M4a, &ff, &cancel, &|_| {}).unwrap();
    assert!(bleep_a.is_file());

    let vis_mp4 = dir.join("vis.mp4");
    audio_ops::visualize(&wav_src, VisualizerStyle::Bars, VisualizerOrientation::Square, "#ff5c0f", "#111318", None, &vis_mp4, &ff, &cancel, &|_| {}).unwrap();
    assert!(fs::metadata(&vis_mp4).unwrap().len() > 1000);

    // Video conversions & all 7 video tools + video compressor + metadata
    let probe = video_ops::probe_media_info(&mp4_src, &ff);
    assert_eq!((probe.width, probe.height), (320, 240));
    assert!(probe.has_audio && probe.has_video && probe.duration > 1.5);

    let webm_out = dir.join("out.webm");
    convert_file(ConversionRequest {
        source: &mp4_src,
        source_format: FileFormat::Mp4,
        target: FileFormat::Webm,
        destination: &webm_out,
        settings: &cfg,
        cancel: &cancel,
        on_progress: &|_| {},
    })
    .unwrap();
    assert!(webm_out.is_file());

    let gif_out = dir.join("out.gif");
    convert_file(ConversionRequest {
        source: &mp4_src,
        source_format: FileFormat::Mp4,
        target: FileFormat::Gif,
        destination: &gif_out,
        settings: &cfg,
        cancel: &cancel,
        on_progress: &|_| {},
    })
    .unwrap();
    assert!(gif_out.is_file());

    let trim_v = dir.join("vtrim.mp4");
    video_ops::trim(&mp4_src, 0.2, 1.5, &trim_v, &ff, &cancel, &|_| {}).unwrap();
    assert!(trim_v.is_file());

    let crop_v = dir.join("vcrop.mp4");
    video_ops::crop(&mp4_src, 20, 20, 160, 120, None, None, &crop_v, &ff, &cancel, &|_| {}).unwrap();
    assert_eq!(video_ops::probe_media_info(&crop_v, &ff).width, 160);

    let speed_v = dir.join("vspeed.mp4");
    video_ops::change_speed(&mp4_src, 1.5, true, &speed_v, &ff, &cancel, &|_| {}).unwrap();
    assert!(video_ops::probe_media_info(&speed_v, &ff).duration < 1.6);

    let join_v = dir.join("vjoin.mp4");
    video_ops::join_videos(&[mp4_src.clone(), trim_v.clone()], &join_v, &ff, &cancel, &|_| {}).unwrap();
    assert!(video_ops::probe_media_info(&join_v, &ff).duration > 2.5);

    let snap_img = video_ops::snapshot(&mp4_src, 0.5, &ff).unwrap();
    assert_eq!(snap_img.width(), 320);

    let split_dir = dir.join("vsplit");
    let splits = video_ops::split(&mp4_src, &[1.0], probe.duration, &split_dir, &ff, &cancel, &|_| {}).unwrap();
    assert_eq!(splits.len(), 2);

    let redact_v = dir.join("vredact.mp4");
    video_ops::redact(
        &mp4_src,
        &[RedactionBox {
            id: "1".into(),
            rect: RectNorm { x: 0.2, y: 0.2, width: 0.4, height: 0.4 },
            style: RedactionStyle::Blur,
            color: "#000000".into(),
            start: 0.0,
            end: Some(1.0),
            label: "Mask".into(),
        }],
        &redact_v,
        &ff,
        &cancel,
        &|_| {},
    )
    .unwrap();
    assert!(redact_v.is_file());

    let comp_v = dir.join("vcomp.mp4");
    compressor::compress(&mp4_src, CompressionPreset::Strong, 0, None, &comp_v, &ff, &cancel, &|_| {}).unwrap();
    assert!(comp_v.is_file());

    let meta_v = dir.join("vmeta.mp4");
    metadata_ops::write_metadata(
        &mp4_src,
        &[MetadataField {
            id: "ff.format.title".into(),
            group: "Format".into(),
            key: "title".into(),
            value: "Wheel Verified".into(),
            editable: true,
            sensitive: false,
        }],
        false,
        false,
        &meta_v,
        &ff,
        &cancel,
        &|_| {},
    )
    .unwrap();
    let read_meta = metadata_ops::read_metadata(&meta_v, &ff);
    assert!(read_meta.iter().any(|f| f.key == "title" && f.value == "Wheel Verified"));

    let _ = fs::remove_dir_all(dir);
}
