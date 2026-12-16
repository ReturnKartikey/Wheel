pub mod drag_monitor;
pub mod engines;
pub mod jobs;
pub mod models;
pub mod operations;
pub mod paths;
pub mod pdf_editor;
pub mod settings;
pub mod updater;

use crate::drag_monitor::WheelController;
use crate::engines::{ffmpeg, image_engine};
use crate::jobs::{IslandStatePayload, JobRunner};
use crate::models::{
    ConversionMatrix, FileActionId, FileFormat, MediaInfoData, MetadataField, PhotoAdjustments,
    RadialItem, RedactionBox, ToolID, WheelPresentationPayload,
};
use crate::operations::audio_ops::{
    BleepRange, ChannelMode, LoudnessStats, VisualizerOrientation, VisualizerStyle,
};
use crate::operations::image_ops::{CollageOptions, FrameOptions, ResizeMode};
use crate::operations::pdf_ops::{PdfPageRef, PdfSplitMode};
use crate::operations::{audio_ops, compressor, file_actions, image_ops, metadata_ops, pdf_ops, video_ops};
use crate::paths::{
    file_name, stripped_base_name, unique_directory, unique_url, validate_source_file,
    MAX_BATCH_FILES, MAX_INPUT_BYTES,
};
use crate::pdf_editor::LocalServer;
use crate::settings::{AppSettings, CompressionPreset};
use crate::updater::UpdateCheckResult;
use base64::Engine as _;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ImageEncoder};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolSessionPayload {
    pub session_id: String,
    pub tool: ToolID,
    pub files: Vec<String>,
}

pub struct AppState {
    pub settings: Arc<RwLock<AppSettings>>,
    pub runner: JobRunner,
    pub wheel: WheelController,
    pub server: LocalServer,
    pub tool_sessions: Arc<Mutex<HashMap<String, ToolSessionPayload>>>,
    pub batch_initial_files: Arc<Mutex<Vec<String>>>,
    pub cached_update: Arc<Mutex<Option<UpdateCheckResult>>>,
}

fn encode_png_data_url(img: &DynamicImage) -> Result<String, String> {
    let rgba = img.to_rgba8();
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

pub fn open_settings_window(app: &AppHandle, tab: Option<&str>) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        if let Some(t) = tab {
            let _ = app.emit("settings:tab", t.to_string());
        }
        return;
    }
    let url = match tab {
        Some(t) => format!("/?window=settings&tab={t}"),
        None => "/?window=settings".to_string(),
    };
    if let Ok(win) = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App(url.into()))
        .title("PowerWheel Settings")
        .inner_size(1040.0, 740.0)
        .min_inner_size(560.0, 460.0)
        .background_color(tauri::window::Color(18, 18, 17, 255))
        .decorations(false)
        .shadow(true)
        .resizable(true)
        .maximizable(true)
        .minimizable(true)
        .center()
        .build()
    {
        let _ = win.set_focus();
    }
}

pub fn open_batch_window(app: &AppHandle, files: Vec<String>) {
    if !files.is_empty() {
        let st = app.state::<AppState>();
        if app.get_webview_window("batch").is_none() {
            if let Ok(mut b) = st.batch_initial_files.lock() {
                *b = files.clone();
            }
        }
        let _ = app.emit("batch:add-files", &files);
    }
    if let Some(win) = app.get_webview_window("batch") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        return;
    }
    if let Ok(win) = WebviewWindowBuilder::new(app, "batch", WebviewUrl::App("/?window=batch".into()))
        .title("PowerWheel")
        .inner_size(1040.0, 740.0)
        .min_inner_size(520.0, 460.0)
        .background_color(tauri::window::Color(18, 18, 17, 255))
        .decorations(false)
        .shadow(true)
        .resizable(true)
        .maximizable(true)
        .minimizable(true)
        .center()
        .build()
    {
        let _ = win.set_focus();
    }
}

pub fn open_tool_window(app: &AppHandle, tool: ToolID, files: Vec<String>) {
    if files.is_empty() {
        return;
    }
    let session_id = Uuid::new_v4().to_string();
    let payload = ToolSessionPayload {
        session_id: session_id.clone(),
        tool,
        files: files.clone(),
    };
    {
        let st = app.state::<AppState>();
        st.tool_sessions
            .lock()
            .unwrap()
            .insert(session_id.clone(), payload);
    }

    let (w, h) = match tool {
        ToolID::Compress => (720.0, 620.0),
        ToolID::ResizeImage => (700.0, 490.0),
        ToolID::CreatePDF | ToolID::MergePDF => (780.0, 540.0),
        ToolID::SplitPDF | ToolID::AudioChannels => (820.0, 560.0),
        ToolID::RotateImage => (840.0, 560.0),
        ToolID::EditMetadata
        | ToolID::NormalizeAudio
        | ToolID::TrimAudio
        | ToolID::RedactAudio
        | ToolID::AudioToVideo => (920.0, 640.0),
        ToolID::OrganizePDF | ToolID::CreateCollage | ToolID::JoinVideos => (1040.0, 700.0),
        _ => (1140.0, 780.0),
    };

    let subtitle = if files.len() == 1 {
        file_name(Path::new(&files[0]))
    } else {
        format!("{} files", files.len())
    };
    let label = format!("tool-{}", session_id);
    let url = format!("/?window=tool&session={session_id}");
    if let Ok(win) = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
        .title(format!("{} — {}", tool.title(), subtitle))
        .inner_size(w, h)
        .min_inner_size(520.0, 400.0)
        .background_color(tauri::window::Color(18, 18, 17, 255))
        .decorations(false)
        .shadow(true)
        .resizable(true)
        .maximizable(true)
        .minimizable(true)
        .center()
        .build()
    {
        let _ = win.set_focus();
    }
}

fn ensure_overlay_windows(app: &AppHandle) {
    let wheel_size = app
        .try_state::<AppState>()
        .map(|st| st.settings.read().unwrap().wheel_size.clamp(280, 560) as f64)
        .unwrap_or(380.0);
    if app.get_webview_window("wheel").is_none() {
        if let Err(err) = WebviewWindowBuilder::new(app, "wheel", WebviewUrl::App("/?window=wheel".into()))
            .title("Wheel Overlay")
            .inner_size(wheel_size, wheel_size)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .visible(false)
            .shadow(false)
            .build()
        {
            eprintln!("[wheel] failed to create wheel overlay window: {err}");
        }
    }
    if app.get_webview_window("island").is_none() {
        if let Ok(win) = WebviewWindowBuilder::new(app, "island", WebviewUrl::App("/?window=island".into()))
            .title("Wheel Progress")
            .inner_size(470.0, 148.0)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .visible(false)
            .shadow(false)
            .build()
        {
            #[cfg(windows)]
            drag_monitor::configure_island_win32(&win);
            let _ = win;
        }
    }
}

fn pick_files_and_present(app: AppHandle, advanced: bool, actions_mode: bool) {
    app.dialog().file().pick_files(move |selection| {
        let Some(paths) = selection else { return };
        let valid: Vec<String> = paths
            .into_iter()
            .filter_map(|fp| fp.into_path().ok())
            .filter_map(|p| validate_source_file(&p, MAX_INPUT_BYTES).ok())
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        if valid.is_empty() {
            return;
        }
        let st = app.state::<AppState>();
        st.wheel.present_picker(valid, advanced, actions_mode);
    });
}

// ---------------- Tauri Commands ----------------

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.settings.read().unwrap().clone()
}

#[tauri::command]
fn get_windows_accent_color() -> Option<String> {
    settings::get_windows_accent_hex()
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut new_settings: AppSettings,
) -> Result<(), String> {
    new_settings.normalize();
    let (prev_autostart, prev_ctx_menu) = {
        let r = state.settings.read().unwrap();
        (r.launch_at_login, r.explorer_context_menu)
    };
    if prev_autostart != new_settings.launch_at_login {
        let autolaunch = app.autolaunch();
        if new_settings.launch_at_login {
            let _ = autolaunch.disable();
            let _ = autolaunch.enable();
        } else {
            let _ = autolaunch.disable();
        }
    }
    if prev_ctx_menu != new_settings.explorer_context_menu {
        if let Err(err) = settings::sync_explorer_context_menu(new_settings.explorer_context_menu) {
            updater::log_warn("registry", &format!("failed syncing context menu: {err}"));
        }
    }
    new_settings.save()?;
    {
        let mut w = state.settings.write().unwrap();
        *w = new_settings.clone();
    }
    if !new_settings.show_progress_island {
        if let Some(win) = app.get_webview_window("island") {
            let _ = win.hide();
        }
    }
    let _ = app.emit("settings:updated", &new_settings);
    state.runner.emit_update();
    Ok(())
}

#[tauri::command]
fn check_ffmpeg_health(configured: String) -> ffmpeg::FFmpegHealth {
    ffmpeg::check_health(&configured)
}

#[tauri::command]
async fn install_ffmpeg(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    #[derive(Serialize, Clone)]
    struct DlProg {
        progress: f64,
        message: String,
    }
    let installed = ffmpeg::download_ffmpeg(|progress, msg| {
        let _ = app.emit(
            "ffmpeg:download-progress",
            DlProg {
                progress,
                message: msg.to_string(),
            },
        );
    })
    .await?;
    let path_str = installed.to_string_lossy().to_string();
    {
        let mut w = state.settings.write().unwrap();
        w.ffmpeg_path = path_str.clone();
        let _ = w.save();
    }
    let snapshot = state.settings.read().unwrap().clone();
    let _ = app.emit("settings:updated", &snapshot);
    Ok(path_str)
}

#[tauri::command]
async fn check_for_updates(app: AppHandle, state: State<'_, AppState>) -> Result<UpdateCheckResult, String> {
    let ver = app.package_info().version.to_string();
    let channel = state.settings.read().unwrap().update_channel;
    let res = updater::check_updates(&ver, channel).await;
    if let Ok(mut guard) = state.cached_update.lock() {
        *guard = Some(res.clone());
    }
    if res.update_available {
        let _ = app.emit("update:available", &res);
    }
    Ok(res)
}

#[tauri::command]
fn get_cached_update(state: State<'_, AppState>) -> Option<UpdateCheckResult> {
    state.cached_update.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
async fn install_update(
    app: AppHandle,
    download_url: String,
    asset_name: String,
) -> Result<(), String> {
    #[derive(Serialize, Clone)]
    struct UpdProg {
        progress: f64,
        message: String,
    }
    let current_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("wheel.exe"));
    let launched_installer = updater::download_and_launch_update(
        &download_url,
        &asset_name,
        current_exe,
        |progress, msg| {
            let _ = app.emit(
                "update:download-progress",
                UpdProg {
                    progress,
                    message: msg.to_string(),
                },
            );
        },
    )
    .await?;

    if launched_installer {
        let app_exit = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            app_exit.exit(0);
        });
    }
    Ok(())
}

fn write_and_open_logs(app: Option<&AppHandle>) -> Result<(), String> {
    if let Some(handle) = app {
        if let Some(state) = handle.try_state::<AppState>() {
            let settings = state.settings.read().unwrap().clone();
            let last_upd = state.cached_update.lock().ok().and_then(|g| g.clone());
            let ver = handle.package_info().version.to_string();
            let _ = updater::write_diagnostic_report(&ver, &settings, last_upd.as_ref());
        }
    }
    let p = updater::log_file_path();
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if !p.exists() {
        let _ = fs::write(&p, b"Wheel Windows diagnostics log\n");
    }
    let report = updater::report_file_path();
    let target = if report.exists() { report } else { p };
    file_actions::reveal_in_explorer(&[target])
}

#[tauri::command]
fn open_logs_folder(app: AppHandle) -> Result<(), String> {
    write_and_open_logs(Some(&app))
}

#[tauri::command]
fn cmd_get_feedback_debug_info(app: AppHandle, state: State<'_, AppState>) -> String {
    let ver = app.package_info().version.to_string();
    let cfg = state.settings.read().unwrap().clone();
    let ff = ffmpeg::check_health(&cfg.ffmpeg_path);
    let hw: Vec<&str> = ["h264_nvenc", "h264_qsv", "h264_amf", "hevc_nvenc"]
        .into_iter()
        .filter(|e| ff.encoders.iter().any(|x| x == e))
        .collect();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);
    #[allow(unused_assignments)]
    let mut screen = String::new();
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        screen = format!("{sw}x{sh}");
    }
    let log_tail = fs::read_to_string(updater::log_file_path())
        .map(|s| {
            let lines: Vec<&str> = s.lines().collect();
            let start = lines.len().saturating_sub(12);
            lines[start..].join("\n")
        })
        .unwrap_or_default();

    let mut out = format!(
        "Wheel v{ver} ({}/{})\nCPU Threads: {cores}\nScreen: {screen}\nFFmpeg: {} (HW: {})\nSettings: wheelSize={}px, progress={:?}, surface={:?}, dragWheels={}, explorerMenu={}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        format!(
            "{:?}{}",
            ff.status,
            ff.version.as_deref().map(|v| format!(" ({v})")).unwrap_or_default()
        ),
        if hw.is_empty() { "cpu".to_string() } else { hw.join(", ") },
        cfg.wheel_size,
        cfg.progress_style,
        cfg.notch_surface,
        cfg.enable_drag_wheels,
        cfg.explorer_context_menu,
    );
    if !log_tail.trim().is_empty() {
        out.push_str("\n\nRecent Logs:\n");
        out.push_str(&log_tail);
    }
    out
}

#[tauri::command]
fn list_running_apps() -> Vec<(String, String)> {
    #[cfg(windows)]
    {
        use std::collections::BTreeMap;
        use windows::core::BOOL;
        use windows::Win32::Foundation::{HWND, LPARAM, MAX_PATH};
        use windows::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
            IsWindowVisible,
        };

        let mut map: BTreeMap<String, String> = BTreeMap::new();
        unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            unsafe {
                if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) == 0 {
                    return true.into();
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid != 0 {
                    if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                        let mut buf = [0u16; MAX_PATH as usize];
                        let mut len = buf.len() as u32;
                        if QueryFullProcessImageNameW(
                            handle,
                            PROCESS_NAME_WIN32,
                            windows::core::PWSTR(buf.as_mut_ptr()),
                            &mut len,
                        )
                        .is_ok()
                        {
                            let full = String::from_utf16_lossy(&buf[..len as usize]);
                            let exe_name = Path::new(&full)
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            let lower = exe_name.to_lowercase();
                            if !lower.is_empty()
                                && !matches!(
                                    lower.as_str(),
                                    "explorer.exe"
                                        | "wheel.exe"
                                        | "applicationframehost.exe"
                                        | "textinputhost.exe"
                                )
                            {
                                let mut title_buf = [0u16; 128];
                                let tlen = GetWindowTextW(hwnd, &mut title_buf) as usize;
                                let title = String::from_utf16_lossy(&title_buf[..tlen]);
                                let display = title
                                    .rsplit(" - ")
                                    .next()
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or(&exe_name)
                                    .to_string();
                                let map_ptr = &mut *(lparam.0 as *mut BTreeMap<String, String>);
                                map_ptr.entry(lower).or_insert(display);
                            }
                        }
                        let _ = windows::Win32::Foundation::CloseHandle(handle);
                    }
                }
                true.into()
            }
        }
        unsafe {
            let _ = EnumWindows(Some(cb), LPARAM(&mut map as *mut _ as isize));
        }
        return map.into_iter().collect();
    }
    #[cfg(not(windows))]
    vec![]
}

#[tauri::command]
async fn cmd_open_settings(app: AppHandle, tab: Option<String>) {
    let _ = tokio::task::spawn_blocking(move || open_settings_window(&app, tab.as_deref())).await;
}

#[tauri::command]
async fn cmd_open_batch(app: AppHandle, files: Option<Vec<String>>) {
    let _ = tokio::task::spawn_blocking(move || {
        open_batch_window(&app, files.unwrap_or_default());
    })
    .await;
}

#[tauri::command]
fn cmd_take_batch_initial_files(state: State<'_, AppState>) -> Vec<String> {
    let mut b = state.batch_initial_files.lock().unwrap();
    std::mem::take(&mut *b)
}

#[tauri::command]
async fn cmd_open_tool(app: AppHandle, tool: ToolID, files: Vec<String>) {
    let _ = tokio::task::spawn_blocking(move || open_tool_window(&app, tool, files)).await;
}

#[tauri::command]
fn cmd_get_tool_session(state: State<'_, AppState>, session_id: String) -> Option<ToolSessionPayload> {
    state.tool_sessions.lock().unwrap().get(&session_id).cloned()
}

#[tauri::command]
async fn cmd_close_tool_window(app: AppHandle, session_id: String) {
    let state = app.state::<AppState>();
    state.tool_sessions.lock().unwrap().remove(&session_id);
    let label = format!("tool-{session_id}");
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.close();
    }
}

#[tauri::command]
async fn cmd_open_wheel_picker(
    app: AppHandle,
    files: Vec<String>,
    advanced: bool,
    actions_mode: bool,
) {
    let _ = tokio::task::spawn_blocking(move || {
        app.state::<AppState>()
            .wheel
            .present_picker(files, advanced, actions_mode);
    })
    .await;
}

#[tauri::command]
fn cmd_wheel_get_state(state: State<'_, AppState>) -> WheelPresentationPayload {
    state.wheel.snapshot()
}

#[tauri::command]
async fn cmd_wheel_select(app: AppHandle, index: usize) {
    let _ = tokio::task::spawn_blocking(move || {
        app.state::<AppState>().wheel.select_index(index);
    })
    .await;
}

#[tauri::command]
fn cmd_wheel_hover(state: State<'_, AppState>, index: Option<usize>) {
    state.wheel.set_highlighted(index);
}

#[tauri::command]
fn cmd_wheel_hide(state: State<'_, AppState>) {
    state.wheel.hide();
}

#[tauri::command]
fn cmd_island_get_state(state: State<'_, AppState>) -> IslandStatePayload {
    state.runner.snapshot()
}

#[tauri::command]
fn cmd_island_cancel_job(state: State<'_, AppState>, id: String) {
    state.runner.cancel_job(&id);
}

#[tauri::command]
fn cmd_island_dismiss_all(state: State<'_, AppState>) {
    state.runner.dismiss_all();
}

#[tauri::command]
fn cmd_island_hover(state: State<'_, AppState>, hovering: bool) {
    state.runner.set_hover_results(hovering);
}

#[tauri::command]
fn cmd_open_output_file(app: AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| format!("Could not open file: {e}"))
}

#[tauri::command]
fn cmd_reveal_outputs(paths: Vec<String>) -> Result<(), String> {
    let pb: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    file_actions::reveal_in_explorer(&pb)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileEntryInfo {
    path: String,
    name: String,
    size: u64,
    format: Option<FileFormat>,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct BatchInspection {
    entries: Vec<FileEntryInfo>,
    conversion_items: Vec<RadialItem>,
    tool_items: Vec<RadialItem>,
    action_items: Vec<RadialItem>,
}

#[tauri::command]
fn cmd_inspect_files(paths: Vec<String>) -> BatchInspection {
    let mut entries = Vec::new();
    let mut formats = Vec::new();
    let mut all_valid = true;

    for raw in paths.into_iter().take(MAX_BATCH_FILES) {
        let p = PathBuf::from(&raw);
        let name = file_name(&p);
        match validate_source_file(&p, MAX_INPUT_BYTES) {
            Ok(valid_p) => {
                let size = fs::metadata(&valid_p).map(|m| m.len()).unwrap_or(0);
                let fmt = FileFormat::detect(&valid_p);
                if let Some(f) = fmt {
                    formats.push(f);
                } else {
                    all_valid = false;
                }
                entries.push(FileEntryInfo {
                    path: valid_p.to_string_lossy().to_string(),
                    name,
                    size,
                    format: fmt,
                    error: if fmt.is_none() { Some("Unsupported format".into()) } else { None },
                });
            }
            Err(err) => {
                all_valid = false;
                entries.push(FileEntryInfo {
                    path: raw,
                    name,
                    size: 0,
                    format: None,
                    error: Some(err),
                });
            }
        }
    }

    let conversion_items = if all_valid && !formats.is_empty() {
        let mut items = Vec::new();
        if formats.iter().all(|f| *f == FileFormat::Pdf) {
            for t in [ToolID::AnnotatePDF, ToolID::MergePDF, ToolID::OrganizePDF, ToolID::SplitPDF] {
                if t.applies_to(&formats) {
                    items.push(RadialItem::from_tool(t));
                }
            }
        }
        for target in ConversionMatrix::common_targets(&formats) {
            items.push(RadialItem::from_format(target));
        }
        items
    } else {
        vec![]
    };

    let tool_items = if all_valid && !formats.is_empty() {
        ToolID::available_for(&formats)
            .into_iter()
            .map(RadialItem::from_tool)
            .collect()
    } else {
        vec![]
    };

    let action_items = if !entries.is_empty() {
        FileActionId::ALL
            .iter()
            .copied()
            .map(RadialItem::from_file_action)
            .collect()
    } else {
        vec![]
    };

    BatchInspection {
        entries,
        conversion_items,
        tool_items,
        action_items,
    }
}

#[tauri::command]
async fn cmd_start_conversion(app: AppHandle, paths: Vec<String>, target: FileFormat) {
    let _ = tokio::task::spawn_blocking(move || {
        app.state::<AppState>().runner.convert_files(paths, target);
    })
    .await;
}

#[tauri::command]
async fn cmd_run_file_action(
    app: AppHandle,
    action: FileActionId,
    paths: Vec<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let valid: Vec<PathBuf> = paths
            .into_iter()
            .map(PathBuf::from)
            .filter(|p| p.exists())
            .collect();
        if valid.is_empty() {
            return Err("No valid files selected.".into());
        }
        let state = app.state::<AppState>();
        match action {
            FileActionId::Duplicate => {
                state.runner.enqueue(
                    "Duplicate",
                    &format!("{} file(s)", valid.len()),
                    "file-plus",
                    Box::new(move |_, prog| {
                        let out = file_actions::duplicate_files(&valid)?;
                        prog(1.0);
                        Ok(out)
                    }),
                );
                Ok("Duplicating files…".into())
            }
            _ => file_actions::run_file_action(action, &valid),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cmd_register_media_url(state: State<'_, AppState>, path: String) -> String {
    state.server.register_media(PathBuf::from(path))
}

#[tauri::command]
fn cmd_unregister_media_url(state: State<'_, AppState>, url: String) {
    state.server.unregister_media(&url);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImagePreviewPayload {
    data_url: String,
    width: u32,
    height: u32,
    format: Option<FileFormat>,
    size_bytes: u64,
}

#[tauri::command]
async fn cmd_load_image_preview(
    state: State<'_, AppState>,
    path: String,
    max_edge: Option<u32>,
) -> Result<ImagePreviewPayload, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || {
        let p = PathBuf::from(&path);
        let full = image_engine::load_image(&p, None, &ff)?;
        let (w, h) = (full.width(), full.height());
        let preview = match max_edge {
            Some(m) if m > 0 && w.max(h) > m => full.resize(m, m, image::imageops::FilterType::Triangle),
            _ => full,
        };
        let data_url = encode_png_data_url(&preview)?;
        let size_bytes = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        Ok(ImagePreviewPayload {
            data_url,
            width: w,
            height: h,
            format: FileFormat::detect(&p),
            size_bytes,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_render_photo_adjustments_preview(
    state: State<'_, AppState>,
    path: String,
    max_edge: u32,
    adjustments: PhotoAdjustments,
) -> Result<String, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || {
        let img = image_engine::load_image(Path::new(&path), Some(max_edge), &ff)?;
        let out = image_ops::adjust_image(&img, &adjustments);
        encode_png_data_url(&out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_render_photo_redactions_preview(
    state: State<'_, AppState>,
    path: String,
    max_edge: u32,
    redactions: Vec<RedactionBox>,
) -> Result<String, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || {
        let img = image_engine::load_image(Path::new(&path), Some(max_edge), &ff)?;
        let out = image_ops::redact_image(&img, &redactions);
        encode_png_data_url(&out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_render_framed_preview(
    state: State<'_, AppState>,
    path: String,
    max_edge: u32,
    mut options: FrameOptions,
) -> Result<String, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || {
        let orig = image_engine::load_image(Path::new(&path), None, &ff)?;
        let preview = image_engine::load_image(Path::new(&path), Some(max_edge), &ff)?;
        let scale = preview.width() as f64 / orig.width().max(1) as f64;
        options.corner_radius *= scale;
        options.shadow *= scale;
        options.background_blur *= scale;
        let out = image_ops::frame_image(&preview, &options, &ff)?;
        encode_png_data_url(&out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_render_collage_preview(
    state: State<'_, AppState>,
    paths: Vec<String>,
    mut options: CollageOptions,
) -> Result<String, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || {
        let mut imgs = Vec::new();
        for p in paths {
            if let Ok(i) = image_engine::load_image(Path::new(&p), Some(600), &ff) {
                imgs.push(i);
            }
        }
        if imgs.is_empty() {
            return Err("No readable images.".into());
        }
        let max_dim = options.width.max(options.height).max(1) as f64;
        let scale = (900.0 / max_dim).min(1.0);
        options.width = ((options.width as f64 * scale).round() as u32).max(64);
        options.height = ((options.height as f64 * scale).round() as u32).max(64);
        options.spacing *= scale;
        options.corner_radius *= scale;
        let out = image_ops::create_collage(&imgs, &options)?;
        encode_png_data_url(&out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_probe_media(state: State<'_, AppState>, path: String) -> Result<MediaInfoData, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || Ok(video_ops::probe_media_info(Path::new(&path), &ff)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_get_audio_waveform(
    state: State<'_, AppState>,
    path: String,
    buckets: usize,
) -> Result<Vec<f32>, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || Ok(audio_ops::waveform_buckets(Path::new(&path), buckets, &ff)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_detect_audio_silence(
    state: State<'_, AppState>,
    path: String,
) -> Result<Option<(f64, f64)>, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || Ok(audio_ops::detect_silence(Path::new(&path), 0.01, &ff)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_measure_audio_loudness(
    state: State<'_, AppState>,
    path: String,
) -> Result<Option<LoudnessStats>, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || Ok(audio_ops::measure_loudness(Path::new(&path), &ff)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_video_snapshot_preview(
    state: State<'_, AppState>,
    path: String,
    seconds: f64,
    max_edge: Option<u32>,
) -> Result<String, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || {
        let mut img = video_ops::snapshot(Path::new(&path), seconds, &ff)?;
        if let Some(m) = max_edge {
            if img.width().max(img.height()) > m {
                img = img.resize(m, m, image::imageops::FilterType::Triangle);
            }
        }
        encode_png_data_url(&img)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfInfoPayload {
    page_count: usize,
    rotations: Vec<i32>,
    thumbnails: Vec<String>,
}

#[tauri::command]
async fn cmd_get_pdf_info(path: String, max_thumb_px: Option<u32>) -> Result<PdfInfoPayload, String> {
    tokio::task::spawn_blocking(move || {
        let p = Path::new(&path);
        let px = max_thumb_px.unwrap_or(220);
        let (rotations, thumbnails) = pdf_ops::inspect_pdf_with_thumbnails(p, px)?;
        Ok(PdfInfoPayload {
            page_count: rotations.len(),
            rotations,
            thumbnails,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_get_metadata(state: State<'_, AppState>, path: String) -> Result<Vec<MetadataField>, String> {
    let ff = state.settings.read().unwrap().ffmpeg_path.clone();
    tokio::task::spawn_blocking(move || Ok(metadata_ops::read_metadata(Path::new(&path), &ff)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cmd_start_pdf_editor(state: State<'_, AppState>, path: String) -> Result<String, String> {
    state.server.register_pdf_session(PathBuf::from(path))
}

// ---------------- Tool Run Commands (All 26 tools) ----------------

fn make_tool_dest(cfg: &AppSettings, source: &Path, suffix: &str, ext: &str) -> PathBuf {
    let dir = cfg.output_location.resolve_dir(source, &cfg.custom_output_dir);
    let base = stripped_base_name(&file_name(source));
    unique_url(&dir, &base, suffix, ext, &HashSet::new())
}

fn image_tool_output_format(source: &Path) -> FileFormat {
    match FileFormat::detect(source).unwrap_or(FileFormat::Png) {
        FileFormat::Svg | FileFormat::Bmp | FileFormat::Heic => FileFormat::Png,
        other => other,
    }
}

#[tauri::command]
async fn cmd_run_compress(
    app: AppHandle,
    files: Vec<String>,
    preset: CompressionPreset,
    resize_long_edge: u32,
    target_bytes: Option<u64>,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let pdf_dpi = cfg.pdf_compression_dpi as f32;
    for raw in files {
        let src = PathBuf::from(&raw);
        let fmt = compressor::output_format(&src, &cfg.ffmpeg_path);
        let dest = make_tool_dest(&cfg, &src, "compressed", fmt.file_extension());
        let detail = file_name(&src);
        let ff = cfg.ffmpeg_path.clone();
        state.runner.enqueue(
            "Compressing",
            &detail,
            "compress",
            Box::new(move |cancel, prog| {
                let staged = crate::paths::StagedOutput::new(&dest)?;
                compressor::compress_with_options(
                    &src,
                    preset,
                    resize_long_edge,
                    target_bytes,
                    pdf_dpi,
                    &staged.stage_path,
                    &ff,
                    cancel,
                    prog,
                )?;
                Ok(vec![staged.publish()?])
            }),
        );
    }
}

#[tauri::command]
async fn cmd_run_edit_metadata(
    app: AppHandle,
    files: Vec<String>,
    edits: Vec<MetadataField>,
    remove_all: bool,
    remove_sensitive: bool,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    for raw in files {
        let src = PathBuf::from(&raw);
        let suffix = if remove_all { "clean" } else { "edited" };
        let ext = match FileFormat::detect(&src) {
            Some(f) if f.category() == crate::models::FormatCategory::Image => image_tool_output_format(&src).file_extension(),
            _ => src.extension().and_then(|e| e.to_str()).unwrap_or("bin"),
        };
        let dest = make_tool_dest(&cfg, &src, suffix, ext);
        let detail = file_name(&src);
        let ff = cfg.ffmpeg_path.clone();
        let edits_c = edits.clone();
        state.runner.enqueue(
            "Editing metadata",
            &detail,
            "tag",
            Box::new(move |cancel, prog| {
                let staged = crate::paths::StagedOutput::new(&dest)?;
                metadata_ops::write_metadata(
                    &src,
                    &edits_c,
                    remove_all,
                    remove_sensitive,
                    &staged.stage_path,
                    &ff,
                    cancel,
                    prog,
                )?;
                Ok(vec![staged.publish()?])
            }),
        );
    }
}

#[tauri::command]
async fn cmd_run_edit_image(app: AppHandle, file: String, adjustments: PhotoAdjustments) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let out_fmt = image_tool_output_format(&src);
    let dest = make_tool_dest(&cfg, &src, "edited", out_fmt.file_extension());
    let detail = file_name(&src);
    state.runner.enqueue(
        "Editing photo",
        &detail,
        "sliders",
        Box::new(move |_, prog| {
            let orig = image_engine::load_image(&src, None, &cfg.ffmpeg_path)?;
            prog(0.4);
            let edited = image_ops::adjust_image(&orig, &adjustments);
            prog(0.75);
            let staged = crate::paths::StagedOutput::new(&dest)?;
            image_engine::write_image(&edited, &staged.stage_path, out_fmt, cfg.jpeg_quality, &cfg.ffmpeg_path)?;
            prog(1.0);
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_frame_image(app: AppHandle, file: String, options: FrameOptions) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let opaque_bg = options.background_kind == "color";
    let out_fmt = if opaque_bg { image_tool_output_format(&src) } else { FileFormat::Png };
    let dest = make_tool_dest(&cfg, &src, "framed", out_fmt.file_extension());
    let detail = file_name(&src);
    state.runner.enqueue(
        "Adding background",
        &detail,
        "frame",
        Box::new(move |_, prog| {
            let orig = image_engine::load_image(&src, None, &cfg.ffmpeg_path)?;
            prog(0.4);
            let framed = image_ops::frame_image(&orig, &options, &cfg.ffmpeg_path)?;
            prog(0.75);
            let staged = crate::paths::StagedOutput::new(&dest)?;
            image_engine::write_image(&framed, &staged.stage_path, out_fmt, cfg.jpeg_quality, &cfg.ffmpeg_path)?;
            prog(1.0);
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_crop_image(
    app: AppHandle,
    file: String,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let out_fmt = image_tool_output_format(&src);
    let dest = make_tool_dest(&cfg, &src, "cropped", out_fmt.file_extension());
    let detail = file_name(&src);
    state.runner.enqueue(
        "Cropping",
        &detail,
        "crop",
        Box::new(move |_, prog| {
            let orig = image_engine::load_image(&src, None, &cfg.ffmpeg_path)?;
            prog(0.5);
            let cropped = image_ops::crop_image(&orig, x, y, width, height)?;
            let staged = crate::paths::StagedOutput::new(&dest)?;
            image_engine::write_image(&cropped, &staged.stage_path, out_fmt, cfg.jpeg_quality, &cfg.ffmpeg_path)?;
            prog(1.0);
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_redact_image(app: AppHandle, file: String, redactions: Vec<RedactionBox>) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let out_fmt = image_tool_output_format(&src);
    let dest = make_tool_dest(&cfg, &src, "redacted", out_fmt.file_extension());
    let detail = file_name(&src);
    state.runner.enqueue(
        "Redacting",
        &detail,
        "eye-off",
        Box::new(move |_, prog| {
            let orig = image_engine::load_image(&src, None, &cfg.ffmpeg_path)?;
            prog(0.45);
            let out = image_ops::redact_image(&orig, &redactions);
            let staged = crate::paths::StagedOutput::new(&dest)?;
            image_engine::write_image(&out, &staged.stage_path, out_fmt, cfg.jpeg_quality, &cfg.ffmpeg_path)?;
            prog(1.0);
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_resize_image(
    app: AppHandle,
    files: Vec<String>,
    mode: ResizeMode,
    long_edge: u32,
    percent: u32,
    width: u32,
    height: u32,
    lock_aspect: bool,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let total = files.len();
    let detail = format!("{total} image{}", if total == 1 { "" } else { "s" });
    state.runner.enqueue(
        "Resizing",
        &detail,
        "maximize",
        Box::new(move |cancel, prog| {
            let mut outputs = Vec::new();
            for (idx, raw) in files.iter().enumerate() {
                engines::check_cancel(cancel)?;
                let src = PathBuf::from(raw);
                let out_fmt = image_tool_output_format(&src);
                let dest = make_tool_dest(&cfg, &src, "resized", out_fmt.file_extension());
                let orig = image_engine::load_image(&src, None, &cfg.ffmpeg_path)?;
                let resized = image_ops::resize_image(&orig, mode, long_edge, percent, width, height, lock_aspect)?;
                let staged = crate::paths::StagedOutput::new(&dest)?;
                image_engine::write_image(&resized, &staged.stage_path, out_fmt, cfg.jpeg_quality, &cfg.ffmpeg_path)?;
                outputs.push(staged.publish()?);
                prog((idx + 1) as f64 / total.max(1) as f64);
            }
            Ok(outputs)
        }),
    );
}

#[tauri::command]
async fn cmd_run_rotate_image(
    app: AppHandle,
    files: Vec<String>,
    quarter_turns: i32,
    flip_h: bool,
    flip_v: bool,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let total = files.len();
    let detail = format!("{total} image{}", if total == 1 { "" } else { "s" });
    state.runner.enqueue(
        "Rotating",
        &detail,
        "rotate-cw",
        Box::new(move |cancel, prog| {
            let mut outputs = Vec::new();
            for (idx, raw) in files.iter().enumerate() {
                engines::check_cancel(cancel)?;
                let src = PathBuf::from(raw);
                let out_fmt = image_tool_output_format(&src);
                let dest = make_tool_dest(&cfg, &src, "rotated", out_fmt.file_extension());
                let orig = image_engine::load_image(&src, None, &cfg.ffmpeg_path)?;
                let rotated = image_ops::rotate_and_flip(&orig, quarter_turns, flip_h, flip_v);
                let staged = crate::paths::StagedOutput::new(&dest)?;
                image_engine::write_image(&rotated, &staged.stage_path, out_fmt, cfg.jpeg_quality, &cfg.ffmpeg_path)?;
                outputs.push(staged.publish()?);
                prog((idx + 1) as f64 / total.max(1) as f64);
            }
            Ok(outputs)
        }),
    );
}

#[tauri::command]
async fn cmd_run_create_pdf(app: AppHandle, files: Vec<String>, page_mode: String) {
    if files.is_empty() {
        return;
    }
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let first = PathBuf::from(&files[0]);
    let suffix = if files.len() > 1 { "combined" } else { "" };
    let dest = make_tool_dest(&cfg, &first, suffix, "pdf");
    let detail = format!("{} image{}", files.len(), if files.len() == 1 { "" } else { "s" });
    let page_size = match page_mode.as_str() {
        "letter" => Some((612.0, 792.0)),
        "a4" => Some((595.28, 841.89)),
        _ => None,
    };
    state.runner.enqueue(
        "Creating PDF",
        &detail,
        "file-text",
        Box::new(move |cancel, prog| {
            let mut imgs = Vec::with_capacity(files.len());
            for (i, raw) in files.iter().enumerate() {
                engines::check_cancel(cancel)?;
                imgs.push(image_engine::load_image(Path::new(raw), None, &cfg.ffmpeg_path)?);
                prog((i + 1) as f64 / files.len() as f64 * 0.5);
            }
            let staged = crate::paths::StagedOutput::new(&dest)?;
            image_engine::write_images_pdf(&imgs, page_size, 36.0, &staged.stage_path, &|p| {
                prog(0.5 + p * 0.5);
            })?;
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_create_collage(app: AppHandle, files: Vec<String>, options: CollageOptions) {
    if files.is_empty() {
        return;
    }
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let first = PathBuf::from(&files[0]);
    let dest = make_tool_dest(&cfg, &first, "collage", "jpg");
    let detail = format!("{} images", files.len());
    state.runner.enqueue(
        "Creating collage",
        &detail,
        "layout-grid",
        Box::new(move |cancel, prog| {
            let mut imgs = Vec::with_capacity(files.len());
            for (i, raw) in files.iter().enumerate() {
                engines::check_cancel(cancel)?;
                imgs.push(image_engine::load_image(Path::new(raw), Some(4000), &cfg.ffmpeg_path)?);
                prog((i + 1) as f64 / files.len() as f64 * 0.5);
            }
            let collage = image_ops::create_collage(&imgs, &options)?;
            prog(0.8);
            let staged = crate::paths::StagedOutput::new(&dest)?;
            image_engine::write_image(&collage, &staged.stage_path, FileFormat::Jpg, cfg.jpeg_quality, &cfg.ffmpeg_path)?;
            prog(1.0);
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_trim_video(app: AppHandle, file: String, start: f64, end: f64) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let dest = make_tool_dest(&cfg, &src, "trimmed", ext);
    let detail = file_name(&src);
    state.runner.enqueue(
        "Trimming",
        &detail,
        "scissors",
        Box::new(move |cancel, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            video_ops::trim(&src, start, end, &staged.stage_path, &cfg.ffmpeg_path, cancel, prog)?;
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_crop_video(
    app: AppHandle,
    file: String,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    out_width: Option<u32>,
    out_height: Option<u32>,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let dest = make_tool_dest(&cfg, &src, "cropped", "mp4");
    let detail = file_name(&src);
    state.runner.enqueue(
        "Cropping",
        &detail,
        "crop",
        Box::new(move |cancel, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            video_ops::crop(
                &src,
                x,
                y,
                width,
                height,
                out_width,
                out_height,
                &staged.stage_path,
                &cfg.ffmpeg_path,
                cancel,
                prog,
            )?;
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_video_speed(
    app: AppHandle,
    file: String,
    factor: f64,
    preserve_pitch: bool,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let clean_factor = format!("{factor:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string();
    let suffix = if clean_factor.is_empty() {
        "speed".into()
    } else {
        format!("{clean_factor}x")
    };
    let dest = make_tool_dest(&cfg, &src, &suffix, "mp4");
    let detail = file_name(&src);
    state.runner.enqueue(
        "Changing speed",
        &detail,
        "gauge",
        Box::new(move |cancel, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            video_ops::change_speed(
                &src,
                factor,
                preserve_pitch,
                &staged.stage_path,
                &cfg.ffmpeg_path,
                cancel,
                prog,
            )?;
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_join_videos(app: AppHandle, files: Vec<String>) {
    if files.is_empty() {
        return;
    }
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let first = PathBuf::from(&files[0]);
    let dest = make_tool_dest(&cfg, &first, "joined", "mp4");
    let detail = format!("{} videos", files.len());
    let paths: Vec<PathBuf> = files.into_iter().map(PathBuf::from).collect();
    state.runner.enqueue(
        "Joining",
        &detail,
        "link",
        Box::new(move |cancel, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            video_ops::join_videos(&paths, &staged.stage_path, &cfg.ffmpeg_path, cancel, prog)?;
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_video_snapshots(
    app: AppHandle,
    file: String,
    times: Vec<f64>,
    format: FileFormat,
) {
    if times.is_empty() {
        return;
    }
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let out_dir = cfg.output_location.resolve_dir(&src, &cfg.custom_output_dir);
    let base = stripped_base_name(&file_name(&src));
    let folder = unique_directory(&out_dir, &format!("{base} frames"));
    let detail = format!("{} frames", times.len());
    state.runner.enqueue(
        "Saving frames",
        &detail,
        "camera",
        Box::new(move |cancel, prog| {
            fs::create_dir_all(&folder).map_err(|e| format!("Cannot create frames folder: {e}"))?;
            let mut outputs = Vec::with_capacity(times.len());
            for (idx, t) in times.iter().enumerate() {
                engines::check_cancel(cancel)?;
                let img = video_ops::snapshot(&src, *t, &cfg.ffmpeg_path)?;
                let tc = ffmpeg::timecode(*t).replace(':', "-");
                let dest = folder.join(format!("frame {:03} @ {tc}.{}", idx + 1, format.file_extension()));
                image_engine::write_image(&img, &dest, format, cfg.jpeg_quality, &cfg.ffmpeg_path)?;
                outputs.push(dest);
                prog((idx + 1) as f64 / times.len() as f64);
            }
            Ok(outputs)
        }),
    );
}

#[tauri::command]
async fn cmd_run_split_video(
    app: AppHandle,
    file: String,
    points: Vec<f64>,
    duration: f64,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let out_dir = cfg.output_location.resolve_dir(&src, &cfg.custom_output_dir);
    let base = stripped_base_name(&file_name(&src));
    let folder = unique_directory(&out_dir, &format!("{base} clips"));
    let detail = file_name(&src);
    state.runner.enqueue(
        "Splitting",
        &detail,
        "split",
        Box::new(move |cancel, prog| {
            video_ops::split(&src, &points, duration, &folder, &cfg.ffmpeg_path, cancel, prog)
        }),
    );
}

#[tauri::command]
async fn cmd_run_redact_video(app: AppHandle, file: String, redactions: Vec<RedactionBox>) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let dest = make_tool_dest(&cfg, &src, "redacted", "mp4");
    let detail = file_name(&src);
    state.runner.enqueue(
        "Redacting",
        &detail,
        "video-off",
        Box::new(move |cancel, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            video_ops::redact(
                &src,
                &redactions,
                &staged.stage_path,
                &cfg.ffmpeg_path,
                cancel,
                prog,
            )?;
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_normalize_audio(
    app: AppHandle,
    files: Vec<String>,
    target_lufs: f64,
    range: f64,
    true_peak: f64,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let total = files.len();
    let detail = format!("{total} file{}", if total == 1 { "" } else { "s" });
    state.runner.enqueue(
        "Normalizing",
        &detail,
        "waveform",
        Box::new(move |cancel, prog| {
            let mut outputs = Vec::with_capacity(total);
            for (idx, raw) in files.iter().enumerate() {
                engines::check_cancel(cancel)?;
                let src = PathBuf::from(raw);
                let fmt = audio_ops::output_format(&src);
                let dest = make_tool_dest(&cfg, &src, "normalized", fmt.file_extension());
                let staged = crate::paths::StagedOutput::new(&dest)?;
                audio_ops::normalize(
                    &src,
                    target_lufs,
                    range,
                    true_peak,
                    &staged.stage_path,
                    fmt,
                    &cfg.ffmpeg_path,
                    cancel,
                    &|p| prog((idx as f64 + p) / total.max(1) as f64),
                )?;
                outputs.push(staged.publish()?);
            }
            Ok(outputs)
        }),
    );
}

#[tauri::command]
async fn cmd_run_audio_visualizer(
    app: AppHandle,
    file: String,
    style: VisualizerStyle,
    orientation: VisualizerOrientation,
    accent_hex: String,
    bg_hex: String,
    image_path: Option<String>,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let dest = make_tool_dest(&cfg, &src, "visualizer", "mp4");
    let detail = file_name(&src);
    state.runner.enqueue(
        "Creating visualizer",
        &detail,
        "sparkles",
        Box::new(move |cancel, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            let still = image_path.as_deref().map(Path::new);
            audio_ops::visualize(
                &src,
                style,
                orientation,
                &accent_hex,
                &bg_hex,
                still,
                &staged.stage_path,
                &cfg.ffmpeg_path,
                cancel,
                prog,
            )?;
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_trim_audio(app: AppHandle, file: String, start: f64, end: f64) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let fmt = audio_ops::output_format(&src);
    let dest = make_tool_dest(&cfg, &src, "trimmed", fmt.file_extension());
    let detail = file_name(&src);
    state.runner.enqueue(
        "Trimming",
        &detail,
        "scissors",
        Box::new(move |cancel, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            audio_ops::trim(
                &src,
                start,
                end,
                &staged.stage_path,
                fmt,
                &cfg.ffmpeg_path,
                cancel,
                prog,
            )?;
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_audio_channels(
    app: AppHandle,
    file: String,
    mode: ChannelMode,
    left_gain: f64,
    right_gain: f64,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let fmt = audio_ops::output_format(&src);
    let suffix = if matches!(mode, ChannelMode::Mono) { "mono" } else { "channels" };
    let dest = make_tool_dest(&cfg, &src, suffix, fmt.file_extension());
    let detail = file_name(&src);
    state.runner.enqueue(
        "Converting channels",
        &detail,
        "headphones",
        Box::new(move |cancel, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            audio_ops::convert_channels(
                &src,
                mode,
                left_gain,
                right_gain,
                &staged.stage_path,
                fmt,
                &cfg.ffmpeg_path,
                cancel,
                prog,
            )?;
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_bleep_audio(
    app: AppHandle,
    file: String,
    ranges: Vec<BleepRange>,
    frequency: f64,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let fmt = audio_ops::output_format(&src);
    let dest = make_tool_dest(&cfg, &src, "bleeped", fmt.file_extension());
    let detail = file_name(&src);
    state.runner.enqueue(
        "Bleeping",
        &detail,
        "volume-x",
        Box::new(move |cancel, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            audio_ops::bleep(
                &src,
                &ranges,
                frequency,
                &staged.stage_path,
                fmt,
                &cfg.ffmpeg_path,
                cancel,
                prog,
            )?;
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_merge_pdf(app: AppHandle, files: Vec<String>) {
    if files.is_empty() {
        return;
    }
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let first = PathBuf::from(&files[0]);
    let dest = make_tool_dest(&cfg, &first, "merged", "pdf");
    let detail = format!("{} PDFs", files.len());
    let paths: Vec<PathBuf> = files.into_iter().map(PathBuf::from).collect();
    state.runner.enqueue(
        "Merging",
        &detail,
        "files",
        Box::new(move |_, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            pdf_ops::merge_pdfs(&paths, &staged.stage_path)?;
            prog(1.0);
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_organize_pdf(app: AppHandle, pages: Vec<PdfPageRef>, primary_file: String) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&primary_file);
    let dest = make_tool_dest(&cfg, &src, "organized", "pdf");
    let detail = file_name(&src);
    state.runner.enqueue(
        "Organizing",
        &detail,
        "layers",
        Box::new(move |_, prog| {
            let staged = crate::paths::StagedOutput::new(&dest)?;
            pdf_ops::assemble_pages(&pages, &staged.stage_path)?;
            prog(1.0);
            Ok(vec![staged.publish()?])
        }),
    );
}

#[tauri::command]
async fn cmd_run_split_pdf(
    app: AppHandle,
    file: String,
    mode: PdfSplitMode,
    every: usize,
    ranges: String,
) {
    let state = app.state::<AppState>();
    let cfg = state.settings.read().unwrap().clone();
    let src = PathBuf::from(&file);
    let out_dir = cfg.output_location.resolve_dir(&src, &cfg.custom_output_dir);
    let base = stripped_base_name(&file_name(&src));
    let folder = unique_directory(&out_dir, &format!("{base} pages"));
    let detail = file_name(&src);
    state.runner.enqueue(
        "Splitting",
        &detail,
        "split",
        Box::new(move |_, prog| {
            let out = pdf_ops::split_pdf(&src, mode, every, &ranges, &folder)?;
            prog(1.0);
            Ok(out)
        }),
    );
}

fn find_pdfjs_root(app: &AppHandle) -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf()));
    let candidates = [
        app.path().resource_dir().ok().map(|r| r.join("resources").join("PDFEditor")),
        app.path().resource_dir().ok().map(|r| r.join("PDFEditor")),
        exe_dir.as_ref().map(|d| d.join("resources").join("PDFEditor")),
        exe_dir.map(|d| d.join("PDFEditor")),
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources").join("PDFEditor")),
    ];
    for c in candidates.into_iter().flatten() {
        if c.join("web").join("viewer.html").is_file() {
            return Some(c);
        }
    }
    None
}

pub fn run() {
    std::panic::set_hook(Box::new(|info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".into());
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".into()
        };
        let th = std::thread::current().name().unwrap_or("unnamed").to_string();
        updater::log_error("panic", &format!("thread='{th}' at={loc} msg={msg}"));
    }));

    let settings_data = AppSettings::load();
    updater::log_info(
        "boot",
        &format!(
            "Wheel starting os={} arch={} bg={} args={}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::env::args().any(|a| a == "--background" || a == "--headless"),
            std::env::args().count()
        ),
    );
    let settings = Arc::new(RwLock::new(settings_data));

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--background"]),
        ))
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let is_bg = argv.iter().any(|arg| arg == "--background" || arg == "--headless");
            let wheel_tools = argv.iter().any(|arg| arg == "--wheel-tools");
            let wheel_actions = argv.iter().any(|arg| arg == "--wheel-actions");
            let wheel_convert = argv.iter().any(|arg| arg == "--wheel-convert");
            let batch_flag = argv.iter().any(|arg| arg == "--batch");
            let raw_paths: Vec<PathBuf> = argv
                .into_iter()
                .skip(1)
                .filter(|arg| !arg.starts_with("--"))
                .map(PathBuf::from)
                .filter(|p| p.exists())
                .collect();
            let files = crate::paths::expand_dropped_paths(&raw_paths, MAX_BATCH_FILES);
            if !files.is_empty() {
                let app_c = app.clone();
                if batch_flag || (!wheel_tools && !wheel_actions && !wheel_convert && raw_paths.iter().any(|p| p.is_dir())) {
                    tauri::async_runtime::spawn_blocking(move || open_batch_window(&app_c, files));
                } else {
                    tauri::async_runtime::spawn_blocking(move || {
                        if let Some(st) = app_c.try_state::<AppState>() {
                            st.wheel.present_picker(files, wheel_tools, wheel_actions);
                        }
                    });
                }
            } else if !is_bg {
                let app_c = app.clone();
                tauri::async_runtime::spawn_blocking(move || open_batch_window(&app_c, vec![]));
            }
        }))
        .setup(move |app| {
            let handle = app.handle().clone();
            let runner = JobRunner::new(handle.clone(), settings.clone());
            let wheel = WheelController::new(handle.clone(), settings.clone(), runner.clone());

            let pdfjs_root = find_pdfjs_root(&handle);
            updater::log_info(
                "boot",
                &format!(
                    "pdfjs_root={}",
                    pdfjs_root
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "none".into())
                ),
            );
            let server = tauri::async_runtime::block_on(LocalServer::start(pdfjs_root))
                .expect("local loopback server failed");
            updater::log_info("boot", &format!("local server listening on port {}", server.port));

            let cached_update = Arc::new(Mutex::new(None));
            app.manage(AppState {
                settings: settings.clone(),
                runner,
                wheel: wheel.clone(),
                server,
                tool_sessions: Arc::new(Mutex::new(HashMap::new())),
                batch_initial_files: Arc::new(Mutex::new(Vec::new())),
                cached_update: cached_update.clone(),
            });

            if settings.read().unwrap().auto_check_updates {
                let upd_handle = handle.clone();
                let upd_cache = cached_update.clone();
                let upd_channel = settings.read().unwrap().update_channel;
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    let ver = upd_handle.package_info().version.to_string();
                    let res = updater::check_updates(&ver, upd_channel).await;
                    if let Ok(mut g) = upd_cache.lock() {
                        *g = Some(res.clone());
                    }
                    if res.update_available {
                        let _ = upd_handle.emit("update:available", &res);
                    }
                });
            }

            ensure_overlay_windows(&handle);
            drag_monitor::start_drag_monitor(handle.clone(), settings.clone(), wheel.clone());

            // Build System Tray matching macOS menu bar items + Batch Window
            let m_convert = MenuItem::with_id(&handle, "convert", "Convert Files…", true, None::<&str>)?;
            let m_tools = MenuItem::with_id(&handle, "tools", "Open Tool for Files…", true, None::<&str>)?;
            let m_actions = MenuItem::with_id(&handle, "actions", "File Actions…", true, None::<&str>)?;
            let m_batch = MenuItem::with_id(&handle, "batch", "Open Batch Drop Window…", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(&handle)?;
            let m_settings = MenuItem::with_id(&handle, "settings", "Settings…", true, None::<&str>)?;
            let m_about = MenuItem::with_id(&handle, "about", "About Wheel", true, None::<&str>)?;
            let m_updates = MenuItem::with_id(&handle, "updates", "Check for Updates on Website…", true, None::<&str>)?;
            let m_logs = MenuItem::with_id(&handle, "logs", "Show Logs", true, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(&handle)?;
            let m_quit = MenuItem::with_id(&handle, "quit", "Quit Wheel", true, None::<&str>)?;

            let menu = Menu::with_items(
                &handle,
                &[
                    &m_convert, &m_tools, &m_actions, &m_batch, &sep1,
                    &m_settings, &m_about, &m_updates, &m_logs, &sep2, &m_quit,
                ],
            )?;

            let tray_icon_bytes = include_bytes!("../icons/tray.png");
            let tray_img = tauri::image::Image::from_bytes(tray_icon_bytes)
                .unwrap_or_else(|_| handle.default_window_icon().unwrap().clone());

            let _tray = TrayIconBuilder::with_id("main-tray")
                .icon(tray_img)
                .tooltip("Wheel: hold Shift while dragging a file")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "convert" => pick_files_and_present(app.clone(), false, false),
                    "tools" => pick_files_and_present(app.clone(), true, false),
                    "actions" => pick_files_and_present(app.clone(), false, true),
                    "batch" => {
                        let app_c = app.clone();
                        tauri::async_runtime::spawn_blocking(move || open_batch_window(&app_c, vec![]));
                    }
                    "settings" => {
                        let app_c = app.clone();
                        tauri::async_runtime::spawn_blocking(move || open_settings_window(&app_c, None));
                    }
                    "about" => {
                        let app_c = app.clone();
                        tauri::async_runtime::spawn_blocking(move || open_settings_window(&app_c, Some("about")));
                    }
                    "updates" => {
                        let app_c = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let ver = app_c.package_info().version.to_string();
                            let channel = app_c.state::<AppState>().settings.read().unwrap().update_channel;
                            let info = updater::check_updates(&ver, channel).await;
                            if info.latest_version.is_some() && !info.release_url.is_empty() {
                                use tauri_plugin_opener::OpenerExt;
                                let _ = app_c.opener().open_url(&info.release_url, None::<&str>);
                            } else {
                                let app_open = app_c.clone();
                                let _ = tauri::async_runtime::spawn_blocking(move || {
                                    open_settings_window(&app_open, Some("about"));
                                })
                                .await;
                            }
                        });
                    }
                    "logs" => {
                        let _ = write_and_open_logs(Some(app));
                    }
                    "quit" => {
                        if let Some(st) = app.try_state::<AppState>() {
                            st.runner.cancel_all();
                        }
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app_c = tray.app_handle().clone();
                        tauri::async_runtime::spawn_blocking(move || open_batch_window(&app_c, vec![]));
                    }
                })
                .build(&handle)?;

            // Reconcile Explorer right-click context menu & startup flags
            let ctx_enabled = settings.read().unwrap().explorer_context_menu;
            if let Err(err) = settings::sync_explorer_context_menu(ctx_enabled) {
                updater::log_warn("registry", &format!("startup context menu sync failed: {err}"));
            }

            let args: Vec<String> = std::env::args().collect();
            let cli_background = args.iter().any(|a| a == "--background" || a == "--headless");
            let wheel_tools = args.iter().any(|a| a == "--wheel-tools");
            let wheel_actions = args.iter().any(|a| a == "--wheel-actions");
            let wheel_convert = args.iter().any(|a| a == "--wheel-convert");
            let batch_flag = args.iter().any(|a| a == "--batch");
            let pref_background = settings.read().unwrap().start_minimized_to_tray;
            let background = cli_background || pref_background;
            let raw_cli_paths: Vec<PathBuf> = args
                .iter()
                .skip(1)
                .filter(|a| !a.starts_with("--"))
                .map(PathBuf::from)
                .filter(|p| p.exists())
                .collect();
            let open_files = crate::paths::expand_dropped_paths(&raw_cli_paths, MAX_BATCH_FILES);

            if !open_files.is_empty() {
                if batch_flag || (!wheel_tools && !wheel_actions && !wheel_convert && raw_cli_paths.iter().any(|p| p.is_dir())) {
                    open_batch_window(&handle, open_files);
                } else {
                    wheel.present_picker(open_files, wheel_tools, wheel_actions);
                }
            } else if background {
                let marker = AppSettings::first_launch_marker();
                if !marker.exists() {
                    let _ = fs::create_dir_all(AppSettings::config_dir());
                    let _ = fs::write(&marker, b"1");
                }
            } else {
                let marker = AppSettings::first_launch_marker();
                if !marker.exists() {
                    let _ = fs::create_dir_all(AppSettings::config_dir());
                    let _ = fs::write(&marker, b"1");
                    open_settings_window(&handle, None);
                } else {
                    open_batch_window(&handle, vec![]);
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            let label = window.label().to_string();
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    if label == "settings" || label == "batch" {
                        let min_to_tray = window
                            .app_handle()
                            .try_state::<AppState>()
                            .map(|st| st.settings.read().unwrap().minimize_to_tray_on_close)
                            .unwrap_or(true);
                        if min_to_tray {
                            api.prevent_close();
                            let _ = window.hide();
                        } else {
                            let other_label = if label == "batch" { "settings" } else { "batch" };
                            let other_visible = window
                                .app_handle()
                                .get_webview_window(other_label)
                                .and_then(|w| w.is_visible().ok())
                                .unwrap_or(false);
                            if other_visible {
                                api.prevent_close();
                                let _ = window.hide();
                            } else {
                                if let Some(st) = window.app_handle().try_state::<AppState>() {
                                    st.runner.cancel_all();
                                }
                                api.prevent_close();
                                window.app_handle().exit(0);
                            }
                        }
                    } else if label == "wheel" {
                        api.prevent_close();
                        if let Some(st) = window.app_handle().try_state::<AppState>() {
                            st.wheel.hide();
                        }
                    } else if label == "island" {
                        api.prevent_close();
                        let _ = window.hide();
                    } else if let Some(sid) = label.strip_prefix("tool-") {
                        if let Some(st) = window.app_handle().try_state::<AppState>() {
                            st.tool_sessions.lock().unwrap().remove(sid);
                        }
                    }
                }
                WindowEvent::Focused(false) if label == "wheel" => {
                    if let Some(st) = window.app_handle().try_state::<AppState>() {
                        if st.wheel.can_auto_dismiss_on_blur() {
                            st.wheel.hide();
                        }
                    }
                }
                WindowEvent::DragDrop(drop_ev) if label == "wheel" => {
                    if let Some(st) = window.app_handle().try_state::<AppState>() {
                        let scale = window.scale_factor().unwrap_or(1.0);
                        match drop_ev {
                            DragDropEvent::Enter { paths, position } => {
                                st.wheel.adopt_files(paths.clone());
                                st.wheel
                                    .update_hover_local_pos(position.x / scale, position.y / scale);
                            }
                            DragDropEvent::Over { position } => {
                                st.wheel
                                    .update_hover_local_pos(position.x / scale, position.y / scale);
                            }
                            DragDropEvent::Drop { paths, position } => {
                                st.wheel.trigger_drop(
                                    paths.clone(),
                                    position.x / scale,
                                    position.y / scale,
                                );
                            }
                            DragDropEvent::Leave => {
                                st.wheel.set_highlighted(None);
                            }
                            _ => {}
                        }
                    }
                }
                WindowEvent::DragDrop(drop_ev) if label == "batch" => match drop_ev {
                    DragDropEvent::Enter { .. } => {
                        let _ = window.app_handle().emit("batch:drag-hover", true);
                    }
                    DragDropEvent::Leave => {
                        let _ = window.app_handle().emit("batch:drag-hover", false);
                    }
                    DragDropEvent::Drop { paths, .. } => {
                        let _ = window.app_handle().emit("batch:drag-hover", false);
                        let list = crate::paths::expand_dropped_paths(paths, MAX_BATCH_FILES);
                        let _ = window.app_handle().emit("batch:add-files", &list);
                    }
                    _ => {}
                }
                WindowEvent::DragDrop(drop_ev) if label.starts_with("tool-") => match drop_ev {
                    DragDropEvent::Enter { .. } => {
                        let _ = window.emit("tool:drag-hover", true);
                    }
                    DragDropEvent::Leave => {
                        let _ = window.emit("tool:drag-hover", false);
                    }
                    DragDropEvent::Drop { paths, .. } => {
                        let _ = window.emit("tool:drag-hover", false);
                        let list = crate::paths::expand_dropped_paths(paths, MAX_BATCH_FILES);
                        let _ = window.emit("tool:drop-files", &list);
                    }
                    _ => {}
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            get_windows_accent_color,
            save_settings,
            check_ffmpeg_health,
            install_ffmpeg,
            check_for_updates,
            get_cached_update,
            install_update,
            open_logs_folder,
            cmd_get_feedback_debug_info,
            list_running_apps,
            cmd_open_settings,
            cmd_open_batch,
            cmd_take_batch_initial_files,
            cmd_open_tool,
            cmd_get_tool_session,
            cmd_close_tool_window,
            cmd_open_wheel_picker,
            cmd_wheel_get_state,
            cmd_wheel_select,
            cmd_wheel_hover,
            cmd_wheel_hide,
            cmd_island_get_state,
            cmd_island_cancel_job,
            cmd_island_dismiss_all,
            cmd_island_hover,
            cmd_open_output_file,
            cmd_reveal_outputs,
            cmd_inspect_files,
            cmd_start_conversion,
            cmd_run_file_action,
            cmd_register_media_url,
            cmd_unregister_media_url,
            cmd_load_image_preview,
            cmd_render_photo_adjustments_preview,
            cmd_render_photo_redactions_preview,
            cmd_render_framed_preview,
            cmd_render_collage_preview,
            cmd_probe_media,
            cmd_get_audio_waveform,
            cmd_detect_audio_silence,
            cmd_measure_audio_loudness,
            cmd_video_snapshot_preview,
            cmd_get_pdf_info,
            cmd_get_metadata,
            cmd_start_pdf_editor,
            cmd_run_compress,
            cmd_run_edit_metadata,
            cmd_run_edit_image,
            cmd_run_frame_image,
            cmd_run_crop_image,
            cmd_run_redact_image,
            cmd_run_resize_image,
            cmd_run_rotate_image,
            cmd_run_create_pdf,
            cmd_run_create_collage,
            cmd_run_trim_video,
            cmd_run_crop_video,
            cmd_run_video_speed,
            cmd_run_join_videos,
            cmd_run_video_snapshots,
            cmd_run_split_video,
            cmd_run_redact_video,
            cmd_run_normalize_audio,
            cmd_run_audio_visualizer,
            cmd_run_trim_audio,
            cmd_run_audio_channels,
            cmd_run_bleep_audio,
            cmd_run_merge_pdf,
            cmd_run_organize_pdf,
            cmd_run_split_pdf,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
