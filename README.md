<p align="center">
  <img src="docs/assets/logo.png" alt="Wheel logo" width="96" />
</p>

<h1 align="center">PowerWheel</h1>

<p align="center">
  A fast, 100% local Windows 10/11 file converter, Explorer drag-wheel launcher, and 30-tool media &amp; PDF suite.
  <br />
  No accounts, no cloud uploads, no telemetry.
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9PPHHNJM5W00?mode=direct">
    <img src="https://get.microsoft.com/images/en-us%20dark.svg" alt="Download PowerWheel from the Microsoft Store" width="200" />
  </a>
</p>

<p align="center">
  <a href="https://github.com/ReturnKartikey/PowerWheel/releases/latest"><strong>Download Latest Release</strong></a>
  ·
  <a href="https://github.com/ReturnKartikey/PowerWheel/issues">Report a Bug</a>
</p>

---

## Screenshots

<table>
  <tr>
    <td><img src="docs/assets/screenshot-1.png" alt="Wheel screenshot 1" /></td>
    <td><img src="docs/assets/screenshot-2.png" alt="Wheel screenshot 2" /></td>
  </tr>
  <tr>
    <td><img src="docs/assets/screenshot-3.png" alt="Wheel screenshot 3" /></td>
    <td><img src="docs/assets/screenshot-4.png" alt="Wheel screenshot 4" /></td>
  </tr>
  <tr>
    <td><img src="docs/assets/screenshot-5.png" alt="Wheel screenshot 5" /></td>
    <td><img src="docs/assets/screenshot-6.png" alt="Wheel screenshot 6" /></td>
  </tr>
</table>

---

## Key Features

- **Liquid Glass Drag Wheels**: Drag files in File Explorer or on the Desktop while holding a hotkey to open a radial wheel right under your cursor:
  - **Convert Wheel** (`Shift` by default)
  - **Tools Wheel** (`Ctrl + Shift` or `Alt + Shift`)
  - **File Actions** (`Ctrl + Alt` — Reveal, Copy Files, Copy Paths, Duplicate, SHA-256)
- **Windows Explorer Right-Click Menu**: Convert, edit, or batch-open files and folders directly from Explorer (toggleable in Settings).
- **Batch Drop Workspace**: Queue up to **5,000 files** with recursive folder drag-and-drop.
- **30 Built-In Local Tools**:
  - **PDF**: Edit/annotate (offline PDF.js), Organize pages (fast Rust `hayro` thumbnails + drag reorder), Merge, Split, Create PDF.
  - **Images**: Compress, Resize, Rotate & Flip, Crop, Edit photo (17 adjustments + presets), Add background/frame, Redact, Create collage, multi-size `.ico` export.
  - **Video & Audio**: Trim, Crop, Speed, Join, Split, Extract frames, Redact, Normalize loudness, Audio visualizer, Trim/Bleep/Channel tools (powered by local FFmpeg, one-click installable in Batch/Settings).
  - **Documents & Archives**: `.7z` / `.zip` / `.tar.gz`, `.md` / `.html` / `.csv` / `.epub` → `.pdf`, `.srt` / `.vtt` / `.ass` subtitles, and metadata inspection/stripping.
- **Top & Corner Progress HUD**: Live progress indicator with direct **Open** and **Show in Explorer** actions.
- **In-App Auto-Updater**: Switch between **Stable** and **Beta** channels directly in **Settings → About**.

---

## Installation

1. Download the latest installer from [**GitHub Releases**](https://github.com/ReturnKartikey/PowerWheel/releases/latest):
   - **Installer (Recommended):** `PowerWheel_<version>_x64-setup.exe` or `PowerWheel_<version>_x64_en-US.msi`
   - **Portable:** `PowerWheel_<version>_x64_portable.zip`
2. Or install via **Microsoft Store** (**PowerWheel**) / **Winget** / **Scoop** manifests in [`packaging/`](packaging).

> **Note:** Video and audio tools use **FFmpeg**, which PowerWheel detects on `PATH` or downloads and installs locally in one click from Batch/Tools or **Settings → About / Formats**.

---

## Build from Source

Prerequisites on Windows 10/11 (x64): **Rust** (`stable-x86_64-pc-windows-msvc`), **Node.js**, **VS C++ Build Tools**, and **WebView2**.

```powershell
npm install
npm run build
Push-Location src-tauri
cargo test
Pop-Location
npm run tauri build
```

---

## License

Licensed under **GPL-3.0-only** ([LICENSE](LICENSE)). See [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for third-party attributions.
