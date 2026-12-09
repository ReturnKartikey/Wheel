pub mod audio_engine;
pub mod document_engine;
pub mod docx_reader;
pub mod docx_writer;
pub mod ffmpeg;
pub mod image_engine;
pub mod subtitle_engine;
pub mod video_engine;

use crate::models::{FileFormat, FormatCategory};
use crate::paths::StagedOutput;
use crate::settings::AppSettings;
use crate::updater;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct ConversionRequest<'a> {
    pub source: &'a Path,
    pub source_format: FileFormat,
    pub target: FileFormat,
    pub destination: &'a Path,
    pub settings: &'a AppSettings,
    pub cancel: &'a AtomicBool,
    pub on_progress: &'a dyn Fn(f64),
}

pub fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Cancelled.".to_string())
    } else {
        Ok(())
    }
}

pub fn convert_file(req: ConversionRequest<'_>) -> Result<PathBuf, String> {
    check_cancel(req.cancel)?;
    updater::log(&format!(
        "convert {} -> {} ({})",
        req.source_format.display_name(),
        req.target.display_name(),
        req.source.display_name_lossy()
    ));

    let staged = StagedOutput::new(req.destination)?;
    let res = match req.source_format.category() {
        FormatCategory::Image => image_engine::convert(&req, &staged.stage_path),
        FormatCategory::Audio => audio_engine::convert(&req, &staged.stage_path),
        FormatCategory::Video => video_engine::convert(&req, &staged.stage_path),
        FormatCategory::Document => document_engine::convert(&req, &staged.stage_path),
        FormatCategory::Subtitle => subtitle_engine::convert(&req, &staged.stage_path),
        FormatCategory::Archive => Err(format!(
            "Archive conversion from {} is disabled for safety.",
            req.source_format.display_name()
        )),
    };

    match res {
        Ok(()) => {
            check_cancel(req.cancel)?;
            staged.publish()
        }
        Err(e) => Err(e),
    }
}

trait PathLogExt {
    fn display_name_lossy(&self) -> String;
}

impl PathLogExt for Path {
    fn display_name_lossy(&self) -> String {
        self.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.to_string_lossy().to_string())
    }
}
