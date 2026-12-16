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
    pub show_progress_island: bool,
    pub notch_surface: NotchSurface,
    pub progress_style: ProgressStyle,
    pub ffmpeg_path: String,
    pub launch_at_login: bool,
    pub start_minimized_to_tray: bool,
    pub minimize_to_tray_on_close: bool,
    pub auto_check_updates: bool,
    pub update_channel: UpdateChannel,
    pub enable_drag_wheels: bool,
    pub explorer_context_menu: bool,
    pub wheel_hover_sound: bool,
    pub drag_hotkeys: DragHotkeys,
    pub hidden_wheel_formats: Vec<String>,
    pub hidden_wheel_tools: Vec<String>,
    pub hidden_wheel_actions: Vec<String>,
    pub jpeg_quality: f64,
    pub appearance_mode: AppearanceMode,
    pub sync_windows_accent: bool,
    pub wheel_style: WheelStyle,
    pub wheel_size: u32,
    pub show_wheel_hints: bool,
    pub reduce_motion: bool,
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
            show_progress_island: true,
            notch_surface: NotchSurface::Black,
            progress_style: ProgressStyle::Pill,
            ffmpeg_path: String::new(),
            launch_at_login: false,
            start_minimized_to_tray: false,
            minimize_to_tray_on_close: true,
            auto_check_updates: true,
            update_channel: UpdateChannel::Stable,
            enable_drag_wheels: true,
            explorer_context_menu: true,
            wheel_hover_sound: false,
            drag_hotkeys: DragHotkeys::default(),
            hidden_wheel_formats: Vec::new(),
            hidden_wheel_tools: Vec::new(),
            hidden_wheel_actions: Vec::new(),
            jpeg_quality: 0.90,
            appearance_mode: AppearanceMode::System,
            sync_windows_accent: false,
            wheel_style: WheelStyle::PrecisionDial,
            wheel_size: 380,
            show_wheel_hints: true,
            reduce_motion: false,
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

    pub fn config_backup_path() -> PathBuf {
        Self::config_dir().join("settings.json.bak")
    }

    pub fn first_launch_marker() -> PathBuf {
        Self::config_dir().join(".has_launched")
    }

    pub fn normalize(&mut self) {
        self.jpeg_quality = self.jpeg_quality.clamp(0.3, 1.0);
        self.wheel_size = self.wheel_size.clamp(280, 560);
    }

    pub fn load() -> Self {
        for path in [Self::config_path(), Self::config_backup_path()] {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(mut parsed) = serde_json::from_str::<AppSettings>(&raw) {
                    parsed.normalize();
                    return parsed;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        use std::io::Write;
        let dir = Self::config_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Failed creating config dir: {e}"))?;
        let mut normalized = self.clone();
        normalized.normalize();
        let json = serde_json::to_string_pretty(&normalized).map_err(|e| e.to_string())?;

        let main_path = Self::config_path();
        let tmp_path = dir.join("settings.json.tmp");
        let bak_path = Self::config_backup_path();

        let mut file = fs::File::create(&tmp_path).map_err(|e| format!("Failed writing temp settings: {e}"))?;
        file.write_all(json.as_bytes()).map_err(|e| format!("Failed writing temp settings: {e}"))?;
        let _ = file.sync_all();
        drop(file);

        if main_path.exists() {
            let _ = fs::copy(&main_path, &bak_path);
        }
        fs::rename(&tmp_path, &main_path).or_else(|_| {
            // Fallback if another process transiently held a handle on settings.json
            fs::write(&main_path, json.as_bytes()).map_err(|e| format!("Failed saving settings: {e}"))?;
            let _ = fs::remove_file(&tmp_path);
            Ok::<(), String>(())
        })?;
        Ok(())
    }
}

#[cfg(windows)]
pub fn get_windows_accent_hex() -> Option<String> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

    unsafe {
        let mut val: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        if RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\DWM"),
            w!("AccentColor"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut val as *mut u32 as *mut std::ffi::c_void),
            Some(&mut size),
        )
        .is_ok()
            && val != 0
        {
            // Registry AccentColor is 0xAABBGGRR
            let r = (val & 0xFF) as u8;
            let g = ((val >> 8) & 0xFF) as u8;
            let b = ((val >> 16) & 0xFF) as u8;
            return Some(format!("#{r:02x}{g:02x}{b:02x}"));
        }

        size = std::mem::size_of::<u32>() as u32;
        if RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\DWM"),
            w!("ColorizationColor"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut val as *mut u32 as *mut std::ffi::c_void),
            Some(&mut size),
        )
        .is_ok()
            && val != 0
        {
            // ColorizationColor is 0xAARRGGBB
            let r = ((val >> 16) & 0xFF) as u8;
            let g = ((val >> 8) & 0xFF) as u8;
            let b = (val & 0xFF) as u8;
            return Some(format!("#{r:02x}{g:02x}{b:02x}"));
        }
    }
    None
}

#[cfg(not(windows))]
pub fn get_windows_accent_hex() -> Option<String> {
    None
}

#[cfg(windows)]
fn encode_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn reg_set_sz(subkey: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, REG_SZ,
    };

    let sub_w = encode_wide_null(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe { RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(sub_w.as_ptr()), &mut hkey) };
    if status.0 != 0 {
        return Err(format!("Registry create failed for {subkey}: {}", status.0));
    }
    let val_w = encode_wide_null(value);
    let bytes = unsafe {
        std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * std::mem::size_of::<u16>())
    };
    let name_w = name.map(encode_wide_null);
    let name_ptr = name_w
        .as_ref()
        .map(|w| PCWSTR(w.as_ptr()))
        .unwrap_or_else(PCWSTR::null);
    let set_status = unsafe { RegSetValueExW(hkey, name_ptr, Some(0), REG_SZ, Some(bytes)) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if set_status.0 != 0 {
        return Err(format!("Registry write failed for {subkey}: {}", set_status.0));
    }
    Ok(())
}

#[cfg(windows)]
fn reg_delete_tree(subkey: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};
    let sub_w = encode_wide_null(subkey);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(sub_w.as_ptr()));
    }
}

/// Registers or removes Windows Explorer per-user right-click context menu entries under HKCU.
#[cfg(windows)]
pub fn sync_explorer_context_menu(enabled: bool) -> Result<(), String> {
    const FILE_ROOT: &str = r"Software\Classes\*\shell\Wheel";
    const DIR_ROOT: &str = r"Software\Classes\Directory\shell\Wheel";

    if !enabled {
        reg_delete_tree(FILE_ROOT);
        reg_delete_tree(DIR_ROOT);
        return Ok(());
    }

    let exe = std::env::current_exe().map_err(|e| format!("Could not resolve wheel.exe path: {e}"))?;
    let exe_str = exe.to_string_lossy().to_string();
    let icon_val = format!("{exe_str},0");

    // Cascading submenu on files
    reg_set_sz(FILE_ROOT, Some("MUIVerb"), "PowerWheel")?;
    reg_set_sz(FILE_ROOT, Some("Icon"), &icon_val)?;
    reg_set_sz(FILE_ROOT, Some("SubCommands"), "")?;

    for (sub, label, flag) in [
        ("01Convert", "Convert with PowerWheel", "--wheel-convert"),
        ("02Tools", "Edit with PowerWheel Tools", "--wheel-tools"),
        ("03Actions", "PowerWheel File Actions", "--wheel-actions"),
        ("04Batch", "Open in PowerWheel Batch Window", "--batch"),
    ] {
        let verb_key = format!(r"{FILE_ROOT}\shell\{sub}");
        let cmd_key = format!(r"{verb_key}\command");
        reg_set_sz(&verb_key, Some("MUIVerb"), label)?;
        reg_set_sz(&verb_key, Some("Icon"), &icon_val)?;
        reg_set_sz(&cmd_key, None, &format!("\"{exe_str}\" {flag} \"%1\""))?;
    }

    // Folder action
    reg_set_sz(DIR_ROOT, Some("MUIVerb"), "Open Folder in PowerWheel")?;
    reg_set_sz(DIR_ROOT, Some("Icon"), &icon_val)?;
    reg_set_sz(
        &format!(r"{DIR_ROOT}\command"),
        None,
        &format!("\"{exe_str}\" --batch \"%1\""),
    )?;

    Ok(())
}

#[cfg(not(windows))]
pub fn sync_explorer_context_menu(_enabled: bool) -> Result<(), String> {
    Ok(())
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
