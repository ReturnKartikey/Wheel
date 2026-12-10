use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FFmpegHealth {
    pub status: String, // "missing" | "broken" | "ready"
    pub path: Option<String>,
    pub version: Option<String>,
    pub reason: Option<String>,
    pub encoders: Vec<String>,
}

pub fn local_bin_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("Wheel"));
    base.join("Wheel").join("bin")
}

pub fn resolve_ffmpeg(configured: &str) -> Option<PathBuf> {
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                dir.join("ffmpeg.exe"),
                dir.join("resources").join("ffmpeg").join("ffmpeg.exe"),
                dir.join("resources").join("ffmpeg.exe"),
            ] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    let managed = local_bin_dir().join("ffmpeg.exe");
    if managed.is_file() {
        return Some(managed);
    }
    which_in_path("ffmpeg.exe").or_else(|| which_in_path("ffmpeg"))
}

pub fn resolve_ffprobe(configured: &str) -> Option<PathBuf> {
    if let Some(ffmpeg) = resolve_ffmpeg(configured) {
        if let Some(dir) = ffmpeg.parent() {
            let sibling = dir.join("ffprobe.exe");
            if sibling.is_file() {
                return Some(sibling);
            }
            let sibling_unix = dir.join("ffprobe");
            if sibling_unix.is_file() {
                return Some(sibling_unix);
            }
        }
    }
    let managed = local_bin_dir().join("ffprobe.exe");
    if managed.is_file() {
        return Some(managed);
    }
    which_in_path("ffprobe.exe").or_else(|| which_in_path("ffprobe"))
}

fn which_in_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn new_cmd(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn check_health(configured: &str) -> FFmpegHealth {
    let Some(exe) = resolve_ffmpeg(configured) else {
        return FFmpegHealth {
            status: "missing".into(),
            path: None,
            version: None,
            reason: None,
            encoders: vec![],
        };
    };
    let output = match new_cmd(&exe).args(["-hide_banner", "-version"]).output() {
        Ok(o) => o,
        Err(e) => {
            return FFmpegHealth {
                status: "broken".into(),
                path: Some(exe.to_string_lossy().to_string()),
                version: None,
                reason: Some(e.to_string()),
                encoders: vec![],
            };
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let first = stdout.lines().next().unwrap_or("").trim();
    if !output.status.success() || !first.starts_with("ffmpeg version") {
        let msg = if stderr.trim().is_empty() { stdout.clone() } else { stderr };
        return FFmpegHealth {
            status: "broken".into(),
            path: Some(exe.to_string_lossy().to_string()),
            version: None,
            reason: Some(summarize_output(&msg)),
            encoders: vec![],
        };
    }
    let raw_version = first
        .strip_prefix("ffmpeg version ")
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or("");
    let version = raw_version
        .split('-')
        .next()
        .unwrap_or(raw_version)
        .trim()
        .to_string();
    let encoders: Vec<String> = available_encoders(&exe).into_iter().collect();
    FFmpegHealth {
        status: "ready".into(),
        path: Some(exe.to_string_lossy().to_string()),
        version: Some(version),
        reason: None,
        encoders,
    }
}

pub fn available_encoders(exe: &Path) -> HashSet<String> {
    let Ok(output) = new_cmd(exe).args(["-hide_banner", "-encoders"]).output() else {
        return HashSet::new();
    };
    if !output.status.success() {
        return HashSet::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let flags = parts.next()?;
            let name = parts.next()?;
            if flags.len() == 6 && matches!(flags.chars().next(), Some('V' | 'A' | 'S')) && name != "=" {
                Some(name.to_string())
            } else {
                None
            }
        })
        .collect()
}

pub fn summarize_output(output: &str) -> String {
    let lines: Vec<&str> = output.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    for line in &lines {
        if line.contains("Unknown encoder")
            || line.contains("Encoder not found")
            || line.contains("Invalid data found")
            || line.contains("Permission denied")
        {
            return (*line).to_string();
        }
    }
    lines.last().copied().unwrap_or(output).to_string()
}

pub fn probe_duration(configured: &str, source: &Path) -> Option<f64> {
    let probe = resolve_ffprobe(configured)?;
    let out = new_cmd(&probe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(source)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
}

pub fn run_capture(configured: &str, args: &[String], purpose: &str) -> Result<(String, String), String> {
    let exe = resolve_ffmpeg(configured).ok_or_else(|| {
        format!("{purpose} needs FFmpeg. Install it via Settings → Formats or choose ffmpeg.exe.")
    })?;
    let out = new_cmd(&exe)
        .args(["-hide_banner", "-y", "-nostdin"])
        .args(args)
        .output()
        .map_err(|e| {
            crate::updater::log_error("ffmpeg", &format!("{purpose} spawn failed: {e}"));
            format!("Failed starting FFmpeg: {e}")
        })?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !out.status.success() {
        let msg = if stderr.trim().is_empty() { &stdout } else { &stderr };
        let summary = summarize_output(msg);
        crate::updater::log_error("ffmpeg", &format!("{purpose} failed (exit={:?}): {summary}", out.status.code()));
        return Err(format!("ffmpeg failed: {summary}"));
    }
    Ok((stdout, stderr))
}

pub fn run_streaming(
    configured: &str,
    args: &[String],
    purpose: &str,
    duration: Option<f64>,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let exe = resolve_ffmpeg(configured).ok_or_else(|| {
        format!("{purpose} needs FFmpeg. Install it via Settings → Formats or choose ffmpeg.exe.")
    })?;

    let mut child = new_cmd(&exe)
        .args(["-hide_banner", "-y", "-nostdin", "-progress", "pipe:1", "-loglevel", "error"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            crate::updater::log_error("ffmpeg", &format!("{purpose} stream spawn failed: {e}"));
            format!("Failed starting FFmpeg: {e}")
        })?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let err_handle = std::thread::spawn(move || -> String {
        let mut buf = String::new();
        if let Some(s) = stderr {
            let _ = s.take(262_144).read_to_string(&mut buf);
        }
        buf
    });

    if let Some(out) = stdout {
        let reader = BufReader::new(out);
        let start = Instant::now();
        for line in reader.lines().map_while(Result::ok) {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Cancelled.".into());
            }
            if start.elapsed() > Duration::from_secs(300) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("FFmpeg job timed out after 300 seconds.".into());
            }
            if let Some(val) = line.strip_prefix("out_time_ms=") {
                if let (Ok(ms), Some(dur)) = (val.trim().parse::<f64>(), duration) {
                    if dur > 0.0 {
                        let frac = (ms / 1_000_000.0 / dur).clamp(0.0, 1.0);
                        on_progress(frac);
                    }
                }
            }
        }
    }

    let status = child.wait().map_err(|e| format!("FFmpeg wait failed: {e}"))?;
    let err_text = err_handle.join().unwrap_or_default();

    if cancel.load(Ordering::Relaxed) {
        return Err("Cancelled.".into());
    }
    if !status.success() {
        let summary = summarize_output(&err_text);
        crate::updater::log_error("ffmpeg", &format!("{purpose} failed (exit={:?}): {summary}", status.code()));
        return Err(format!("ffmpeg failed: {summary}"));
    }
    on_progress(1.0);
    Ok(())
}

pub fn timecode(seconds: f64) -> String {
    let clamped = if seconds.is_finite() { seconds.max(0.0) } else { 0.0 };
    let total_int = clamped.floor() as u64;
    let hours = total_int / 3600;
    let minutes = (total_int % 3600) / 60;
    let secs = clamped - (hours * 3600 + minutes * 60) as f64;
    format!("{hours:02}:{minutes:02}:{secs:06.3}")
}

/// Opt-in FFmpeg downloader triggered strictly by user button click in Settings.
pub async fn download_ffmpeg(on_progress: impl Fn(f64, &str)) -> Result<PathBuf, String> {
    let url = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
    crate::updater::log_info("ffmpeg", "starting FFmpeg static binary download");
    on_progress(0.02, "Connecting to FFmpeg mirror…");

    let client = reqwest::Client::builder()
        .user_agent("Wheel-Windows")
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("FFmpeg server returned HTTP {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    let bin_dir = local_bin_dir();
    fs::create_dir_all(&bin_dir).map_err(|e| format!("Cannot create bin dir: {e}"))?;

    let temp_zip = std::env::temp_dir().join(format!("wheel-ffmpeg-{}.zip", uuid::Uuid::new_v4()));
    struct TempFileGuard(PathBuf);
    impl Drop for TempFileGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _zip_guard = TempFileGuard(temp_zip.clone());

    {
        let mut out = fs::File::create(&temp_zip).map_err(|e| e.to_string())?;
        let mut stream = resp.bytes_stream();
        let mut downloaded: u64 = 0;
        while let Some(chunk) = stream.next().await {
            let data = chunk.map_err(|e| format!("Download interrupted: {e}"))?;
            std::io::Write::write_all(&mut out, &data).map_err(|e| e.to_string())?;
            downloaded += data.len() as u64;
            if total > 0 {
                let p = 0.05 + 0.75 * (downloaded as f64 / total as f64);
                on_progress(p, &format!("Downloading FFmpeg ({:.1} / {:.1} MB)…", downloaded as f64 / 1_048_576.0, total as f64 / 1_048_576.0));
            } else {
                on_progress(0.4, &format!("Downloading FFmpeg ({:.1} MB)…", downloaded as f64 / 1_048_576.0));
            }
        }
    }

    on_progress(0.84, "Extracting ffmpeg.exe & ffprobe.exe…");
    let ffmpeg_dest = bin_dir.join("ffmpeg.exe");
    let ffprobe_dest = bin_dir.join("ffprobe.exe");
    let zip_clone = temp_zip.clone();
    let ff_clone = ffmpeg_dest.clone();
    let fp_clone = ffprobe_dest.clone();

    tokio::task::spawn_blocking(move || -> Result<(), String> {
        let zip_file = fs::File::open(&zip_clone).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(zip_file).map_err(|e| format!("Invalid FFmpeg archive: {e}"))?;
        let mut found_ffmpeg = false;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().map_err(|e| format!("Invalid ZIP entry: {e}"))?.replace('\\', "/");
            if name.ends_with("/bin/ffmpeg.exe") || name == "ffmpeg.exe" {
                let tmp = ff_clone.with_extension("exe.tmp");
                {
                    let mut out = fs::File::create(&tmp).map_err(|e| e.to_string())?;
                    std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                }
                let _ = fs::remove_file(&ff_clone);
                fs::rename(&tmp, &ff_clone).map_err(|e| e.to_string())?;
                found_ffmpeg = true;
            } else if name.ends_with("/bin/ffprobe.exe") || name == "ffprobe.exe" {
                let tmp = fp_clone.with_extension("exe.tmp");
                {
                    let mut out = fs::File::create(&tmp).map_err(|e| e.to_string())?;
                    std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                }
                let _ = fs::remove_file(&fp_clone);
                fs::rename(&tmp, &fp_clone).map_err(|e| e.to_string())?;
            }
        }
        if !found_ffmpeg {
            return Err("ffmpeg.exe was not found in the downloaded archive.".into());
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("FFmpeg extraction task failed: {e}"))??;

    on_progress(0.95, "Verifying FFmpeg…");
    let ff_verify = ffmpeg_dest.clone();
    let health = tokio::task::spawn_blocking(move || check_health(&ff_verify.to_string_lossy()))
        .await
        .map_err(|e| format!("FFmpeg verification task failed: {e}"))?;
    if health.status != "ready" {
        let reason = health.reason.unwrap_or_else(|| "FFmpeg failed verification.".into());
        crate::updater::log_error("ffmpeg", &format!("downloaded FFmpeg failed health check: {reason}"));
        return Err(reason);
    }
    crate::updater::log_info(
        "ffmpeg",
        &format!(
            "installed FFmpeg {} ({} encoders)",
            health.version.as_deref().unwrap_or("unknown"),
            health.encoders.len()
        ),
    );
    on_progress(1.0, "FFmpeg ready.");
    Ok(ffmpeg_dest)
}
