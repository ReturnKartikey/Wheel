use crate::engines::{self, ConversionRequest};
use crate::models::{
    CompanionPhase, CompanionStatePayload, FileFormat, JobInfo, JobStatus,
};
use crate::operations::file_actions;
use crate::paths::{
    file_name, output_url, sanitize_stem, stripped_base_name, unique_directory, validate_source_file,
    MAX_BATCH_FILES, MAX_INPUT_BYTES,
};
use crate::settings::{AppSettings, ProgressStyle};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn paths_refer_to_same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let s = p.to_string_lossy();
        s.strip_prefix(r"\\?\")
            .unwrap_or(&s)
            .to_ascii_lowercase()
    };
    if let (Ok(ca), Ok(cb)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        norm(&ca) == norm(&cb)
    } else {
        norm(a) == norm(b)
    }
}
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{mpsc, Semaphore};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandStatePayload {
    pub expanded: bool,
    pub style: ProgressStyle,
    pub surface: crate::settings::NotchSurface,
    pub companion: CompanionStatePayload,
    pub jobs: Vec<JobInfo>,
}

struct InnerState {
    jobs: Vec<JobInfo>,
    cancellations: HashMap<String, Arc<AtomicBool>>,
    reserved: HashMap<String, PathBuf>,
    companion: CompanionStatePayload,
    expanded: bool,
    hide_generation: u64,
    hovering_results: bool,
}

pub type WorkFn = Box<dyn FnOnce(&AtomicBool, &dyn Fn(f64)) -> Result<Vec<PathBuf>, String> + Send>;

#[derive(Clone)]
pub struct JobRunner {
    app: AppHandle,
    settings: Arc<RwLock<AppSettings>>,
    state: Arc<Mutex<InnerState>>,
    queue_tx: mpsc::UnboundedSender<(String, WorkFn)>,
}

impl JobRunner {
    pub fn new(app: AppHandle, settings: Arc<RwLock<AppSettings>>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<(String, WorkFn)>();
        let state = Arc::new(Mutex::new(InnerState {
            jobs: Vec::new(),
            cancellations: HashMap::new(),
            reserved: HashMap::new(),
            companion: CompanionStatePayload {
                phase: CompanionPhase::Watching,
                gaze: 0.0,
                caption: CompanionStatePayload::caption_for(CompanionPhase::Watching).into(),
            },
            expanded: false,
            hide_generation: 0,
            hovering_results: false,
        }));

        let runner = Self {
            app,
            settings,
            state,
            queue_tx: tx,
        };

        let r_clone = runner.clone();
        tauri::async_runtime::spawn(async move {
            let sem = Arc::new(Semaphore::new(1));
            while let Some((job_id, work)) = rx.recv().await {
                let permit = sem.clone().acquire_owned().await.ok();
                let r = r_clone.clone();
                let jid = job_id.clone();
                let cancel_flag = {
                    let s = r.state.lock().unwrap();
                    s.cancellations.get(&jid).cloned().unwrap_or_else(|| Arc::new(AtomicBool::new(false)))
                };
                if cancel_flag.load(Ordering::Relaxed) {
                    r.finish_job(&jid, Err("Cancelled.".into()), true);
                    drop(permit);
                    continue;
                }
                r.mark_running(&jid);

                let r_progress = r.clone();
                let jid_prog = jid.clone();
                let result = tokio::task::spawn_blocking(move || {
                    let cb = |p: f64| {
                        r_progress.update_progress(&jid_prog, p);
                    };
                    work(&cancel_flag, &cb)
                })
                .await;

                match result {
                    Ok(Ok(outputs)) => r.finish_job(&jid, Ok(outputs), false),
                    Ok(Err(e)) => {
                        let cancelled = e == "Cancelled.";
                        r.finish_job(&jid, Err(e), cancelled);
                    }
                    Err(e) => {
                        crate::updater::log_error("jobs", &format!("job {jid} panicked: {e}"));
                        r.finish_job(&jid, Err(format!("Worker panicked: {e}")), false)
                    }
                }
                drop(permit);
            }
        });

        runner
    }

    pub fn snapshot(&self) -> IslandStatePayload {
        let s = self.state.lock().unwrap();
        let cfg = self.settings.read().unwrap();
        IslandStatePayload {
            expanded: s.expanded,
            style: cfg.progress_style,
            surface: cfg.notch_surface,
            companion: s.companion.clone(),
            jobs: s.jobs.clone(),
        }
    }

    pub fn emit_update(&self) {
        let snap = self.snapshot();
        let _ = self.app.emit("island:update", &snap);
        let _ = self.app.emit("batch:update", &snap);
    }

    pub fn begin_watching(&self) {
        let should_show = {
            let mut s = self.state.lock().unwrap();
            if s.jobs.iter().any(|j| !j.status.is_finished()) {
                false
            } else {
                s.jobs.clear();
                s.cancellations.clear();
                s.companion = CompanionStatePayload {
                    phase: CompanionPhase::Watching,
                    gaze: 0.0,
                    caption: CompanionStatePayload::caption_for(CompanionPhase::Watching).into(),
                };
                s.expanded = true;
                s.hide_generation += 1;
                true
            }
        };
        if should_show {
            self.show_island_window();
            self.emit_update();
        }
    }

    pub fn watch_wheel(&self, label: Option<&str>, direction: f64) {
        let show = {
            let mut s = self.state.lock().unwrap();
            if !s.jobs.is_empty() {
                return;
            }
            s.companion.phase = CompanionPhase::Watching;
            s.companion.gaze = direction.clamp(-1.0, 1.0);
            s.companion.caption = match label {
                Some(l) => format!("Looking at {l}"),
                None => CompanionStatePayload::caption_for(CompanionPhase::Watching).to_string(),
            };
            let cfg = self.settings.read().unwrap();
            cfg.progress_style == ProgressStyle::Pill
        };
        if show {
            self.show_island_window();
        }
        self.emit_update();
    }

    pub fn end_watching(&self) {
        let should_hide = {
            let mut s = self.state.lock().unwrap();
            if s.jobs.is_empty() {
                s.expanded = false;
                true
            } else {
                false
            }
        };
        if should_hide {
            self.emit_update();
            let app = self.app.clone();
            let state = self.state.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(260)).await;
                let hide = {
                    let s = state.lock().unwrap();
                    !s.expanded && s.jobs.is_empty()
                };
                if hide {
                    if let Some(win) = app.get_webview_window("island") {
                        let _ = win.hide();
                    }
                }
            });
        }
    }

    pub fn convert_files(&self, raw_paths: Vec<String>, target: FileFormat) {
        if raw_paths.is_empty() || raw_paths.len() > MAX_BATCH_FILES {
            return;
        }
        let cfg = self.settings.read().unwrap().clone();
        for raw in raw_paths {
            let path = PathBuf::from(&raw);
            let title = format!("Converting to {}", target.display_name());
            let detail = file_name(&path);
            let symbol = target.category().symbol().to_string();

            let valid_src = match validate_source_file(&path, MAX_INPUT_BYTES) {
                Ok(p) => p,
                Err(msg) => {
                    self.enqueue(&title, &detail, &symbol, Box::new(move |_, _| Err(msg)));
                    continue;
                }
            };
            let Some(source_fmt) = FileFormat::detect(&valid_src) else {
                let msg = format!("Unsupported file type: {}", file_name(&valid_src));
                self.enqueue(&title, &detail, &symbol, Box::new(move |_, _| Err(msg)));
                continue;
            };

            let out_dir = cfg.output_location.resolve_dir(&valid_src, &cfg.custom_output_dir);
            let reserved_names: HashSet<String> = {
                let s = self.state.lock().unwrap();
                s.reserved
                    .values()
                    .filter(|p| p.parent() == Some(out_dir.as_path()))
                    .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
                    .collect()
            };
            let is_multi_page_pdf_img = source_fmt == FileFormat::Pdf
                && matches!(target, FileFormat::Jpg | FileFormat::Png)
                && crate::operations::pdf_ops::pdf_page_count(&valid_src).unwrap_or(1) > 1;
            let dest = if is_multi_page_pdf_img {
                let stem = sanitize_stem(&stripped_base_name(&file_name(&valid_src)));
                let mut folder_dest = unique_directory(&out_dir, &format!("{stem} ({})", target.display_name()));
                let mut bump = 2usize;
                while folder_dest
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| reserved_names.contains(n))
                    .unwrap_or(false)
                {
                    folder_dest = unique_directory(
                        &out_dir,
                        &format!("{stem} ({}) {bump}", target.display_name()),
                    );
                    bump += 1;
                }
                folder_dest
            } else {
                output_url(&valid_src, target, &out_dir, &reserved_names)
            };
            let cfg_clone = cfg.clone();

            let job_id = self.enqueue_with_reserved(
                &title,
                &detail,
                &symbol,
                Some(dest.clone()),
                Box::new(move |cancel, on_progress| {
                    let out = engines::convert_file(ConversionRequest {
                        source: &valid_src,
                        source_format: source_fmt,
                        target,
                        destination: &dest,
                        settings: &cfg_clone,
                        cancel,
                        on_progress,
                    })?;

                    if cfg_clone.delete_original_after_conversion
                        && !paths_refer_to_same_path(&out, &valid_src)
                        && out.metadata().map(|m| m.is_file() && m.len() > 0).unwrap_or(false)
                    {
                        match file_actions::move_to_recycle_bin(&valid_src) {
                            Ok(()) => crate::updater::log_info(
                                "recycle",
                                &format!("moved original {} to Recycle Bin", file_name(&valid_src)),
                            ),
                            Err(err) => crate::updater::log_warn(
                                "recycle",
                                &format!("failed moving {} to Recycle Bin: {err}", file_name(&valid_src)),
                            ),
                        }
                    }

                    Ok(vec![out])
                }),
            );
            let _ = job_id;
        }
    }

    pub fn enqueue(&self, title: &str, detail: &str, symbol: &str, work: WorkFn) -> String {
        self.enqueue_with_reserved(title, detail, symbol, None, work)
    }

    fn enqueue_with_reserved(
        &self,
        title: &str,
        detail: &str,
        symbol: &str,
        reserved_dest: Option<PathBuf>,
        work: WorkFn,
    ) -> String {
        let id = Uuid::new_v4().to_string();
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut s = self.state.lock().unwrap();
            s.jobs.retain(|j| !j.status.is_finished());
            if let Some(dest) = reserved_dest {
                s.reserved.insert(id.clone(), dest);
            }
            s.cancellations.insert(id.clone(), cancel);
            s.jobs.push(JobInfo {
                id: id.clone(),
                title: title.to_string(),
                detail: detail.to_string(),
                symbol: symbol.to_string(),
                progress: 0.0,
                status: JobStatus::Waiting,
                outputs: vec![],
            });
            s.companion = CompanionStatePayload {
                phase: CompanionPhase::Received,
                gaze: 0.0,
                caption: CompanionStatePayload::caption_for(CompanionPhase::Received).into(),
            };
            s.expanded = true;
            s.hide_generation += 1;
        }
        self.show_island_window();
        self.emit_update();

        let state_arc = self.state.clone();
        let app = self.app.clone();
        let runner = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(450)).await;
            let mut changed = false;
            {
                let mut s = state_arc.lock().unwrap();
                if s.companion.phase == CompanionPhase::Received && s.jobs.iter().any(|j| !j.status.is_finished()) {
                    s.companion = CompanionStatePayload {
                        phase: CompanionPhase::Processing,
                        gaze: 0.0,
                        caption: CompanionStatePayload::caption_for(CompanionPhase::Processing).into(),
                    };
                    changed = true;
                }
            }
            if changed {
                runner.emit_update();
            }
            let _ = app;
        });

        let _ = self.queue_tx.send((id.clone(), work));
        id
    }

    fn mark_running(&self, id: &str) {
        {
            let mut s = self.state.lock().unwrap();
            if let Some(j) = s.jobs.iter_mut().find(|j| j.id == id) {
                j.status = JobStatus::Running;
                crate::updater::log_info("jobs", &format!("start id={id} title='{}' file='{}'", j.title, j.detail));
            }
            if s.companion.phase != CompanionPhase::Processing {
                s.companion = CompanionStatePayload {
                    phase: CompanionPhase::Processing,
                    gaze: 0.0,
                    caption: CompanionStatePayload::caption_for(CompanionPhase::Processing).into(),
                };
            }
        }
        self.emit_update();
    }

    fn update_progress(&self, id: &str, progress: f64) {
        let changed = {
            let mut s = self.state.lock().unwrap();
            if let Some(j) = s.jobs.iter_mut().find(|j| j.id == id) {
                if !j.status.is_finished() && progress.is_finite() {
                    let clamped = progress.clamp(0.0, 1.0);
                    if (clamped - j.progress).abs() >= 0.015 || clamped >= 1.0 {
                        j.progress = clamped;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            }
        };
        if changed {
            self.emit_update();
        }
    }

    fn finish_job(&self, id: &str, res: Result<Vec<PathBuf>, String>, cancelled: bool) {
        let mut reveal_paths: Vec<PathBuf> = Vec::new();
        let all_done_and_ok;
        {
            let mut s = self.state.lock().unwrap();
            s.reserved.remove(id);
            if let Some(j) = s.jobs.iter_mut().find(|j| j.id == id) {
                match res {
                    Ok(outs) => {
                        crate::updater::log_info(
                            "jobs",
                            &format!("done id={id} title='{}' outputs={}", j.title, outs.len()),
                        );
                        j.outputs = outs.iter().map(|p| p.to_string_lossy().to_string()).collect();
                        j.progress = 1.0;
                        j.status = JobStatus::Done;
                        reveal_paths = outs;
                    }
                    Err(_) if cancelled => {
                        crate::updater::log_info("jobs", &format!("cancelled id={id} title='{}'", j.title));
                        j.status = JobStatus::Cancelled;
                    }
                    Err(msg) => {
                        crate::updater::log_error(
                            "jobs",
                            &format!("failed id={id} title='{}' file='{}': {msg}", j.title, j.detail),
                        );
                        j.status = JobStatus::Failed { message: msg };
                    }
                }
            }
            let any_running = s.jobs.iter().any(|j| !j.status.is_finished());
            let any_failed = s.jobs.iter().any(|j| matches!(j.status, JobStatus::Failed { .. }));
            let any_cancelled = s.jobs.iter().any(|j| j.status == JobStatus::Cancelled);

            if any_running {
                s.companion = CompanionStatePayload {
                    phase: CompanionPhase::Processing,
                    gaze: 0.0,
                    caption: CompanionStatePayload::caption_for(CompanionPhase::Processing).into(),
                };
                all_done_and_ok = false;
            } else if any_failed {
                s.companion = CompanionStatePayload {
                    phase: CompanionPhase::Failed,
                    gaze: 0.0,
                    caption: CompanionStatePayload::caption_for(CompanionPhase::Failed).into(),
                };
                all_done_and_ok = false;
            } else if any_cancelled {
                s.companion = CompanionStatePayload {
                    phase: CompanionPhase::Cancelled,
                    gaze: 0.0,
                    caption: CompanionStatePayload::caption_for(CompanionPhase::Cancelled).into(),
                };
                all_done_and_ok = true;
            } else {
                s.companion = CompanionStatePayload {
                    phase: CompanionPhase::Delivering,
                    gaze: 0.0,
                    caption: CompanionStatePayload::caption_for(CompanionPhase::Delivering).into(),
                };
                all_done_and_ok = true;
            }
        }

        if !reveal_paths.is_empty() {
            let reveal = self.settings.read().unwrap().reveal_in_explorer;
            let all_finished = {
                let s = self.state.lock().unwrap();
                s.jobs.iter().all(|j| j.status.is_finished())
            };
            if reveal && all_finished {
                let _ = file_actions::reveal_in_explorer(&reveal_paths);
            }
        }

        self.emit_update();

        let state_arc = self.state.clone();
        let runner_deliver = self.clone();
        let delivering = {
            let s = state_arc.lock().unwrap();
            s.companion.phase == CompanionPhase::Delivering
        };
        if delivering {
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(480)).await;
                let mut emit = false;
                {
                    let mut s = state_arc.lock().unwrap();
                    if s.companion.phase == CompanionPhase::Delivering {
                        s.companion = CompanionStatePayload {
                            phase: CompanionPhase::Success,
                            gaze: 0.0,
                            caption: CompanionStatePayload::caption_for(CompanionPhase::Success).into(),
                        };
                        emit = true;
                    }
                }
                if emit {
                    runner_deliver.emit_update();
                }
            });
        }

        if all_done_and_ok {
            self.schedule_hide();
        }
    }

    pub fn cancel_job(&self, id: &str) {
        {
            let mut s = self.state.lock().unwrap();
            if let Some(flag) = s.cancellations.get(id) {
                flag.store(true, Ordering::Relaxed);
            }
            if let Some(j) = s.jobs.iter_mut().find(|j| j.id == id && !j.status.is_finished()) {
                j.status = JobStatus::Cancelled;
            }
            s.companion = CompanionStatePayload {
                phase: CompanionPhase::Cancelled,
                gaze: 0.0,
                caption: CompanionStatePayload::caption_for(CompanionPhase::Cancelled).into(),
            };
        }
        self.emit_update();
        self.schedule_hide();
    }

    pub fn cancel_all(&self) {
        {
            let mut s = self.state.lock().unwrap();
            for flag in s.cancellations.values() {
                flag.store(true, Ordering::Relaxed);
            }
            s.jobs.clear();
            s.cancellations.clear();
            s.reserved.clear();
            s.expanded = false;
        }
        self.emit_update();
        if let Some(win) = self.app.get_webview_window("island") {
            let _ = win.hide();
        }
    }

    pub fn dismiss_all(&self) {
        {
            let mut s = self.state.lock().unwrap();
            s.jobs.clear();
            s.cancellations.clear();
            s.reserved.clear();
            s.expanded = false;
            s.hide_generation += 1;
        }
        self.emit_update();
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(240)).await;
            if let Some(win) = app.get_webview_window("island") {
                let _ = win.hide();
            }
        });
    }

    pub fn set_hover_results(&self, hovering: bool) {
        {
            let mut s = self.state.lock().unwrap();
            s.hovering_results = hovering;
            if hovering {
                s.hide_generation += 1;
            }
        }
        if !hovering {
            self.schedule_hide();
        }
    }

    fn schedule_hide(&self) {
        let (gen_val, delay_ms) = {
            let mut s = self.state.lock().unwrap();
            if s.jobs.is_empty()
                || !s.jobs.iter().all(|j| j.status.is_finished())
                || s.jobs.iter().any(|j| matches!(j.status, JobStatus::Failed { .. }))
            {
                return;
            }
            let style = self.settings.read().unwrap().progress_style;
            if style == ProgressStyle::Card && s.hovering_results {
                return;
            }
            s.hide_generation += 1;
            (
                s.hide_generation,
                if style == ProgressStyle::Pill { 2400 } else { 8000 },
            )
        };

        let state_arc = self.state.clone();
        let app = self.app.clone();
        let runner = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
            let should_hide = {
                let mut s = state_arc.lock().unwrap();
                if s.hide_generation == gen_val
                    && s.jobs.iter().all(|j| j.status.is_finished())
                    && !s.jobs.iter().any(|j| matches!(j.status, JobStatus::Failed { .. }))
                {
                    s.expanded = false;
                    true
                } else {
                    false
                }
            };
            if should_hide {
                runner.emit_update();
                tokio::time::sleep(std::time::Duration::from_millis(260)).await;
                let still_hidden = {
                    let mut s = state_arc.lock().unwrap();
                    if !s.expanded && s.hide_generation == gen_val {
                        s.jobs.clear();
                        s.cancellations.clear();
                        true
                    } else {
                        false
                    }
                };
                if still_hidden {
                    if let Some(win) = app.get_webview_window("island") {
                        let _ = win.hide();
                    }
                }
            }
        });
    }

    fn show_island_window(&self) {
        let (show_island, style) = {
            let cfg = self.settings.read().unwrap();
            (cfg.show_progress_island, cfg.progress_style)
        };
        if !show_island {
            if let Some(win) = self.app.get_webview_window("island") {
                let _ = win.hide();
            }
            return;
        }
        let rows = {
            let s = self.state.lock().unwrap();
            s.jobs.len().clamp(1, 3)
        };
        if let Some(win) = self.app.get_webview_window("island") {
            let (w, h) = if style == ProgressStyle::Pill {
                (470.0, 74.0 + (rows as f64) * 76.0)
            } else {
                (380.0, 34.0 + (rows as f64) * 96.0)
            };
            let target_mon = cursor_monitor(&self.app)
                .or_else(|| win.current_monitor().ok().flatten())
                .or_else(|| win.primary_monitor().ok().flatten());
            if let Some(mon) = target_mon {
                let scale = mon.scale_factor();
                let mon_pos = mon.position();
                let mon_size = mon.size();
                let phys_w = (w * scale).round() as i32;
                let phys_h = (h * scale).round() as i32;
                let px = if style == ProgressStyle::Pill {
                    mon_pos.x + ((mon_size.width as i32) - phys_w) / 2
                } else {
                    mon_pos.x + (mon_size.width as i32) - phys_w - (20.0 * scale).round() as i32
                };
                let py = if style == ProgressStyle::Pill {
                    mon_pos.y
                } else {
                    mon_pos.y + (12.0 * scale).round() as i32
                };
                let _ = win.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(px, py)));
                let _ = win.set_size(tauri::Size::Physical(tauri::PhysicalSize::new(
                    phys_w.max(1) as u32,
                    phys_h.max(1) as u32,
                )));
            }
            let _ = win.show();
        }
    }
}

fn cursor_monitor(app: &AppHandle) -> Option<tauri::Monitor> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&mut pt) }.is_ok() {
            if let Ok(monitors) = app.available_monitors() {
                for m in monitors {
                    let pos = m.position();
                    let size = m.size();
                    if pt.x >= pos.x
                        && pt.y >= pos.y
                        && pt.x < pos.x + size.width as i32
                        && pt.y < pos.y + size.height as i32
                    {
                        return Some(m);
                    }
                }
            }
        }
    }
    let _ = app;
    None
}
