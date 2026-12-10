use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn log_file_path() -> PathBuf {
    std::env::temp_dir()
        .join("Wheel-Diagnostics")
        .join("debug.log")
}

pub fn log(message: &str) {
    let enabled = std::env::var("WHEEL_DEBUG").ok().as_deref() == Some("1")
        || cfg!(debug_assertions);
    if !enabled {
        return;
    }
    let _guard = LOG_LOCK.lock().ok();
    let file = log_file_path();
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(meta) = fs::metadata(&file) {
        if meta.len() > 1_000_000 {
            let _ = fs::write(&file, b"");
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&file) {
        let truncated: String = message.chars().take(4000).collect();
        let _ = writeln!(f, "{}", truncated);
    }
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

fn parse_semver(s: &str) -> Option<[u64; 3]> {
    let clean = s.strip_prefix('v').unwrap_or(s).split('-').next()?;
    let parts: Vec<&str> = clean.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    Some([
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
    ])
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
            format!("https://api.github.com/repos/{repo_slug}/releases?per_page=10")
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
            .map(|s| s.trim().chars().take(600).collect::<String>())
            .filter(|s| !s.is_empty());
        UpdateCheckResult {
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
        }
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
                        if let Some(release) = releases.into_iter().find(|r| !r.draft) {
                            return build_result(release);
                        }
                    }
                }
            }
            empty_err(None, true)
        }
        Ok(resp) if resp.status().as_u16() == 404 => {
            empty_err(Some("No published GitHub releases found yet.".into()), true)
        }
        Ok(resp) => {
            empty_err(Some(format!("Release check returned HTTP {}.", resp.status().as_u16())), false)
        }
        Err(_) => empty_err(Some("Unable to reach GitHub update server.".into()), false),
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
        return Err("Refusing update download from untrusted host.".into());
    }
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
