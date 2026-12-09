use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CompressionPreset {
    Balanced,
    Strong,
}

impl CompressionPreset {
    pub fn image_quality(self) -> f64 {
        match self {
            Self::Balanced => 0.72,
            Self::Strong => 0.50,
        }
    }
    pub fn video_scale(self) -> f64 {
        match self {
            Self::Balanced => 1.0,
            Self::Strong => 0.75,
        }
    }
    pub fn video_bitrate_factor(self) -> f64 {
        match self {
            Self::Balanced => 0.60,
            Self::Strong => 0.35,
        }
    }
    pub fn audio_bitrate(self) -> u32 {
        match self {
            Self::Balanced => 128_000,
            Self::Strong => 64_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputLocation {
    BesideOriginal,
    Downloads,
    Desktop,
    Custom,
}

impl OutputLocation {
    pub fn resolve_dir(self, source: &Path, custom: &str) -> PathBuf {
        match self {
            Self::BesideOriginal => source
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(user_downloads_dir),
            Self::Downloads => user_downloads_dir(),
            Self::Desktop => user_desktop_dir(),
            Self::Custom => {
                let trimmed = custom.trim();
                if !trimmed.is_empty() && Path::new(trimmed).is_dir() {
                    PathBuf::from(trimmed)
                } else {
                    source.parent().map(PathBuf::from).unwrap_or_else(user_downloads_dir)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppearanceMode {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProgressStyle {
    Card,
    Pill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotchSurface {
    Black,
    Glass,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(default)]
pub struct AppSettings {
    pub excluded_applications: BTreeMap<String, String>,
    pub compression_preset: CompressionPreset,
    pub compression_resize_long_edge: u32,
    pub output_location: OutputLocation,
    pub custom_output_dir: String,
    pub reveal_in_explorer: bool,
    pub notch_surface: NotchSurface,
    pub progress_style: ProgressStyle,
    pub ffmpeg_path: String,
    pub launch_at_login: bool,
    pub enable_drag_wheels: bool,
    pub jpeg_quality: f64,
    pub appearance_mode: AppearanceMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            excluded_applications: BTreeMap::new(),
            compression_preset: CompressionPreset::Balanced,
            compression_resize_long_edge: 0,
            output_location: OutputLocation::BesideOriginal,
            custom_output_dir: String::new(),
            reveal_in_explorer: true,
            notch_surface: NotchSurface::Black,
            progress_style: ProgressStyle::Pill,
            ffmpeg_path: String::new(),
            launch_at_login: false,
            enable_drag_wheels: true,
            jpeg_quality: 0.90,
            appearance_mode: AppearanceMode::System,
        }
    }
}

impl AppSettings {
    pub fn config_dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("Wheel"));
        base.join("Wheel")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("settings.json")
    }

    pub fn first_launch_marker() -> PathBuf {
        Self::config_dir().join(".has_launched")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<AppSettings>(&raw) {
                parsed.jpeg_quality = parsed.jpeg_quality.clamp(0.3, 1.0);
                return parsed;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = Self::config_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Failed creating config dir: {e}"))?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(Self::config_path(), json).map_err(|e| format!("Failed saving settings: {e}"))?;
        Ok(())
    }
}

pub fn user_downloads_dir() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let p = PathBuf::from(profile).join("Downloads");
        if p.is_dir() {
            return p;
        }
    }
    std::env::temp_dir()
}

pub fn user_desktop_dir() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let p = PathBuf::from(profile).join("Desktop");
        if p.is_dir() {
            return p;
        }
    }
    std::env::temp_dir()
}
