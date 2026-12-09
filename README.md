# Wheel for Windows

A native **Windows 10/11** local file converter, drag-wheel launcher, top-of-screen progress island, and 26-tool media/document/image suite (`GPL-3.0-only`). Everything runs locally on your machine with no account or telemetry.

## Downloadable Releases

Pre-built x64 Windows packages are placed in `dist-release/` (ignored by git so you can attach them directly to GitHub Releases) along with `SHA256SUMS.txt`:

- **NSIS Installer (`.exe`)**: `dist-release/Wheel_1.0.0_x64-setup.exe`
- **Windows Installer (`.msi`)**: `dist-release/Wheel_1.0.0_x64_en-US.msi`
- **Portable Archive (`.zip`)**: `dist-release/Wheel_1.0.0_x64_portable.zip` (includes `wheel.exe` and `resources/PDFEditor/`)

> Optional external **FFmpeg** (`ffmpeg.exe` / `ffprobe.exe`) can be detected from `PATH`, pointed to manually, or downloaded with one click inside **Settings → Formats** for video/audio conversion and media tools.

## Features

- **Liquid Glass Drag Wheels**:
  - Translucent frosted radial wheel (`GlassWheel`) with Signal Orange (`#FF5E1A`) active wedge highlight.
  - Drag files in File Explorer or Desktop and hold **Shift** for the **Convert** wheel.
  - Hold **Alt + Shift** (or **Ctrl + Shift**) for the **Tools** wheel.
  - Hold **Ctrl + Alt** for **File Actions** (`Reveal`, `Copy Files`, `Copy Paths`, `Duplicate`, `SHA-256`).
  - Supports **Excluded Applications** (`Settings → General`) and tray file picking (`Convert Files…`, `Open Tool for Files…`, `File Actions…`, `Open Batch Drop Window…`).
- **Top-of-Screen Progress Island**:
  - **Pure black** or frosted **Glass** surface styles and **Card** or compact **Pill** progress layouts.
  - Animated Wheel companion (`CitrusCompanion`), cancellation controls, auto-dismiss on success, and direct **Open** / **Reveal** actions.
- **Batch Drop Window**:
  - Drop multiple files onto the batch window to convert shared target formats, launch common tools, or run bulk file actions.
- **All 26 Interactive Tools**:
  - **General**: Compress, Edit metadata (inspect/edit/strip sensitive tags or all metadata).
  - **Images**: Edit photo (17 adjustments + film presets), Add a background (color/gradient/blurred image + corners/shadow), Crop image, Redact photo (solid/blur/pixelate), Resize images, Rotate & flip, Create a PDF, Create a collage.
  - **Video**: Trim video, Crop video, Change video speed (with pitch preservation), Join videos, Save video frames, Split video, Redact video (spatial + optional time windows).
  - **Audio**: Normalize volume (LUFS/True Peak/LRA), Audio visualizer (bars/waveform/artwork to MP4), Trim audio (with auto-silence detection), Audio channels (mono/stereo/left/right/swap/gain), Bleep audio.
  - **PDF**: Edit PDF (bundled Mozilla PDF.js `6.5.438` offline viewer/annotator/signature editor over read-only loopback HTTP), Merge PDFs, Organize PDF pages (pure-Rust `hayro` CPU raster thumbnails, reorder, rotate, duplicate, delete), Split PDF (every page, fixed batch, or custom ranges).
- **Documents & Subtitles**:
  - Pure-Rust image conversion (`JPG`, `PNG`, `WebP`, `BMP`, `TIFF`, `SVG` via `resvg`, `AVIF`), PDF ↔ DOCX/TXT/Images, bounded `.docx` XML reader/writer (with DTD/XXE guards), and `SRT` ↔ `VTT` ↔ `TXT` subtitle conversion.

## Tech Stack

- **Backend**: Rust (`1.100.1`), Tauri (`2.13.0`), `windows` (`0.101.0`), `hayro` (`0.10.0`), `resvg` (`0.51.0`), `lopdf` (`0.48.0`), `image` (`0.25.10`), `quick-xml` (`0.42.0`), `zip` (`9.9.0`)
- **Frontend**: React (`19.3.1`), TypeScript (`7.0.2`), Vite (`8.4.2`), Tailwind CSS (`4.3.5`), Lucide Icons

## Build & Test from Source

Prerequisites on Windows 10/11 x64:
- Rust toolchain (`stable-x86_64-pc-windows-msvc`)
- Node.js + npm
- Microsoft Visual Studio C++ Build Tools & WebView2 Runtime

```powershell
npm install
npm run build
Push-Location src-tauri
cargo test
Pop-Location
npm run tauri build
```

## License & Attribution

Licensed under **GPL-3.0-only** ([LICENSE](LICENSE)). See [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for license and third-party notices.
