use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn diagnostics_dir() -> PathBuf {
    std::env::temp_dir().join("Wheel-Diagnostics")
}

pub fn log_file_path() -> PathBuf {
    diagnostics_dir().join("debug.log")
}

pub fn report_file_path() -> PathBuf {
    diagnostics_dir().join("system-report.txt")
}

fn format_utc_timestamp() -> String {
    let dur = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let total_secs = dur.as_secs() as i64;
    let millis = dur.subsec_millis();
    let days = total_secs.div_euclid(86_400);
    let secs_of_day = total_secs.rem_euclid(86_400);
    let hh = secs_of_day / 3600;
    let mm = (secs_of_day % 3600) / 60;
    let ss = secs_of_day % 60;

    // Howard Hinnant civil-from-days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}.{millis:03}Z")
}

pub fn log_with_level(level: &str, area: &str, message: &str) {
    if std::env::var("WHEEL_DISABLE_LOGS").ok().as_deref() == Some("1") {
        return;
    }
    let _guard = LOG_LOCK.lock().ok();
    let file = log_file_path();
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(meta) = fs::metadata(&file) {
        if meta.len() > 2_000_000 {
            let prev = diagnostics_dir().join("debug.prev.log");
            let _ = fs::remove_file(&prev);
            let _ = fs::rename(&file, &prev);
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&file) {
        let ts = format_utc_timestamp();
        let cleaned: String = message
            .chars()
            .take(4000)
            .map(|c| if c == '\r' || c == '\n' { ' ' } else { c })
            .collect();
        let _ = writeln!(f, "[{ts}] [{level}] [{area}] {cleaned}");
    }
}

pub fn log(message: &str) {
    log_with_level("INFO", "app", message);
}

pub fn log_info(area: &str, message: &str) {
    log_with_level("INFO", area, message);
}

pub fn log_warn(area: &str, message: &str) {
    log_with_level("WARN", area, message);
}

pub fn log_error(area: &str, message: &str) {
    log_with_level("ERROR", area, message);
}

pub fn write_diagnostic_report(
    app_version: &str,
    settings: &crate::settings::AppSettings,
    last_update: Option<&UpdateCheckResult>,
) -> PathBuf {
    let dir = diagnostics_dir();
    let _ = fs::create_dir_all(&dir);
    let ff = crate::engines::ffmpeg::check_health(&settings.ffmpeg_path);
    let hw_encoders: Vec<&str> = ["h264_nvenc", "h264_qsv", "h264_amf", "hevc_nvenc"]
        .into_iter()
        .filter(|e| ff.encoders.iter().any(|x| x == e))
        .collect();

    let mut out = String::new();
    out.push_str("=== Wheel Diagnostics Report ===\n");
    out.push_str(&format!("Generated UTC : {}\n", format_utc_timestamp()));
    out.push_str(&format!("App Version   : {}\n", app_version));
    out.push_str(&format!(
        "OS / Arch     : {} / {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    if let Ok(exe) = std::env::current_exe() {
        out.push_str(&format!("Executable    : {}\n", exe.display()));
    }
    out.push_str(&format!(
        "Config File   : {}\n",
        crate::settings::AppSettings::config_path().display()
    ));

    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        out.push_str(&format!("Primary Screen: {}x{}\n", sw, sh));
    }

    out.push_str("\n--- Settings Summary ---\n");
    out.push_str(&format!("Output Location  : {:?}\n", settings.output_location));
    out.push_str(&format!("Reveal Explorer  : {}\n", settings.reveal_in_explorer));
    out.push_str(&format!(
        "Delete Original  : {}\n",
        settings.delete_original_after_conversion
    ));
    out.push_str(&format!("Launch at Login  : {}\n", settings.launch_at_login));
    out.push_str(&format!("Start Minimized  : {}\n", settings.start_minimized_to_tray));
    out.push_str(&format!("Close to Tray    : {}\n", settings.minimize_to_tray_on_close));
    out.push_str(&format!("Auto Check Update: {} (Channel: {:?})\n", settings.auto_check_updates, settings.update_channel));
    out.push_str(&format!("Drag Wheels      : {}\n", settings.enable_drag_wheels));
    out.push_str(&format!("Excluded Apps    : {}\n", settings.excluded_applications.len()));
    out.push_str(&format!(
        "Appearance       : {:?}, AccentSync: {}, HUD: {} ({:?}, {:?}), Wheel: {:?} ({}px), ReduceMotion: {}\n",
        settings.appearance_mode,
        settings.sync_windows_accent,
        settings.show_progress_island,
        settings.progress_style,
        settings.notch_surface,
        settings.wheel_style,
        settings.wheel_size,
        settings.reduce_motion
    ));
    out.push_str(&format!(
        "Formats / Encoding: JPEG {}%, Preset {:?}, Resize {}, EXIF {}, PDF {} DPI, HWAccel {:?}\n",
        (settings.jpeg_quality * 100.0).round() as u32,
        settings.compression_preset,
        settings.compression_resize_long_edge,
        settings.preserve_metadata,
        settings.pdf_compression_dpi,
        settings.hw_accel
    ));

    out.push_str("\n--- FFmpeg Engine ---\n");
    out.push_str(&format!("Status        : {}\n", ff.status));
    out.push_str(&format!("Version       : {}\n", ff.version.as_deref().unwrap_or("none")));
    out.push_str(&format!("Path          : {}\n", ff.path.as_deref().unwrap_or("unresolved")));
    out.push_str(&format!("Encoders      : {} total\n", ff.encoders.len()));
    out.push_str(&format!(
        "HW Encoders   : {}\n",
        if hw_encoders.is_empty() { "none detected".to_string() } else { hw_encoders.join(", ") }
    ));
    if let Some(reason) = ff.reason.as_deref() {
        out.push_str(&format!("Failure Reason: {reason}\n"));
    }

    out.push_str("\n--- Updater ---\n");
    if let Some(u) = last_update {
        out.push_str(&format!(
            "Checked: {} | Latest: {} | UpdateAvailable: {} | Error: {}\n",
            u.checked,
            u.latest_version.as_deref().unwrap_or("none"),
            u.update_available,
            u.error.as_deref().unwrap_or("none")
        ));
    } else {
        out.push_str("No update check cached in this session yet.\n");
    }

    out.push_str("\n--- Recent debug.log Tail (last 120 lines) ---\n");
    if let Ok(log_txt) = fs::read_to_string(log_file_path()) {
        let lines: Vec<&str> = log_txt.lines().collect();
        let start = lines.len().saturating_sub(120);
        for line in &lines[start..] {
            out.push_str(line);
            out.push('\n');
        }
    } else {
        out.push_str("(debug.log not created yet)\n");
    }

    let report_path = report_file_path();
    let _ = fs::write(&report_path, out);
    report_path
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub checked: bool,
    pub error: Option<String>,
    pub release_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: Option<u64>,
    pub release_notes: Option<String>,
    pub checked_at_ms: Option<u64>,
}

fn now_millis() -> Option<u64> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    html_url: String,
    body: Option<String>,
    assets: Option<Vec<GitHubAsset>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SemverKey {
    major: u64,
    minor: u64,
    patch: u64,
    is_stable: bool,
    pre_num: u64,
}

fn parse_semver(s: &str) -> Option<SemverKey> {
    let trimmed = s.trim().strip_prefix('v').unwrap_or(s.trim());
    let (core, pre_part) = match trimmed.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (trimmed, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let pre_num = pre_part
        .and_then(|p| {
            p.split(['.', '-', '_'])
                .filter_map(|tok| tok.parse::<u64>().ok())
                .next_back()
        })
        .unwrap_or(0);
    Some(SemverKey {
        major: parts[0].parse().ok()?,
        minor: parts[1].parse().ok()?,
        patch: parts[2].parse().ok()?,
        is_stable: pre_part.is_none(),
        pre_num,
    })
}

fn pick_windows_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            n.ends_with("-setup.exe") || n.ends_with("setup.exe")
        })
        .or_else(|| assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".msi")))
        .or_else(|| {
            assets.iter().find(|a| {
                let n = a.name.to_ascii_lowercase();
                n.contains("portable") && n.ends_with(".zip")
            })
        })
}

pub async fn check_updates(
    current_version: &str,
    channel: crate::settings::UpdateChannel,
) -> UpdateCheckResult {
    let repo_slug = option_env!("WHEEL_GITHUB_REPO").unwrap_or("ReturnKartikey/Wheel");
    let fallback_url = format!("https://github.com/{repo_slug}/releases");

    let empty_err = |msg: Option<String>, checked: bool| UpdateCheckResult {
        current_version: current_version.to_string(),
        latest_version: None,
        update_available: false,
        checked,
        error: msg,
        release_url: fallback_url.clone(),
        download_url: None,
        asset_name: None,
        asset_size: None,
        release_notes: None,
        checked_at_ms: now_millis(),
    };

    if repo_slug.is_empty() {
        return empty_err(Some("No release repository configured in this build.".into()), false);
    }

    let endpoint = match channel {
        crate::settings::UpdateChannel::Stable => {
            format!("https://api.github.com/repos/{repo_slug}/releases/latest")
        }
        crate::settings::UpdateChannel::Beta => {
            format!("https://api.github.com/repos/{repo_slug}/releases?per_page=15")
        }
    };
    let client = match reqwest::Client::builder()
        .user_agent("Wheel-Windows-UpdateChecker")
        .timeout(std::time::Duration::from_secs(12))
        .build()
    {
        Ok(c) => c,
        Err(e) => return empty_err(Some(format!("HTTP client error: {e}")), false),
    };

    let build_result = |release: GitHubRelease| -> UpdateCheckResult {
        let remote = parse_semver(&release.tag_name);
        let local = parse_semver(current_version);
        let newer = match (remote, local) {
            (Some(r), Some(l)) => r > l,
            _ => false,
        };
        let asset = release
            .assets
            .as_deref()
            .and_then(pick_windows_asset);
        let notes = release
            .body
            .as_deref()
            .map(|s| s.trim().chars().take(6000).collect::<String>())
            .filter(|s| !s.is_empty());
        let res = UpdateCheckResult {
            current_version: current_version.to_string(),
            latest_version: Some(release.tag_name),
            update_available: newer,
            checked: true,
            error: None,
            release_url: if release.html_url.is_empty() {
                fallback_url.clone()
            } else {
                release.html_url
            },
            download_url: asset.map(|a| a.browser_download_url.clone()),
            asset_name: asset.map(|a| a.name.clone()),
            asset_size: asset.map(|a| a.size),
            release_notes: notes,
            checked_at_ms: now_millis(),
        };
        log_info(
            "updater",
            &format!(
                "checked {:?} channel: current={} latest={} available={} asset={}",
                channel,
                res.current_version,
                res.latest_version.as_deref().unwrap_or("none"),
                res.update_available,
                res.asset_name.as_deref().unwrap_or("none")
            ),
        );
        res
    };

    match client
        .get(&endpoint)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            match channel {
                crate::settings::UpdateChannel::Stable => {
                    if let Ok(release) = resp.json::<GitHubRelease>().await {
                        if !release.draft && !release.prerelease {
                            return build_result(release);
                        }
                    }
                }
                crate::settings::UpdateChannel::Beta => {
                    if let Ok(releases) = resp.json::<Vec<GitHubRelease>>().await {
                        if let Some(release) = releases
                            .into_iter()
                            .filter(|r| !r.draft)
                            .max_by_key(|r| parse_semver(&r.tag_name))
                        {
                            return build_result(release);
                        }
                    }
                }
            }
            empty_err(None, true)
        }
        Ok(resp) if resp.status().as_u16() == 404 => {
            log_warn("updater", "GitHub releases endpoint returned 404 (no published releases yet)");
            empty_err(Some("No published GitHub releases found yet.".into()), true)
        }
        Ok(resp) => {
            let code = resp.status().as_u16();
            log_warn("updater", &format!("GitHub releases returned HTTP {code}"));
            empty_err(Some(format!("Release check returned HTTP {code}.")), false)
        }
        Err(e) => {
            log_warn("updater", &format!("update check network error: {e}"));
            empty_err(Some("Unable to reach GitHub update server.".into()), false)
        }
    }
}

fn is_allowed_update_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://github.com/")
        || lower.starts_with("https://objects.githubusercontent.com/")
        || lower.starts_with("https://release-assets.githubusercontent.com/")
}

fn sanitize_asset_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() {
        "Wheel_update-setup.exe".to_string()
    } else {
        cleaned
    }
}

pub async fn download_and_launch_update(
    download_url: &str,
    asset_name: &str,
    current_exe: PathBuf,
    on_progress: impl Fn(f64, &str) + Send,
) -> Result<bool, String> {
    if !is_allowed_update_url(download_url) {
        log_error("updater", &format!("blocked untrusted update URL: {download_url}"));
        return Err("Refusing update download from untrusted host.".into());
    }
    log_info("updater", &format!("starting update download asset={asset_name}"));
    on_progress(0.03, "Connecting to GitHub release…");

    let client = reqwest::Client::builder()
        .user_agent("Wheel-Windows-Updater")
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| format!("Failed creating HTTP client: {e}"))?;

    let resp = client
        .get(download_url)
        .send()
        .await
        .map_err(|e| format!("Failed downloading update: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Update download failed (HTTP {}).", resp.status().as_u16()));
    }

    let total = resp.content_length().unwrap_or(0);
    let safe_name = sanitize_asset_filename(asset_name);
    let stage_dir = std::env::temp_dir().join("Wheel-Update");
    fs::create_dir_all(&stage_dir).map_err(|e| format!("Failed creating temp dir: {e}"))?;
    let dest_path = stage_dir.join(&safe_name);
    let part_path = stage_dir.join(format!("{safe_name}.part"));

    let mut file = File::create(&part_path).map_err(|e| format!("Failed creating update file: {e}"))?;
    let mut stream = resp.bytes_stream();
    let mut received: u64 = 0;

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| format!("Download interrupted: {e}"))?;
        file.write_all(&chunk)
            .map_err(|e| format!("Failed writing update installer: {e}"))?;
        received += chunk.len() as u64;
        if total > 0 {
            let pct = (received as f64 / total as f64).clamp(0.05, 0.96);
            on_progress(
                pct,
                &format!(
                    "Downloading {:.1} / {:.1} MB…",
                    received as f64 / (1024.0 * 1024.0),
                    total as f64 / (1024.0 * 1024.0)
                ),
            );
        } else {
            on_progress(
                0.5,
                &format!("Downloading {:.1} MB…", received as f64 / (1024.0 * 1024.0)),
            );
        }
    }
    file.flush().ok();
    drop(file);

    if received < 512 * 1024 {
        let _ = fs::remove_file(&part_path);
        return Err("Downloaded update package is unexpectedly small or incomplete.".into());
    }

    if dest_path.exists() {
        let _ = fs::remove_file(&dest_path);
    }
    fs::rename(&part_path, &dest_path).map_err(|e| format!("Failed finalizing update file: {e}"))?;
    on_progress(1.0, "Launching updater…");

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;

        let lower = safe_name.to_ascii_lowercase();
        let dest_str = dest_path.to_string_lossy().to_string();

        if lower.ends_with(".exe") {
            let install_dir = std::env::var_os("LOCALAPPDATA")
                .map(|p| PathBuf::from(p).join("Wheel").join("wheel.exe"))
                .filter(|p| p.exists())
                .unwrap_or_else(|| current_exe.clone());
            let installed_str = install_dir.to_string_lossy().to_string();
            // Wait briefly for current wheel.exe to exit cleanly, install silently (/S), then relaunch Wheel
            let script = format!(
                "ping 127.0.0.1 -n 2 >nul & \"{dest_str}\" /S & start \"\" \"{installed_str}\""
            );
            std::process::Command::new("cmd.exe")
                .args(["/C", &script])
                .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
                .spawn()
                .map_err(|e| format!("Failed launching installer: {e}"))?;
            return Ok(true);
        } else if lower.ends_with(".msi") {
            let script = format!("ping 127.0.0.1 -n 2 >nul & msiexec /i \"{dest_str}\" /passive");
            std::process::Command::new("cmd.exe")
                .args(["/C", &script])
                .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
                .spawn()
                .map_err(|e| format!("Failed launching MSI installer: {e}"))?;
            return Ok(true);
        } else {
            let _ = crate::operations::file_actions::reveal_in_explorer(&[dest_path]);
            return Ok(false);
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (dest_path, current_exe);
        Ok(false)
    }
}
