# Quick Image Converter

A lightweight, **portable Windows desktop utility** built with **Tauri v2 (Rust + WebView2)** and **React + TypeScript + Tailwind CSS**. Drag and drop images or entire folders onto the window to convert and compress them immediately—with zero installer required and all preferences saved automatically next to the executable.

---

## Features

- **True Portable Executable:** Builds to a single standalone `.exe` (`~9 MB`, zero external DLLs, no `%TEMP%` extraction on launch). Uses the Evergreen WebView2 Runtime pre-installed on Windows 11 and modern Windows 10.
- **Portable Settings Persistence:** Automatically saves your last-used configuration (`settings.json`) and WebView2 data in `./app-data/` beside the executable (via Tauri's `appDirectoriesOverride`). If launched from a read-only folder (such as `Program Files`), it detects this via a write-probe at startup and safely falls back to `%LOCALAPPDATA%`.
- **Drag-and-Drop Instant Conversion:** Uses native Tauri drag-and-drop (`onDragDropEvent`) to read real filesystem paths and start converting immediately upon drop.
- **Smart Default Output Folders:**
  - **Loose files:** Saved to `<original_parent>/quick-converted-images/`.
  - **Dropped folders:** Saved to `<dropped_folder>/quick-converted-images/<relative_subfolders>/`, automatically skipping any existing `quick-converted-images` folders, symlinks/junctions, hidden files/folders, and non-image files.
  - **Custom destination:** Optionally choose any output directory; loose files go directly into it, while dropped folders preserve `<dropped_folder>/<relative_subfolders>/` inside it.
- **Supported Formats:**
  - **Input:** `JPEG` (`.jpg`, `.jpeg`), `PNG`, `WebP`, `BMP`, `TIFF` (`.tif`, `.tiff`), and `GIF` (first frame for animated GIFs).
  - **Output:**
    - **WebP:** Quality `1–99` uses lossy `libwebp`; `100` automatically switches to **lossless** mode.
    - **JPEG:** Quality `1–100` (`4:4:4` pure Rust encoder), compositing transparent pixels over a solid white (`#FFFFFF`) background.
    - **PNG:** Always **lossless**, optimized automatically via `oxipng`.
- **Resolution & Quality Controls:**
  - Quick quality presets (`70`, `85`, `95`) + `1–100` slider (defaults to `85`).
  - Keep original resolution or resize proportionally by **max side (`px`)** or **scale (`%`)** using SIMD-accelerated `Lanczos3` (`fast_image_resize` with premultiplied alpha handling) and a strict **no-upscale** guard.
- **Metadata & Orientation Safety:**
  - Automatically applies EXIF orientation to pixel dimensions before resizing.
  - Strips EXIF metadata (GPS, camera info) by default while preserving ICC color profiles; if EXIF preservation is enabled, resets the `Orientation` tag to `1` to prevent double-rotation.
- **Safe Conflict Handling & Batch Feedback:**
  - Resolves naming conflicts sequentially before parallel execution (`rayon`), appending `_1`, `_2`, ... by default (with an optional overwrite toggle).
  - Split Two-Column Workbench UI (`700×465`) with an **Always on Top** pin, real-time progress, per-file size savings, error resilience per item, and one-click opening of output folders in Windows Explorer. *(Note: UI labels are currently in Brazilian Portuguese.)*

---

## Tech Stack

- **Desktop Shell & Backend:** Tauri `v2` (`>= 2.12.0`), Rust (`edition 2021`, MSRV `1.88`)
- **Image Processing:** `image`, `fast_image_resize`, `webp` (`libwebp-sys` statically linked), `oxipng` (MIT), `img-parts`, `rayon`
- **Frontend:** React `19`, TypeScript, Vite, Tailwind CSS `v4`, `lucide-react`

---

## Project Structure

```text
quick-image-converter/
├── index.html
├── package.json
├── vite.config.ts
├── src/
│   ├── App.tsx                       # Main Split Workbench layout & batch orchestration
│   ├── types/converter.ts            # Shared IPC contracts & settings types
│   ├── hooks/
│   │   ├── useTauriFileDrop.ts       # Native WebView drag-and-drop listener
│   │   └── usePersistentSettings.ts  # Startup restore + debounced auto-save
│   └── components/
│       ├── TitleBar.tsx              # Portable/System badge & Always-on-Top toggle
│       ├── ConfigSidebar.tsx         # Output format, quality, resize, destination & flags
│       ├── DropZone.tsx              # Idle / Drag-over / Converting drop surface
│       └── ResultsFeed.tsx           # Savings summary, per-file status & Explorer links
└── src-tauri/
    ├── Cargo.toml                    # Release profile: opt-level=3, LTO=fat, strip=true
    ├── tauri.conf.json               # appDirectoriesOverride="./app-data", bundle.active=false
    ├── .cargo/config.toml            # Passes /std:c11 to MSVC for libdeflate-sys
    ├── capabilities/default.json     # Least-privilege Tauri permissions
    └── src/
        ├── lib.rs                    # Write-probe portable fallback & Tauri Builder setup
        ├── settings.rs               # Atomic settings.json load/save & sanitization
        ├── path_planner.rs           # Safe folder walk & pre-rayon conflict resolution
        ├── image_pipeline.rs         # Decode, EXIF orientation, SIMD resize & encoders
        └── commands.rs               # Tauri commands & streaming progress Channel
```

---

## Development & Building (Windows)

### Prerequisites

- **Node.js** and **npm**
- **Rust** (`>= 1.88`) with the `x86_64-pc-windows-msvc` target
- **Visual Studio Build Tools** (Desktop development with C++: `cl.exe`, `link.exe`, and Windows 10/11 SDK)
  - *Note:* `src-tauri/.cargo/config.toml` sets `CFLAGS_x86_64_pc_windows_msvc = "/std:c11"` so `libdeflate-sys` compiles cleanly on recent MSVC toolchains.
- **Microsoft Edge WebView2 Runtime** (pre-installed on Windows 11 and most Windows 10 systems)

### Commands

```powershell
# 1. Install frontend dependencies and Tauri CLI
npm install

# 2. Run in development mode (Vite HMR + Tauri window)
npm run tauri dev

# 3. Run Rust unit tests (settings, path planner, and image pipeline)
Push-Location src-tauri; cargo test; Pop-Location

# 4. Type-check and build the frontend
npm run build

# 5. Build the standalone portable executable (no installer bundle)
npm run tauri build -- --no-bundle
```

After step 5 completes, the portable binary is output at:

```text
src-tauri/target/release/quick-image-converter.exe
```

You can copy `quick-image-converter.exe` anywhere and run it directly. On first launch in a writable directory, it creates an `app-data/` folder beside itself to keep settings and WebView2 state self-contained.
