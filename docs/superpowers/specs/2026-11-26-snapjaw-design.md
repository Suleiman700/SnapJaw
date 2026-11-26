# SnapJaw — Design Spec

- **Date:** 2026-11-26
- **Status:** Approved in brainstorming, pending written-spec review
- **License:** MIT, published free on GitHub. No paid tiers, no licensing code.

## 1. Goal

A free, open-source, cross-platform screenshot tool for macOS, Windows and Linux, with a feature set comparable to commercial macOS screenshot tools: region/window/screen capture, multi-area capture, annotation, OCR, pinning, color picker, ruler, scrolling capture, and searchable history.

SnapJaw has its own name, UI, icons and code. Other products are used only as a feature reference. No third-party code, assets or UI are copied.

### Platforms

| OS | Minimum | Tested by owner | Notes |
|---|---|---|---|
| macOS | 14 Sonoma | Yes | Needs Screen Recording permission; Accessibility for scrolling capture |
| Windows | 10 (1809+) | Yes | No special permissions |
| Linux | X11 full; Wayland best-effort | No (CI only) | On Wayland, capture and global hotkeys go through xdg-desktop-portal and may be limited. Documented as "community-tested". |

### Out of scope

Cloud upload, accounts, telemetry, screen video recording, auto-update, App Store distribution.

## 2. Capture flow

1. **Trigger:** global hotkey, tray menu, or CLI (`snapjaw capture <mode>`).
2. **Delay:** per-hotkey delay of 0, 3, 5 or 10 s. Default 0.
3. **Freeze ("paused desktop"):** on by default. Can be toggled globally and overridden per hotkey.
   - SnapJaw grabs every monitor at that instant.
   - It covers each monitor edge-to-edge with that monitor's frozen frame in a borderless, always-on-top, fullscreen overlay. There is no chrome, shadow or Dock/taskbar shift, so it appears as the desktop paused, not as a floating image.
   - Other apps keep running underneath; this is a visual freeze only. Process suspension is explicitly rejected because of the risk of hangs and data loss.
   - **Optional "Also pause media"** (default off): sends the system play/pause media key when capture starts and again when it ends.
4. **Select:** behavior depends on the hotkey's mode.

| Mode | Behavior |
|---|---|
| Region | Drag to select. Magnifier loupe plus pixel coordinates and size. Esc cancels. |
| Active window | Hover highlights windows; click to choose. Enter takes the window under the cursor. |
| Active screen | Captures the monitor under the cursor immediately. An optional "confirm" setting requires a click first. |
| All screens | All monitors composed into one image in their real layout. |
| OCR / Color picker / Ruler | Frozen overlay with that tool active (phase 2). |
| Scrolling | No freeze (needs a live screen); phase 3. |

5. **Multi-capture** (Settings toggle, default off):
   - Every drag adds an area (no modifier needed; owner decision 2026-11-26). Clicking an existing area removes it. Enter captures, Esc cancels.
   - **Layout:**
     - *Keep positions* (default): output is the bounding box of all areas, and gaps are filled black, transparent or white per Settings.
     - *Stack*: areas are packed vertically or in a grid, with no gaps beyond a configurable padding.
6. **After capture:** per-hotkey action, with a global default.
   - **Open editor** (default).
   - **Instant:** clipboard and/or save to file, plus a toast notification.
   - **Copy + thumbnail preview:** clicking the thumbnail opens the editor.
   - **Pin.**

With freeze off, region and window modes use a transparent overlay over the live screen.

## 3. Architecture

```
snapjaw/
├─ crates/
│  ├─ snapjaw-core/      # pure Rust, no UI dependencies, unit-tested
│  │  ├─ capture/        # monitor/window grab (xcap) behind a Capturer trait
│  │  ├─ compose/        # crop, multi-area layout, gap fill, annotation rasterising
│  │  ├─ ocr/            # OcrEngine trait: macOS Vision, Windows.Media.Ocr, Linux tesseract CLI
│  │  ├─ history/        # SQLite index + image files, search, purge
│  │  ├─ settings/       # typed settings + hotkey bindings, JSON, versioned migrations
│  │  └─ media/          # play/pause media key
│  └─ snapjaw-cli/       # CLI; forwards commands to the running app (single-instance IPC)
├─ app/                  # Tauri 2 shell
│  └─ hotkeys, tray, window manager, clipboard, notifications, autostart, IPC commands
└─ ui/                   # TypeScript + Svelte + Vite
   └─ overlay/ editor/ history/ settings/ pin/
```

### Unit boundaries

- **`snapjaw-core` knows nothing about Tauri.** Each submodule exposes a small, documented API and can be tested in isolation.
- **`app` is glue:**
  - Translates hotkey, tray and CLI events into core calls.
  - Manages windows.
  - Exposes IPC commands to the UI.
- **Capture pixels come from Rust.** The UI sends selection rectangles; Rust crops and composes the capture from the original full-resolution frames, so HiDPI is preserved.
- **Annotations are flattened by the editor.** The editor renders annotations onto an offscreen canvas at the capture's native pixel size and returns a PNG for output. Rust does not render text or shapes, so no font library is needed. The vector annotation document is still stored separately for re-editing.

### Fast freeze

- One overlay window per monitor is pre-created hidden at startup. On trigger the app only grabs frames and shows the windows. Overlays are rebuilt when the monitor configuration changes.
- Frozen frames are kept in memory and served to the webview through a custom URI scheme (`snapjaw://frame/<capture-id>/<monitor-id>`). Frames do not go through JSON IPC and are not written to temporary files.
- **Target:** hotkey to frozen overlay visible in under 150 ms on a typical two-monitor setup.

### Data model

- **Capture:** `id`, `created_at`, `mode`, `source_rects[]`, `image_path`, `thumb_path`, `annotations` (vector JSON document, re-editable), `notes`, `ocr_text`, `starred`, `size_bytes`.
- **Save folder (owner decision 2026-11-26):**
  - First-run setup asks which folder saved screenshots go to. The user may skip it.
  - While no folder is chosen (`save_folder = None`), a capture that saves to a file shows a folder picker. The picked folder becomes the save folder, so later captures save there without asking (owner decision 2026-11-26). Cancelling the picker skips the file save, but the clipboard copy and history entry still happen, and the next capture asks again.
  - The folder can be changed any time in Settings → Output. Save As always asks.
- **History storage:**
  - Location is separately choosable in Settings → History (owner decision 2026-11-26). Default (`location = None`) is the OS app-data directory.
  - When the location changes, SnapJaw asks "Move existing history" or "Start fresh here". A move copies everything first and removes the old copy only after the copy is verified.
  - Any folder can be picked, and history is stored directly in it. SnapJaw never changes permissions on a folder the user picked. It restricts only the default app-data root it creates itself, plus the month folders it creates.
  - Images: `<history root>/<MM-YYYY>/<name>.png`, e.g. `11-2026/chrome_261126143005_482913.png` (owner decision 2026-11-26). See the filename pattern under Output settings.
  - Index: `history.db` (SQLite with FTS5 over `ocr_text` and `notes`).
  - The directory is created with user-only permissions (0700 on Unix; on Windows it inherits the per-user AppData ACL).
- **Settings:** `settings.json` with a `version` field and forward migrations.

### Privacy

- No network access, telemetry or cloud features.
- Logs never contain screenshot content or OCR text.
- History can be disabled entirely.

## 4. Editor and windows

### Editor / preview window

- **Tools:**
  - select/move, arrow, line, rectangle, ellipse, freehand pen, highlighter
  - text, numbered step badges, blur/pixelate, spotlight, crop, color picker
- **Style bar:** color, stroke width, font size, fill toggle.
- **Side panel:**
  - **Notes:** free text, saved and searchable.
  - **OCR:** whole image or a selected sub-area; editable result; Copy button.
- **Actions:** Copy (Cmd/Ctrl+C), Save (Cmd/Ctrl+S), Save As, Pin, Open folder, Delete.
- **Behavior:**
  - Unlimited undo/redo.
  - Zoom and pan.
  - Closing auto-saves annotations to the history item.
- **Rendering:** plain Canvas 2D with SnapJaw's own shape model. No drawing library.

### Pin window

- Borderless, always on top.
- Drag to move, scroll to resize, opacity slider.
- Double-click opens the editor; Esc closes.

### History window

- Thumbnail grid, newest first.
- Full-text search over OCR text and notes, plus a date filter.
- Filters by mode and by starred.
- Per item: open, copy, pin, star, delete. Multi-select delete.
- Storage usage indicator.

### Settings (tabs)

1. **General:** launch at login, tray icon, theme (system/light/dark), language. English only at launch; strings are externalised and layouts are RTL-ready.
2. **Capture:**
   - Freeze default (on), also pause media (off), multi-capture (off).
   - Gap fill (black/transparent/white), layout (keep positions/stack).
   - Show cursor, magnifier zoom.
3. **Hotkeys:**
   - One row per action: region, active window, active screen, all screens, scrolling, OCR, color picker, ruler, pin last capture, open last capture, open history.
   - Columns: key combo, mode, delay, freeze override, after-capture action.
   - Conflict and "in use by another app" flags, plus reset to defaults.
4. **Output:**
   - Default after-capture action, copy to clipboard toggle.
   - Save folder (folder picker; empty = ask on every save), filename pattern.
     - The pattern is free text with placeholders (owner decision 2026-11-26).
     - Tokens:
       - `{app}`, `{stamp}` (ddmmyyhhmmss), `{rand}` (6 random digits)
       - `{day}`, `{month}`, `{year}`, `{hour}`, `{minute}`, `{second}`
       - `{date}` (YYYY-MM-DD), `{time}` (HH.MM.SS), `{mode}`, `{n}`
     - Unknown `{...}` stays as literal text.
     - Default `{app}_{stamp}_{rand}`, e.g. `chrome_261126143005_482913.png` (owner decision 2026-11-26).
     - `{app}` is the captured window's app for window captures, otherwise the frontmost app when the capture started. It is lowercased, with `.exe`/`.app` stripped and other characters replaced by `-`. If unknown, it is `screen`.
     - History files use the same name: `<history root>/<MM-YYYY>/<name>.png` and `<name>.thumb.png`.
   - Format, with its own compression setting (owner decision 2026-11-26):
     - PNG (lossless): compression level 1–9, default 6.
     - JPG: quality 1–100, default 85.
     - WebP (lossless).
     - PNG is the default format.
   - Resolution: Native (sharpest; uses the highest density of the screens a selection touches) or Standard 1× (desktop units; smaller files). Default Native.
5. **History:** enable/disable, location (folder picker; default = private app-data folder), auto-delete after N days (default 30), max size in MB (default 2048). Starred items are never auto-deleted. "Clear all" requires confirmation; the confirm dialog has an "also delete starred" checkbox (off by default).
6. **Permissions (macOS):** Screen Recording and Accessibility status, with buttons that open System Settings.

## 5. Error handling

| Situation | Behavior |
|---|---|
| macOS permission missing | Guided dialog with a button to open System Settings. Re-checks when the app is focused again. Capture is blocked with an explanation, not a crash. |
| Hotkey registration fails | Hotkeys row turns red with "in use". The other hotkeys still work. |
| Capture fails | Toast with the reason, and the error is logged. The overlay closes cleanly. |
| OCR unavailable or fails | Toast. On Linux it reads "install tesseract". The editor keeps working. |
| History write fails | Output still goes to the clipboard and/or file, plus a warning toast. |
| Settings file corrupt | Backed up to `settings.json.bak`; defaults are loaded and a toast is shown. |

Logs are a local rotating file of 5 × 1 MB, which can be opened from Settings.

## 6. Testing

- **Rust core unit tests:**
  - multi-area layout and gap fill (checked against golden reference images)
  - HiDPI crop scaling, filename pattern expansion, settings migrations
  - history search and purge rules (age, size, starred exemption)
- **UI unit tests (Vitest):** annotation shape model, hit-testing, undo/redo.
- **CI (GitHub Actions):** build and test on macOS, Windows and Linux for every push and PR.
- **Manual release checklist (macOS + Windows):**
  - each hotkey mode, multi-monitor with mixed DPI, freeze on/off, multi-capture
  - editor tools, history search/purge, pin
  - phase 2/3 features once they ship

## 7. Packaging and distribution

Builds are published free on GitHub Releases, produced by CI. They are unsigned (no paid certificates); the README explains first-launch steps.

- **macOS:** universal `.dmg` (arm64 + x86_64). First launch: right-click → Open.
- **Windows:** NSIS `.exe` installer. SmartScreen: "More info → Run anyway".
- **Linux:** `.AppImage` and `.deb`.

## 8. Phases

Each phase gets its own implementation plan. Phase 1 is split into three plans: **1a** core library (`snapjaw-core` + CI), **1b** app shell (Tauri, tray, hotkeys, overlay, output), **1c** UI (editor, history, settings windows).

1. **Core:**
   - Tauri shell, tray, settings, hotkeys, single instance, CLI
   - freeze overlay; region, window, screen and all-screens capture; multi-capture
   - editor with all annotation tools; clipboard/file output; history with search and purge
2. **Tools:** OCR (three backends), pin windows, color picker, ruler, also pause media.
3. **Scrolling capture:**
   - Simulated scrolling (`enigo`) while grabbing frames from a live region.
   - Frames are stitched by matching their overlapping rows. Fixed headers/footers are detected and kept only once.
   - Requires Accessibility permission on macOS.

## 9. Approved dependencies

Approved by the owner on 2026-11-26. Adding anything else requires new approval.

| Area | Package | License |
|---|---|---|
| App shell | `tauri` 2, `tauri-plugin-global-shortcut`, `tauri-plugin-clipboard-manager`, `tauri-plugin-autostart`, `tauri-plugin-notification`, `tauri-plugin-single-instance` | MIT/Apache-2.0 |
| Capture | `xcap` | Apache-2.0 |
| Images | `image` (features png, jpeg, webp → `image-webp`, approved 2026-11-26) | MIT/Apache-2.0 |
| Storage | `rusqlite` (bundled SQLite) | MIT (SQLite: public domain) |
| Basics | `serde`, `serde_json`, `thiserror`, `tracing` | MIT/Apache-2.0 |
| macOS OCR | `objc2`, `objc2-vision` | MIT |
| Windows OCR | `windows` | MIT/Apache-2.0 |
| Linux OCR | `tesseract` CLI (user-installed, not bundled) | Apache-2.0 |
| Scrolling (phase 3) | `enigo` | MIT |
| UI | `svelte`, `vite`, `typescript`, `@tauri-apps/api`, `vitest` | MIT / Apache-2.0 |
| Dates | `chrono` (approved 2026-11-26) | MIT/Apache-2.0 |
| Tests only | `tempfile` (approved 2026-11-26) | MIT/Apache-2.0 |
| Linux media pause | `playerctl` CLI (user-installed, not bundled; approved 2026-11-26) | LGPL-3.0 |
| Dialogs | `tauri-plugin-dialog` (approved 2026-11-26) | MIT/Apache-2.0 |
| Logging | `tracing-subscriber` (approved 2026-11-26) | MIT |
| Build/UI tooling | `@tauri-apps/cli`, `@sveltejs/vite-plugin-svelte`, JS bindings of approved Tauri plugins (approved 2026-11-26) | MIT/Apache-2.0 |
| macOS frameworks | `objc2-core-graphics`, `objc2-app-kit`, `objc2-vision` and other `objc2-*` framework crates (approved 2026-11-26) | MIT/Apache-2.0 |

Transitive dependencies of these packages are accepted as part of the approval. Each new package's license and maintenance status are checked when it is added.
