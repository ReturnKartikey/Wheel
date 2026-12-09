use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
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
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    html_url: String,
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

pub async fn check_updates(current_version: &str) -> UpdateCheckResult {
    let repo_slug = option_env!("WHEEL_GITHUB_REPO").unwrap_or("ReturnKartikey/Wheel");
    let fallback_url = if repo_slug.is_empty() {
        String::new()
    } else {
        format!("https://github.com/{repo_slug}/releases?version={current_version}")
    };

    if repo_slug.is_empty() {
        return UpdateCheckResult {
            current_version: current_version.to_string(),
            latest_version: None,
            update_available: false,
            checked: false,
            error: Some("No release repository configured in this build.".into()),
            release_url: fallback_url,
        };
    }

    let endpoint = format!("https://api.github.com/repos/{repo_slug}/releases/latest");
    let client = match reqwest::Client::builder()
        .user_agent("Wheel-Windows-UpdateChecker")
        .timeout(std::time::Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return UpdateCheckResult {
                current_version: current_version.to_string(),
                latest_version: None,
                update_available: false,
                checked: false,
                error: Some(format!("HTTP client error: {e}")),
                release_url: fallback_url,
            };
        }
    };

    match client
        .get(&endpoint)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(release) = resp.json::<GitHubRelease>().await {
                if !release.draft && !release.prerelease {
                    let remote = parse_semver(&release.tag_name);
                    let local = parse_semver(current_version);
                    let newer = match (remote, local) {
                        (Some(r), Some(l)) => r > l,
                        _ => false,
                    };
                    return UpdateCheckResult {
                        current_version: current_version.to_string(),
                        latest_version: Some(release.tag_name),
                        update_available: newer,
                        checked: true,
                        error: None,
                        release_url: if release.html_url.is_empty() {
                            fallback_url
                        } else {
                            release.html_url
                        },
                    };
                }
            }
            UpdateCheckResult {
                current_version: current_version.to_string(),
                latest_version: None,
                update_available: false,
                checked: true,
                error: None,
                release_url: fallback_url,
            }
        }
        Ok(resp) => UpdateCheckResult {
            current_version: current_version.to_string(),
            latest_version: None,
            update_available: false,
            checked: false,
            error: Some(format!("Release feed unavailable (HTTP {}).", resp.status().as_u16())),
            release_url: fallback_url,
        },
        Err(_) => UpdateCheckResult {
            current_version: current_version.to_string(),
            latest_version: None,
            update_available: false,
            checked: false,
            error: Some("Unable to reach update server.".into()),
            release_url: fallback_url,
        },
    }
}
