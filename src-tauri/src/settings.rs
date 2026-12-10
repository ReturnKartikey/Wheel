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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WheelStyle {
    #[default]
    PrecisionDial,
    RoundedPetals,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WindowBackdrop {
    #[default]
    Mica,
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum HardwareAccel {
    #[default]
    Auto,
    Cpu,
    Nvenc,
    Qsv,
    Amf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotchSurface {
    Black,
    Glass,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(default)]
pub struct DragKeyBinding {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Option<String>,
    pub vk: Option<u32>,
}

impl Default for DragKeyBinding {
    fn default() -> Self {
        Self {
            ctrl: false,
            shift: true,
            alt: false,
            key: None,
            vk: None,
        }
    }
}

impl DragKeyBinding {
    pub fn has_any_trigger(&self) -> bool {
        self.ctrl || self.shift || self.alt || self.vk.is_some()
    }

    pub fn specificity(&self) -> u8 {
        (self.ctrl as u8)
            + (self.shift as u8)
            + (self.alt as u8)
            + if self.vk.is_some() { 2 } else { 0 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(default)]
pub struct DragHotkeys {
    pub convert: DragKeyBinding,
    pub tools: DragKeyBinding,
    pub actions: DragKeyBinding,
}

impl Default for DragHotkeys {
    fn default() -> Self {
        Self {
            convert: DragKeyBinding {
                ctrl: false,
                shift: true,
                alt: false,
                key: None,
                vk: None,
            },
            tools: DragKeyBinding {
                ctrl: false,
                shift: true,
                alt: true,
                key: None,
                vk: None,
            },
            actions: DragKeyBinding {
                ctrl: true,
                shift: false,
                alt: true,
                key: None,
                vk: None,
            },
        }
    }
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
    pub delete_original_after_conversion: bool,
    pub notch_surface: NotchSurface,
    pub progress_style: ProgressStyle,
    pub ffmpeg_path: String,
    pub launch_at_login: bool,
    pub start_minimized_to_tray: bool,
    pub minimize_to_tray_on_close: bool,
    pub auto_check_updates: bool,
    pub update_channel: UpdateChannel,
    pub enable_drag_wheels: bool,
    pub drag_hotkeys: DragHotkeys,
    pub jpeg_quality: f64,
    pub appearance_mode: AppearanceMode,
    pub wheel_style: WheelStyle,
    pub show_wheel_hints: bool,
    pub reduce_motion: bool,
    pub window_backdrop: WindowBackdrop,
    pub preserve_metadata: bool,
    pub pdf_compression_dpi: u32,
    pub hw_accel: HardwareAccel,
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
            delete_original_after_conversion: false,
            notch_surface: NotchSurface::Black,
            progress_style: ProgressStyle::Pill,
            ffmpeg_path: String::new(),
            launch_at_login: false,
            start_minimized_to_tray: false,
            minimize_to_tray_on_close: true,
            auto_check_updates: true,
            update_channel: UpdateChannel::Stable,
            enable_drag_wheels: true,
            drag_hotkeys: DragHotkeys::default(),
            jpeg_quality: 0.90,
            appearance_mode: AppearanceMode::System,
            wheel_style: WheelStyle::PrecisionDial,
            show_wheel_hints: true,
            reduce_motion: false,
            window_backdrop: WindowBackdrop::Mica,
            preserve_metadata: false,
            pdf_compression_dpi: 150,
            hw_accel: HardwareAccel::Auto,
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

#[cfg(test)]
mod tests {
    use super::AppSettings;

    #[test]
    fn delete_original_defaults_to_false_and_roundtrips() {
        let defaults = AppSettings::default();
        assert!(!defaults.delete_original_after_conversion);

        let legacy: AppSettings = serde_json::from_str("{}").expect("legacy empty json parses");
        assert!(!legacy.delete_original_after_conversion);

        let mut enabled = AppSettings::default();
        enabled.delete_original_after_conversion = true;
        let json = serde_json::to_string(&enabled).expect("serialize settings");
        let parsed: AppSettings = serde_json::from_str(&json).expect("deserialize settings");
        assert!(parsed.delete_original_after_conversion);
    }
}
