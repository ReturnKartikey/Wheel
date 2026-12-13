use crate::models::FileFormat;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const MAX_INPUT_BYTES: u64 = 100 * 1024 * 1024;
pub const MAX_PDF_EDITOR_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_OUTPUT_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_PIXELS: u64 = 40_000_000;
pub const MAX_BATCH_FILES: usize = 5_000;

pub fn validate_source_file(raw: &Path, max_bytes: u64) -> Result<PathBuf, String> {
    if !raw.is_absolute() {
        return Err("Only local absolute file paths are accepted.".into());
    }
    let s = raw.to_string_lossy();
    if s.starts_with(r"\\") && !s.starts_with(r"\\?\") {
        return Err("Network UNC paths are not supported.".into());
    }
    let meta = fs::symlink_metadata(raw).map_err(|_| format!("Could not read {}.", file_name(raw)))?;
    if meta.file_type().is_symlink() || is_blocked_reparse_point(raw, &meta) {
        return Err("Symbolic links and directory junctions are not supported.".into());
    }
    if !meta.is_file() {
        return Err("Select a regular local file, not a folder or device.".into());
    }
    let len = meta.len();
    if len == 0 {
        return Err(format!("{} is empty.", file_name(raw)));
    }
    if len > max_bytes {
        let mb = max_bytes / (1024 * 1024);
        return Err(format!("{} exceeds the {} MB file limit.", file_name(raw), mb));
    }
    let canonical = fs::canonicalize(raw).map_err(|_| format!("Could not resolve {}.", file_name(raw)))?;
    // Strip Windows extended-length prefix \\?\ when clean normal path is equivalent
    Ok(strip_verbatim_prefix(&canonical))
}

pub fn strip_verbatim_prefix(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        // Keep \\?\ for Windows long paths (>= 255 UTF-16 code units), strip for standard paths.
        if !stripped.starts_with("UNC\\") && stripped.encode_utf16().count() < 255 {
            return PathBuf::from(stripped);
        }
    }
    p.to_path_buf()
}

pub fn validate_output_dir(raw: &Path) -> Result<PathBuf, String> {
    if !raw.is_absolute() {
        return Err("Choose an absolute local output folder.".into());
    }
    let meta = fs::symlink_metadata(raw).map_err(|_| "Output folder does not exist.".to_string())?;
    if meta.file_type().is_symlink() || is_blocked_reparse_point(raw, &meta) || !meta.is_dir() {
        return Err("Choose a real local output folder.".into());
    }
    let canonical = fs::canonicalize(raw).map_err(|_| "Could not resolve output folder.".to_string())?;
    Ok(strip_verbatim_prefix(&canonical))
}

#[cfg(windows)]
fn is_blocked_reparse_point(path: &Path, meta: &fs::Metadata) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::{FindClose, FindFirstFileW, WIN32_FIND_DATAW};

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
    const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;

    if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) == 0 {
        return false;
    }

    // Allow Windows OneDrive / WOF cloud-filter reparse points while still blocking NTFS symlinks and junctions.
    let trimmed = path.to_string_lossy();
    let clean = trimmed.trim_end_matches(['\\', '/']);
    if path.parent().is_none() || clean.ends_with(':') {
        return false;
    }
    let wide: Vec<u16> = Path::new(clean)
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut data = WIN32_FIND_DATAW::default();
    unsafe {
        match FindFirstFileW(windows::core::PCWSTR(wide.as_ptr()), &mut data) {
            Ok(handle) => {
                let _ = FindClose(handle);
                matches!(
                    data.dwReserved0,
                    IO_REPARSE_TAG_SYMLINK | IO_REPARSE_TAG_MOUNT_POINT
                )
            }
            Err(_) => true,
        }
    }
}

#[cfg(not(windows))]
fn is_blocked_reparse_point(_path: &Path, _meta: &fs::Metadata) -> bool {
    false
}

pub fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| p.to_string_lossy().to_string())
}

pub fn stripped_base_name(file_name: &str) -> String {
    let lower = file_name.to_lowercase();
    if lower.ends_with(".tar.gz") && file_name.len() > 7 {
        return file_name[..file_name.len() - 7].to_string();
    }
    if lower.ends_with(".tgz") && file_name.len() > 4 {
        return file_name[..file_name.len() - 4].to_string();
    }
    if let Some(dot) = file_name.rfind('.') {
        if dot > 0 {
            return file_name[..dot].to_string();
        }
    }
    file_name.to_string()
}

pub fn sanitize_stem(raw: &str) -> String {
    let mut cleaned: String = raw
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if (c as u32) < 0x20 => '_',
            c => c,
        })
        .collect();
    while cleaned.ends_with(['.', ' ']) {
        cleaned.pop();
    }
    if cleaned.len() > 100 {
        cleaned = cleaned.chars().take(100).collect();
    }
    if cleaned.is_empty() {
        cleaned = "converted".into();
    }
    let upper = cleaned.to_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"];
    let is_com_lpt = (upper.starts_with("COM") || upper.starts_with("LPT"))
        && upper.len() == 4
        && upper.chars().nth(3).map(|c| c.is_ascii_digit()).unwrap_or(false);
    if reserved.contains(&upper.as_str()) || is_com_lpt {
        return format!("file-{cleaned}");
    }
    cleaned
}

pub fn output_url(
    source: &Path,
    target: FileFormat,
    dir: &Path,
    reserved: &HashSet<String>,
) -> PathBuf {
    let base = sanitize_stem(&stripped_base_name(&file_name(source)));
    let ext = target.file_extension();
    let mut candidate = format!("{base}.{ext}");
    let mut counter = 2usize;
    while reserved.contains(&candidate) || dir.join(&candidate).exists() {
        candidate = format!("{base} {counter}.{ext}");
        counter += 1;
    }
    dir.join(candidate)
}

/// Expands dropped files and recursively walks any dropped folders (skipping symlinks/junctions)
/// to collect supported files up to `max_files`.
pub fn expand_dropped_paths(raw_paths: &[PathBuf], max_files: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    fn walk_dir(
        dir: &Path,
        depth: usize,
        max_files: usize,
        seen: &mut HashSet<String>,
        out: &mut Vec<String>,
    ) {
        if depth > 24 || out.len() >= max_files {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut sorted: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        sorted.sort();
        for p in sorted {
            if out.len() >= max_files {
                break;
            }
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() || is_blocked_reparse_point(&p, &meta) {
                continue;
            }
            if meta.is_dir() {
                walk_dir(&p, depth + 1, max_files, seen, out);
            } else if meta.is_file() && FileFormat::detect(&p).is_some() {
                if let Ok(valid) = validate_source_file(&p, MAX_INPUT_BYTES) {
                    let s = valid.to_string_lossy().to_string();
                    if seen.insert(s.clone()) {
                        out.push(s);
                    }
                }
            }
        }
    }

    for p in raw_paths {
        if out.len() >= max_files {
            break;
        }
        if let Ok(meta) = fs::symlink_metadata(p) {
            if meta.is_dir() && !meta.file_type().is_symlink() && !is_blocked_reparse_point(p, &meta) {
                walk_dir(p, 0, max_files, &mut seen, &mut out);
                continue;
            }
        }
        let s = p.to_string_lossy().to_string();
        if seen.insert(s.clone()) {
            out.push(s);
        }
    }
    out
}

pub fn unique_url(dir: &Path, base_name: &str, suffix: &str, ext: &str, reserved: &HashSet<String>) -> PathBuf {
    let base = sanitize_stem(base_name);
    let mut candidate = if suffix.is_empty() {
        format!("{base}.{ext}")
    } else {
        format!("{base} {suffix}.{ext}")
    };
    let mut counter = 2usize;
    while reserved.contains(&candidate) || dir.join(&candidate).exists() {
        candidate = if suffix.is_empty() {
            format!("{base} {counter}.{ext}")
        } else {
            format!("{base} {suffix} {counter}.{ext}")
        };
        counter += 1;
    }
    dir.join(candidate)
}

pub fn unique_directory(dir: &Path, name: &str) -> PathBuf {
    let clean = sanitize_stem(name);
    let mut candidate = clean.clone();
    let mut counter = 2usize;
    while dir.join(&candidate).exists() {
        candidate = format!("{clean} {counter}");
        counter += 1;
    }
    dir.join(candidate)
}

/// Stage inside a hidden temporary sibling path and atomically publish without replacing existing files.
pub struct StagedOutput {
    pub stage_path: PathBuf,
    pub destination: PathBuf,
    committed: bool,
}

impl StagedOutput {
    pub fn new(destination: &Path) -> Result<Self, String> {
        let parent = destination
            .parent()
            .ok_or_else(|| "Invalid destination path.".to_string())?;
        fs::create_dir_all(parent).map_err(|e| format!("Cannot access output folder: {e}"))?;
        let ext = destination
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| !e.is_empty())
            .unwrap_or("tmp");
        let stage_name = format!(".wheel-{}.{}", Uuid::new_v4(), ext);
        Ok(Self {
            stage_path: parent.join(stage_name),
            destination: destination.to_path_buf(),
            committed: false,
        })
    }

    pub fn publish(mut self) -> Result<PathBuf, String> {
        if !self.stage_path.exists() {
            return Err(format!("Could not write {}.", file_name(&self.destination)));
        }
        let meta = fs::metadata(&self.stage_path)
            .map_err(|e| format!("Failed to inspect output: {e}"))?;
        if meta.is_file() && (meta.len() == 0 || meta.len() > MAX_OUTPUT_BYTES) {
            return Err("Output was empty or exceeded the 512 MB safety cap.".into());
        }
        // Never overwrite an existing destination; bump if a concurrent file appeared.
        let mut final_dest = self.destination.clone();
        if final_dest.exists() {
            let dir = final_dest.parent().unwrap_or_else(|| Path::new("."));
            let stem = stripped_base_name(&file_name(&final_dest));
            let ext = final_dest.extension().and_then(|e| e.to_str()).unwrap_or("");
            final_dest = if ext.is_empty() {
                unique_directory(dir, &stem)
            } else {
                unique_url(dir, &stem, "", ext, &HashSet::new())
            };
        }
        match fs::rename(&self.stage_path, &final_dest) {
            Ok(()) => {
                self.committed = true;
                Ok(final_dest)
            }
            Err(e) if meta.is_file() => {
                // Cross-device or lock fallback: exclusive create & copy
                let mut f = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&final_dest)
                    .map_err(|err| format!("Cannot create output {}: {err}", file_name(&final_dest)))?;
                let mut src = fs::File::open(&self.stage_path)
                    .map_err(|err| format!("Cannot read staged output: {err}"))?;
                if let Err(err) = io::copy(&mut src, &mut f) {
                    drop(f);
                    let _ = fs::remove_file(&final_dest);
                    return Err(format!("Failed writing output: {err} ({e})"));
                }
                let _ = f.sync_all();
                let _ = fs::remove_file(&self.stage_path);
                self.committed = true;
                Ok(final_dest)
            }
            Err(e) => Err(format!("Could not publish {}: {e}", file_name(&final_dest))),
        }
    }
}

impl Drop for StagedOutput {
    fn drop(&mut self) {
        if !self.committed && self.stage_path.exists() {
            if self.stage_path.is_dir() {
                let _ = fs::remove_dir_all(&self.stage_path);
            } else {
                let _ = fs::remove_file(&self.stage_path);
            }
        }
    }
}
