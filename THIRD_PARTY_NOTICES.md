# Third-party notices

**Wheel** for Windows is distributed under **GPL-3.0-only** (`LICENSE`).

## Satsuma

- Source: https://github.com/plyght/satsuma
- Revision reference: `6cb76b78e1932bcdb297be73454ed75d09c252cc`
- Copyright (c) 2026 plyght. MIT License.

Original MIT rights and attribution for core conversion, compressor, metadata, and 26-tool workflows are preserved.

## Mozilla PDF.js (Bundled Editor)

- Distribution: Mozilla PDF.js **6.5.438** (Apache License 2.0) from https://github.com/mozilla/pdf.js/releases/tag/v6.5.438
- Retained under `src-tauri/resources/PDFEditor/` with original `LICENSE`.
- Viewer HTML is patched locally to restrict `connect-src` to `'self'` and inject `local-options.js` (disabling PDF scripting and remote downloads, enabling signature editor and local annotation). PDFs are served read-only over loopback HTTP only when invoked.

## Open-Source Rust & Frontend Dependencies

- **Tauri v2** (MIT / Apache-2.0) and **WebView2** (Windows system runtime)
- **Rust crates**: `windows` (MIT/Apache-2.0), `image` (MIT/Apache-2.0), `resvg` / `usvg` / `tiny-skia` (MPL-2.0 / MIT / Apache-2.0), `hayro` / `hayro-interpret` / `hayro-syntax` / `vello_cpu` (Apache-2.0 / MIT), `lopdf` (MIT), `pdf-extract` (MIT), `little_exif` / `kamadak-exif` (MIT/BSD), `zip` (MIT), `quick-xml` (MIT), `reqwest` / `tokio` / `serde` (MIT/Apache-2.0), `sha2` (MIT/Apache-2.0)
- **Frontend packages**: React 19 (MIT), TypeScript (Apache-2.0), Tailwind CSS v4 (MIT), Vite 8 (MIT), Lucide Icons (ISC)

## Optional External FFmpeg

FFmpeg (`ffmpeg.exe` / `ffprobe.exe`) is **not bundled** inside the installer. Users may use an existing system FFmpeg on `PATH`, browse to a local executable, or download an external static build via the opt-in button in **Settings → Formats**. Its own FFmpeg GPL/LGPL build terms apply independently.
