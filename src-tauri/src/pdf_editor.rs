use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use uuid::Uuid;

#[derive(Clone)]
pub struct LocalServer {
    pub port: u16,
    state: Arc<RwLock<ServerState>>,
}

struct ServerState {
    pdf_sessions: HashMap<String, PathBuf>,
    media_tokens: HashMap<String, PathBuf>,
    pdfjs_root: Option<PathBuf>,
}

impl LocalServer {
    pub async fn start(pdfjs_root: Option<PathBuf>) -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Failed binding local loopback server: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| e.to_string())?
            .port();

        let state = Arc::new(RwLock::new(ServerState {
            pdf_sessions: HashMap::new(),
            media_tokens: HashMap::new(),
            pdfjs_root,
        }));

        let state_bg = state.clone();
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, addr)) => {
                        let st = state_bg.clone();
                        tokio::spawn(async move {
                            let _ = handle_conn(stream, addr, port, st).await;
                        });
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self { port, state })
    }

    pub fn set_pdfjs_root(&self, root: PathBuf) {
        if let Ok(mut w) = self.state.write() {
            w.pdfjs_root = Some(root);
        }
    }

    pub fn register_pdf_session(&self, path: PathBuf) -> Result<String, String> {
        let meta = fs::metadata(&path).map_err(|_| "Could not read PDF file.".to_string())?;
        if meta.len() == 0 || meta.len() > crate::paths::MAX_PDF_EDITOR_BYTES {
            return Err("Choose a PDF up to 128 MB for editing.".into());
        }
        let mut head = [0u8; 1024];
        {
            let mut f = File::open(&path).map_err(|_| "Could not open PDF file.".to_string())?;
            let n = f.read(&mut head).unwrap_or(0);
            if !head[..n].windows(5).any(|w| w == b"%PDF-") {
                return Err("This file is not a readable PDF.".into());
            }
        }
        let token = Uuid::new_v4().to_string();
        {
            let mut w = self.state.write().map_err(|_| "Server lock poisoned.".to_string())?;
            if w.pdfjs_root.as_ref().map(|p| p.join("web/viewer.html").exists()).unwrap_or(false) == false {
                return Err("The bundled PDF.js editor assets are missing.".into());
            }
            w.pdf_sessions.insert(token.clone(), path);
        }
        Ok(format!(
            "http://127.0.0.1:{}/pdf/{token}/web/viewer.html?file=../document.pdf",
            self.port
        ))
    }

    pub fn register_media(&self, path: PathBuf) -> String {
        let token = Uuid::new_v4().to_string();
        if let Ok(mut w) = self.state.write() {
            w.media_tokens.insert(token.clone(), path);
        }
        format!("http://127.0.0.1:{}/media/{token}", self.port)
    }

    pub fn unregister_media(&self, url: &str) {
        if let Some(token) = url.rsplit('/').next() {
            if let Ok(mut w) = self.state.write() {
                w.media_tokens.remove(token);
            }
        }
    }
}

fn mime_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .as_deref()
    {
        Some("html") => "text/html; charset=utf-8",
        Some("mjs") | Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("json") => "application/json",
        Some("wasm") => "application/wasm",
        Some("ftl") => "text/plain; charset=utf-8",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("bmp") => "image/bmp",
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("webm") => "video/webm",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        Some("mp3") => "audio/mpeg",
        Some("m4a") | Some("aac") => "audio/mp4",
        Some("wav") => "audio/wav",
        Some("ogg") => "audio/ogg",
        Some("opus") => "audio/opus",
        Some("flac") => "audio/flac",
        Some("pdf") => "application/pdf",
        _ => "application/octet-stream",
    }
}

async fn handle_conn(
    mut stream: TcpStream,
    _addr: SocketAddr,
    port: u16,
    state: Arc<RwLock<ServerState>>,
) -> Result<(), ()> {
    let mut buf = vec![0u8; 16_384];
    let n = stream.read(&mut buf).await.map_err(|_| ())?;
    if n == 0 {
        return Ok(());
    }
    let req_str = String::from_utf8_lossy(&buf[..n]);
    let mut lines = req_str.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("");

    let mut host_ok = false;
    let mut range_hdr: Option<String> = None;
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if kl == "host" {
                let expected = format!("127.0.0.1:{port}");
                if val == expected || val == format!("localhost:{port}") {
                    host_ok = true;
                }
            } else if kl == "range" {
                range_hdr = Some(val.to_string());
            }
        }
    }

    if !host_ok || (method != "GET" && method != "HEAD") {
        let _ = send_simple(&mut stream, "404 Not Found", "text/plain", b"").await;
        return Ok(());
    }

    let req_path = raw_target.split('?').next().unwrap_or("/");

    if let Some(rest) = req_path.strip_prefix("/media/") {
        let file_path = {
            let r = state.read().map_err(|_| ())?;
            r.media_tokens.get(rest).cloned()
        };
        if let Some(path) = file_path {
            let _ = send_file_with_range(&mut stream, &path, range_hdr.as_deref(), method == "HEAD").await;
            return Ok(());
        }
        let _ = send_simple(&mut stream, "404 Not Found", "text/plain", b"").await;
        return Ok(());
    }

    if let Some(rest) = req_path.strip_prefix("/pdf/") {
        let Some((token, rel)) = rest.split_once('/') else {
            let _ = send_simple(&mut stream, "404 Not Found", "text/plain", b"").await;
            return Ok(());
        };
        let (doc_path, pdfjs_root) = {
            let r = state.read().map_err(|_| ())?;
            (r.pdf_sessions.get(token).cloned(), r.pdfjs_root.clone())
        };
        let Some(doc_path) = doc_path else {
            let _ = send_simple(&mut stream, "404 Not Found", "text/plain", b"").await;
            return Ok(());
        };
        if rel == "document.pdf" {
            let _ = send_file_with_range(&mut stream, &doc_path, range_hdr.as_deref(), method == "HEAD").await;
            return Ok(());
        }
        let segs: Vec<&str> = rel.split('/').collect();
        let valid_prefix = matches!(segs.first().copied(), Some("build" | "web"));
        let valid_chars = segs.iter().all(|s| {
            !s.is_empty()
                && *s != "."
                && *s != ".."
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_')
        });
        if valid_prefix && valid_chars {
            if let Some(root) = pdfjs_root {
                let asset = root.join(rel);
                if let Ok(bytes) = fs::read(&asset) {
                    let _ = send_simple(&mut stream, "200 OK", mime_for(&asset), &bytes).await;
                    return Ok(());
                }
            }
        }
    }

    let _ = send_simple(&mut stream, "404 Not Found", "text/plain", b"").await;
    Ok(())
}

async fn send_simple(stream: &mut TcpStream, status: &str, mime: &str, body: &[u8]) -> Result<(), ()> {
    let headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(headers.as_bytes()).await.map_err(|_| ())?;
    if !body.is_empty() {
        stream.write_all(body).await.map_err(|_| ())?;
    }
    Ok(())
}

async fn send_file_with_range(
    stream: &mut TcpStream,
    path: &Path,
    range_hdr: Option<&str>,
    head_only: bool,
) -> Result<(), ()> {
    let meta = fs::metadata(path).map_err(|_| ())?;
    let total = meta.len();
    let mime = mime_for(path);

    let (start, end, is_partial) = if let Some(rh) = range_hdr.and_then(|s| s.strip_prefix("bytes=")) {
        if let Some((a, b)) = rh.split_once('-') {
            let s = a.trim().parse::<u64>().unwrap_or(0);
            let e = if b.trim().is_empty() {
                total.saturating_sub(1)
            } else {
                b.trim().parse::<u64>().unwrap_or(total.saturating_sub(1)).min(total.saturating_sub(1))
            };
            if s <= e && s < total {
                (s, e, true)
            } else {
                (0, total.saturating_sub(1), false)
            }
        } else {
            (0, total.saturating_sub(1), false)
        }
    } else {
        (0, total.saturating_sub(1), false)
    };

    let len = if total == 0 { 0 } else { end - start + 1 };
    let status = if is_partial { "206 Partial Content" } else { "200 OK" };
    let content_range = if is_partial {
        format!("Content-Range: bytes {start}-{end}/{total}\r\n")
    } else {
        String::new()
    };

    let headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {len}\r\nAccept-Ranges: bytes\r\n{content_range}Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(headers.as_bytes()).await.map_err(|_| ())?;

    if head_only || len == 0 {
        return Ok(());
    }

    let mut f = File::open(path).map_err(|_| ())?;
    f.seek(SeekFrom::Start(start)).map_err(|_| ())?;
    let mut remaining = len;
    let mut buf = vec![0u8; 65_536];
    while remaining > 0 {
        let to_read = (remaining as usize).min(buf.len());
        let read_n = f.read(&mut buf[..to_read]).map_err(|_| ())?;
        if read_n == 0 {
            break;
        }
        stream.write_all(&buf[..read_n]).await.map_err(|_| ())?;
        remaining -= read_n as u64;
    }
    Ok(())
}
