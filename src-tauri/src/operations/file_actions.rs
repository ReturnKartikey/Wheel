use crate::models::FileActionId;
use crate::paths::{file_name, stripped_base_name, unique_url};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn reveal_in_explorer(paths: &[PathBuf]) -> Result<(), String> {
    let Some(first) = paths.first() else {
        return Ok(());
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let raw = first.to_string_lossy();
        let clean = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        if !clean.contains('"') {
            Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{clean}\""))
                .spawn()
                .map_err(|e| format!("Failed opening Explorer: {e}"))?;
            return Ok(());
        }
    }
    Command::new("explorer.exe")
        .arg(format!("/select,{}", first.to_string_lossy()))
        .spawn()
        .map_err(|e| format!("Failed opening Explorer: {e}"))?;
    Ok(())
}

pub fn duplicate_files(paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut outputs = Vec::with_capacity(paths.len());
    for src in paths {
        let dir = src.parent().unwrap_or_else(|| Path::new("."));
        let base = stripped_base_name(&file_name(src));
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("");
        let dest = if ext.is_empty() {
            unique_url(dir, &base, "copy", "bak", &HashSet::new())
        } else {
            unique_url(dir, &base, "copy", ext, &HashSet::new())
        };
        fs::copy(src, &dest).map_err(|e| format!("Failed duplicating {}: {e}", file_name(src)))?;
        outputs.push(dest);
    }
    Ok(outputs)
}

pub fn hash_report(paths: &[PathBuf]) -> Result<String, String> {
    let mut lines = Vec::with_capacity(paths.len());
    let mut buf = vec![0u8; 1_048_576];
    for p in paths {
        let mut f = File::open(p).map_err(|_| format!("Could not read {}.", file_name(p)))?;
        let mut hasher = Sha256::new();
        loop {
            let n = f.read(&mut buf).map_err(|_| format!("Error reading {}.", file_name(p)))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let digest = hasher.finalize();
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        lines.push(format!("{hex}  {}", file_name(p)));
    }
    Ok(lines.join("\n"))
}

pub fn encode_dropfiles_wide_list(paths: &[PathBuf]) -> Vec<u16> {
    let mut wide_list = Vec::new();
    for p in paths {
        let raw = p.to_string_lossy();
        let clean = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        wide_list.extend(clean.encode_utf16());
        wide_list.push(0);
    }
    wide_list.push(0);
    wide_list
}

#[cfg(windows)]
pub fn build_dropfiles_bytes(paths: &[PathBuf]) -> Vec<u8> {
    use windows::Win32::UI::Shell::DROPFILES;
    let wide_list = encode_dropfiles_wide_list(paths);
    let header_size = std::mem::size_of::<DROPFILES>();
    let total_bytes = header_size + wide_list.len() * std::mem::size_of::<u16>();
    let mut buf = vec![0u8; total_bytes];
    unsafe {
        let dropfiles = buf.as_mut_ptr() as *mut DROPFILES;
        (*dropfiles).pFiles = header_size as u32;
        (*dropfiles).fWide = true.into();
        let dst = buf.as_mut_ptr().add(header_size) as *mut u16;
        std::ptr::copy_nonoverlapping(wide_list.as_ptr(), dst, wide_list.len());
    }
    buf
}

#[cfg(windows)]
fn write_clipboard_bytes(format: u32, payload: &[u8]) -> Result<(), String> {
    use std::time::Duration;
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
    };

    unsafe {
        let mut opened = false;
        for attempt in 0..5 {
            match OpenClipboard(None) {
                Ok(()) => {
                    opened = true;
                    break;
                }
                Err(_) if attempt < 4 => std::thread::sleep(Duration::from_millis(10)),
                Err(e) => return Err(format!("Clipboard busy: {e}")),
            }
        }
        if !opened {
            return Err("Clipboard busy.".into());
        }
        let _ = EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, payload.len()).map_err(|e| {
            let _ = CloseClipboard();
            format!("Clipboard alloc failed: {e}")
        })?;
        let dst = GlobalLock(hmem) as *mut u8;
        if dst.is_null() {
            let _ = GlobalFree(Some(hmem));
            let _ = CloseClipboard();
            return Err("Clipboard lock failed.".into());
        }
        std::ptr::copy_nonoverlapping(payload.as_ptr(), dst, payload.len());
        let _ = GlobalUnlock(hmem);
        if SetClipboardData(format, Some(HANDLE(hmem.0))).is_err() {
            let _ = GlobalFree(Some(hmem));
            let _ = CloseClipboard();
            return Err("Clipboard write failed.".into());
        }
        let _ = CloseClipboard();
    }
    Ok(())
}

#[cfg(windows)]
pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    use windows::Win32::System::Ole::CF_UNICODETEXT;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = unsafe {
        std::slice::from_raw_parts(
            wide.as_ptr() as *const u8,
            wide.len() * std::mem::size_of::<u16>(),
        )
    };
    write_clipboard_bytes(CF_UNICODETEXT.0 as u32, bytes)
}

#[cfg(windows)]
pub fn copy_files_to_clipboard(paths: &[PathBuf]) -> Result<(), String> {
    use windows::Win32::System::Ole::CF_HDROP;
    let bytes = build_dropfiles_bytes(paths);
    write_clipboard_bytes(CF_HDROP.0 as u32, &bytes)
}

#[cfg(not(windows))]
pub fn copy_text_to_clipboard(_text: &str) -> Result<(), String> {
    Err("Clipboard requires Windows.".into())
}

#[cfg(not(windows))]
pub fn copy_files_to_clipboard(_paths: &[PathBuf]) -> Result<(), String> {
    Err("Clipboard requires Windows.".into())
}

pub fn run_file_action(action: FileActionId, paths: &[PathBuf]) -> Result<String, String> {
    match action {
        FileActionId::Reveal => {
            reveal_in_explorer(paths)?;
            Ok(format!("Revealed {} item(s) in Explorer.", paths.len()))
        }
        FileActionId::Copy => {
            copy_files_to_clipboard(paths)?;
            Ok(format!("Copied {} file(s) to clipboard.", paths.len()))
        }
        FileActionId::Paths => {
            let joined = paths
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            copy_text_to_clipboard(&joined)?;
            Ok(format!("Copied {} path(s) to clipboard.", paths.len()))
        }
        FileActionId::Duplicate => {
            let out = duplicate_files(paths)?;
            Ok(format!("Created {} duplicate copy(ies).", out.len()))
        }
        FileActionId::Hash => {
            let report = hash_report(paths)?;
            copy_text_to_clipboard(&report)?;
            Ok(report)
        }
    }
}

/// Moves a single file to the Windows Recycle Bin (`FO_DELETE` + `FOF_ALLOWUNDO`).
#[cfg(windows)]
pub fn move_to_recycle_bin(path: &Path) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
        SHFILEOPSTRUCTW,
    };

    if !path.exists() {
        return Err(format!("Source file does not exist: {}", path.display()));
    }

    let raw = path.to_string_lossy();
    let clean = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let mut wide: Vec<u16> = clean.encode_utf16().collect();
    wide.push(0);
    wide.push(0);

    let mut op = SHFILEOPSTRUCTW {
        hwnd: Default::default(),
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        pTo: PCWSTR::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        fAnyOperationsAborted: Default::default(),
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: PCWSTR::null(),
    };

    let res = unsafe { SHFileOperationW(&mut op) };
    if res == 0 && !op.fAnyOperationsAborted.as_bool() {
        Ok(())
    } else if op.fAnyOperationsAborted.as_bool() {
        Err("Move to Recycle Bin was aborted.".into())
    } else {
        Err(format!("SHFileOperationW failed with code 0x{res:X}"))
    }
}

#[cfg(not(windows))]
pub fn move_to_recycle_bin(_path: &Path) -> Result<(), String> {
    Err("Moving files to the Recycle Bin requires Windows.".into())
}
