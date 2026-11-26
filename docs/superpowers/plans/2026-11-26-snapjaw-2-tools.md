# SnapJaw 2 — Tools Implementation Plan (OCR, pin, colour picker, ruler, pause media)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Spec §8 phase 2. Text recognition (macOS Vision, Windows.Media.Ocr, Linux `tesseract` CLI) in the editor's OCR panel (whole image or the crop, text stored in history for search) and as an overlay mode (select an area → text on the clipboard + toast). Pin windows (borderless, always on top; drag, scroll to resize, opacity slider, double-click opens the editor, Esc closes) from the after-capture "Pin" action, the editor's Pin button and the "Pin last capture" hotkey. Colour-picker overlay mode (loupe, click copies HEX, Shift+click RGB) and ruler overlay mode (drag to measure in pixels, plus points on macOS). "Also pause media" (default off). The settings rows that said "coming in a later version" for these features become live.

**Architecture:** `snapjaw-core` gains three UI-free modules: `ocr` (an `OcrEngine` trait with one backend per platform plus pure helpers for areas, reading order and output clean-up), `color` (picked colour → clipboard text) and `media` (a `MediaControl` trait: Windows media sessions, Linux `playerctl`, macOS play/pause key). The app keeps them as managed state and runs them on worker threads. The three tools reuse the existing frozen overlay: `OverlayMode` gets `ocr`, `color_picker` and `ruler`; OCR finishes through the existing `overlay_finish` path, the colour picker has one new command, the ruler is UI-only. Pins are docs (`docs.rs`) shown in `pin-<id>` windows through the existing `snapjaw://doc/<id>/image` scheme.

**Tech Stack:** as 1c (Tauri 2.12 + approved plugins, Svelte 5 runes, TypeScript, vitest). New crates, all on the approved list (spec §9): `objc2`, `objc2-foundation`, `objc2-vision`, more `objc2-core-graphics`/`objc2-core-foundation` features and `objc2-app-kit` in core (macOS); `windows` 0.62 in core (Windows; already in `Cargo.lock` through Tauri).

**Spec:** `docs/superpowers/specs/2026-11-26-snapjaw-design.md` §2, §3, §4, §5, §8 · **Before this:** 1a, 1b, 1c (all landed on `feat/app-shell`; History window deferred, see `docs/superpowers/followups/1c-ui-followups.md`) · **After this:** phase 3 (scrolling capture).

## Global Constraints

- **Toolchain:** rustc ≥ 1.90. Run every cargo command as `PATH="$HOME/.cargo/bin:$PATH" cargo …` (the owner's default `PATH` resolves an older Homebrew rustc). Below, `cargo` always means that form.
- **Build order:** `pnpm build` before any workspace cargo command (the Tauri crate embeds `ui/dist`). Keep `svelte({ configFile })` in `vite.config.ts`.
- **Dependencies:** only those approved on 2026-11-26 (spec §9): Rust `tauri` 2 + `tauri-build`, the plugins global-shortcut, clipboard-manager, autostart, notification, single-instance, dialog; `xcap`, `image` (png/jpeg/webp), `rusqlite` (bundled), `serde`/`serde_json`, `thiserror`, `tracing`, `tracing-subscriber`, `chrono`, `objc2` + `objc2-*` framework crates, `windows`, `tempfile` (dev), `enigo` (phase 3). External programs: `tesseract` (user-installed, approved); `playerctl` only once the owner approves it (see "Approval needed"). JS: `svelte` 5, `vite`, `typescript`, `@sveltejs/vite-plugin-svelte`, `@tauri-apps/api` 2, `@tauri-apps/cli` 2, JS bindings of approved plugins, `vitest`. Anything else: stop and ask. No `svelte-check`: logic lives in `.ts` modules checked by `pnpm check` (tsc) and tested by vitest; `.svelte` files stay thin.
- **Privacy:** no network. Logs never contain pixels, **OCR text**, notes, annotation JSON, app names, window titles, player names, file names or paths. Log counts, sizes, durations, error kinds. Picked colours may be logged. Toasts never show recognised text (only its length). `TextLine` and `Paused` have redacting `Debug` impls; never `{:?}` a `CaptureRecord`, `Doc` or `Relocation`. Error strings sent to the UI carry no paths and no recognised text.
- **Threads:** OCR, media control and image decoding run off the UI and IPC threads (`work::blocking`, or the capture worker thread). IPC commands that create or destroy windows are `async` (a sync command that creates a window deadlocks on Windows).
- **IPC least privilege:** every new `#[tauri::command]` is added to `app/src/command_list.rs` and to `generate_handler!` in `app/src/lib.rs`, and granted (`allow-<name-with-dashes>`) only in the capability files of the windows that call it; a new window gets its own capability file listed in `app/src/acl_tests.rs`. The ACL tests enforce all three.
- **CSP:** unchanged (`default-src 'self'; img-src 'self' data: snapjaw: http://snapjaw.localhost; connect-src ipc: http://ipc.localhost snapjaw: http://snapjaw.localhost; style-src 'self' 'unsafe-inline'`). Images that end on a canvas are fetched (`lib/images.ts`), never drawn from `<img>`.
- **UI text:** English, from `ui/src/lib/i18n/*.en.ts` via `t(key)`. CSS uses logical properties only (the guard test in `ui/src/lib/logical-css.test.ts` checks every window folder). Canvas pixel coordinates are not text.
- **Save folder rule (owner decision):** a folder picked during a save becomes the save folder (`flow::remember_folder`). Nothing in this plan saves files, but keep the rule if you touch saving.
- **OWNER RUN:** steps marked **OWNER RUN** need a live desktop. Implementers never launch the app (`pnpm tauri dev`, `scripts/dev-bundle.sh`, the built binary without `--help`, `--ignored` live tests that need a screen). Stop there, hand the exact command and checklist to the controller, continue with the owner's result. On macOS the owner builds and starts the signed test app with `scripts/dev-bundle.sh --open` (stable "SnapJaw Local Dev" signature, so Screen Recording and Accessibility permissions survive rebuilds); implementers never write to `target/debug/bundle`.
- **Before every commit:** `pnpm check && pnpm test && pnpm build`, then `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.
- **Commits:** conventional commits ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never push. Never skip hooks.

## Starting point

Branch `feat/app-shell` at `57b9809` (1a, 1b, 1c landed). This plan relies on these items exactly as they are on the branch (if one differs when you start, stop and report):

- `crates/snapjaw-core`: `error::Error` (last variant `Relocate(&'static str)`), `history::HistoryStore::set_ocr_text(&self, id, &str)` (FTS-indexed), `output::{encode, thumbnail, EncodeOptions}`, `geometry::Rect` (`x, y: i32`, `width, height: u32`, `intersect`), `hotkeys::HotkeyAction` (incl. `Ocr`, `ColorPicker`, `Ruler`, `PinLast`, `is_capture`), `settings::CaptureSettings` (incl. `pause_media: bool`), `Settings::effective_freeze`.
- `app/src`: `flow.rs` (`trigger`, `start`, `show_overlays`, `finish`, `cancel`, `end`, `fail`, `deliver_capture`, `toast`, `ask_folder`, `remember_folder`), `session.rs` (`OverlayMode { Region, Window, Screen }`, `Composed { image, mode, app }`, `OverlayInit`), `state.rs` (`Delivered { image, history_id, file_stem }`, `AfterCaptureHandlers { editor, preview, pin }`), `dispatch.rs` (`route` falls back to Instant when `handlers.pin` is `None`), `editor.rs` (`doc_id_of`, `show`, `open_history_item`, private `store_in_history`), `docs.rs`, `media.rs` (`doc_path`, `url`), `ocr.rs` (placeholders `ocr_status` → `{available:false}`, `ocr_recognize` → error), `registration.rs` (`implemented`), `actions.rs`, `tray.rs`, `cli.rs`, `overlay.rs` (`place`, `hide_all`), `clip.rs` (`png_body`), `output_files.rs` (`decode_png`), `work.rs` (`blocking`), `coords.rs` (`Units`), `command_list.rs`, `acl_tests.rs`.
- `ui/src`: `overlay/{Overlay.svelte,api.ts,types.ts,selection.ts,coords.ts,loupe.ts}` (multi-capture: every drag adds an area), `editor/{Editor.svelte,Toolbar.svelte,SidePanel.svelte,api.ts}` (Pin button disabled; OCR panel calls `ocrStatus()` and `ocrRecognize(doc.crop)`), `settings/{Capture.svelte,Hotkeys.svelte,hotkeys.ts}`, `lib/{page.ts,images.ts,Icon.svelte,settings-types.ts}`, `lib/i18n/*`.

## Platform support and limitations

| Feature | macOS | Windows | Linux |
|---|---|---|---|
| OCR | Vision `VNRecognizeTextRequest` (accurate, language correction, automatic language). Verified while writing this plan: reads the test fixture in ~0.4–0.9 s. | `Windows.Media.Ocr` with the user-profile languages. Needs a Windows language with the OCR feature, else a clear "add a language" message. Images over `OcrEngine::MaxImageDimension` (usually 2600 px) are scaled down, so tiny text in huge captures can be missed. **Compile-unverified** (no Windows target on the planning machine; `windows-future` does not build on macOS). | `tesseract` CLI if installed (stdin → stdout, nothing on disk), else "install tesseract" message. Verified on macOS with tesseract 5.5.1. |
| Pin, colour picker, ruler | yes | yes | yes (X11; Wayland best-effort like the rest of SnapJaw) |
| Ruler units | physical px and points | physical px | physical px |
| Also pause media | Presses the system play/pause key (public AppKit `NSEvent` + Quartz `CGEventPost`). Needs Accessibility permission. No public API says what is playing (MediaRemote is private), so **if nothing is playing it may start playback** — stated next to the setting. Compiled and type-checked; the live key press is an OWNER RUN. | System media sessions (`Windows.Media.Control`): pauses only sessions that are playing and resumes only those. **Compile-unverified.** | MPRIS through `playerctl` (pauses only players that are playing). **Needs owner approval of `playerctl`**; without it, use the alternative in Task 2 (disabled on Linux with a message). |

## File structure

```
crates/snapjaw-core/Cargo.toml                 # objc2-vision etc. (macOS), windows (Windows)   (T1, T2)
crates/snapjaw-core/src/error.rs               # + OcrUnavailable, Ocr, MediaUnavailable, Media  (T1, T2)
crates/snapjaw-core/src/ocr/mod.rs             # OcrEngine, Availability, pixel_area, crop_area,
                                               # reading_order, clean_text, platform_engine      (T1)
crates/snapjaw-core/src/ocr/tesseract.rs       # tesseract CLI backend (Linux; compiled everywhere) (T1)
crates/snapjaw-core/src/ocr/macos.rs           # Vision backend                                   (T1)
crates/snapjaw-core/src/ocr/winrt.rs           # Windows.Media.Ocr backend                        (T1)
crates/snapjaw-core/tests/live_ocr.rs          # ignored live test with a rendered bitmap font    (T1)
crates/snapjaw-core/src/color.rs               # Rgb, ColorFormat                                 (T2)
crates/snapjaw-core/src/media/{mod,playerctl,macos,winrt}.rs  # MediaControl backends             (T2)
crates/snapjaw-core/src/{hotkeys,settings,lib}.rs  # is_tool, tools always freeze, color_format   (T2)
app/src/ocr.rs                                 # engine state, ocr_status, ocr_recognize,
                                               # copy_text_of (OCR overlay mode)                  (T3)
app/src/{session,flow,commands,registration,tray,cli}.rs  # tool overlay modes, pick colour      (T4)
app/capabilities/overlay.json                  # + allow-overlay-pick-color                       (T4)
ui/src/overlay/{tools.ts,tools.test.ts,Overlay.svelte,api.ts,types.ts}                            (T5)
ui/src/lib/i18n/overlay.en.ts                                                                     (T5)
app/src/pin.rs, app/capabilities/pin.json      # pin windows + commands, editor_pin               (T6)
app/src/{state,session,flow,actions,tray,registration,lib}.rs  # source rect, PinLast             (T6)
ui/pin.html, ui/src/pin/{main.ts,api.ts,gesture.ts,gesture.test.ts,Pin.svelte}                    (T7)
ui/src/lib/i18n/pin.en.ts, ui/src/editor/{Toolbar.svelte,Editor.svelte,api.ts}, vite.config.ts    (T7)
app/src/pause_media.rs, app/src/{flow,lib}.rs  # pause on overlay open, resume on end             (T8)
ui/src/settings/{Capture.svelte,Hotkeys.svelte,hotkeys.ts,...}, ui/src/lib/settings-types.ts       (T8)
docs/superpowers/followups/2-tools-followups.md                                                   (T9)
```

---

### Task 1: Core OCR — engine trait, helpers, tesseract, Vision and Windows backends

**Files:**
- Modify: `crates/snapjaw-core/Cargo.toml`, `crates/snapjaw-core/src/error.rs`, `crates/snapjaw-core/src/lib.rs`
- Create: `crates/snapjaw-core/src/ocr/mod.rs`, `crates/snapjaw-core/src/ocr/tesseract.rs`, `crates/snapjaw-core/src/ocr/macos.rs`, `crates/snapjaw-core/src/ocr/winrt.rs`, `crates/snapjaw-core/tests/live_ocr.rs`

**Interfaces:**
- Produces (`snapjaw_core::ocr`):
  - `enum Availability { Ready, Missing(&'static str) }` — the text says what to do ("install tesseract", "add a language").
  - `trait OcrEngine: Send + Sync { fn availability(&self) -> Availability; fn recognize(&self, image: &RgbaImage) -> Result<String>; }` — synchronous; lines in reading order joined by `\n`; no text → `""`.
  - `fn platform_engine() -> Box<dyn OcrEngine>` — Vision on macOS, Windows.Media.Ocr on Windows, `TesseractEngine` elsewhere.
  - `fn pixel_area(x, y, width, height: f64, image_width, image_height: u32) -> Option<Rect>` (rounds outwards, clamps; `None` when empty or non-finite), `fn crop_area(&RgbaImage, Option<Rect>) -> Result<RgbaImage>` (`Error::EmptySelection` when outside).
  - `struct TextLine { x, y, width, height: f64, text: String }` (Debug hides the text), `fn reading_order(Vec<TextLine>) -> String`, `fn clean_text(&str) -> String`.
  - `ocr::tesseract::{TesseractEngine, INSTALL_HINT, find_program, prepare}`.
- Produces (`snapjaw_core::Error`): `OcrUnavailable(&'static str)` (display = the hint), `Ocr(String)` (engine failure; never carries recognised text).
- Consumed by: Task 3 (app OCR).

- [ ] **Step 1: Dependencies and error variants**

In `crates/snapjaw-core/Cargo.toml`, replace the whole `[target.'cfg(target_os = "macos")'.dependencies]` section with the block below and add the Windows section after it:
```toml
[target.'cfg(target_os = "macos")'.dependencies]
objc2 = "0.6"
objc2-core-foundation = { version = "0.3.2", default-features = false, features = ["std", "CFArray", "CFCGTypes", "CFData", "CFDictionary", "CFNumber", "CFString"] }
objc2-core-graphics = { version = "0.3.2", default-features = false, features = ["std", "CGColorSpace", "CGDataProvider", "CGGeometry", "CGImage", "CGWindow"] }
objc2-foundation = { version = "0.3.2", default-features = false, features = ["std", "NSArray", "NSDictionary", "NSError", "NSString"] }
objc2-vision = { version = "0.3.2", default-features = false, features = ["std", "objc2-core-foundation", "objc2-core-graphics", "VNObservation", "VNRecognizeTextRequest", "VNRequest", "VNRequestHandler", "VNTypes"] }

[target.'cfg(windows)'.dependencies]
windows = { version = "0.62", features = ["Foundation", "Foundation_Collections", "Graphics_Imaging", "Media_Ocr", "Storage_Streams"] }
```
(`objc2-vision` 0.3.2 is new in `Cargo.lock`; `windows` 0.62.2 is already there through Tauri. Both are on the approved list: check the license — MIT/Apache-2.0 — when cargo adds them.)

In `crates/snapjaw-core/src/error.rs`, add at the end of `enum Error`:
```rust
    /// The engine cannot run here; the text tells the user what to do.
    #[error("{0}")]
    OcrUnavailable(&'static str),
    /// Engine failure. Never carries recognised text.
    #[error("text recognition failed: {0}")]
    Ocr(String),
```

In `crates/snapjaw-core/src/lib.rs`, add `pub mod ocr;` between `pub mod mode;` and `pub mod output;`.

- [ ] **Step 2: The engine-independent module (tests included)**

Create `crates/snapjaw-core/src/ocr/mod.rs`:
```rust
//! Text recognition (spec §3 `ocr/`): one engine per platform behind
//! `OcrEngine` — macOS Vision, Windows.Media.Ocr, and the user-installed
//! `tesseract` CLI on Linux. Engines are synchronous; callers run them off the UI
//! thread. Recognised text is user content: never log it (log lengths and
//! durations only).

#[cfg(target_os = "macos")]
mod macos;
pub mod tesseract;
#[cfg(windows)]
mod winrt;

use crate::error::{Error, Result};
use crate::geometry::Rect;
use image::RgbaImage;
use image::imageops;

/// Whether an engine can run on this machine right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Ready,
    /// Not usable; the text tells the user what to do (no paths, no content).
    Missing(&'static str),
}

pub trait OcrEngine: Send + Sync {
    fn availability(&self) -> Availability;
    /// Recognise every line of text in `image`, in reading order, lines joined
    /// with `\n`. An image without text gives an empty string.
    fn recognize(&self, image: &RgbaImage) -> Result<String>;
}

/// The engine for this platform.
pub fn platform_engine() -> Box<dyn OcrEngine> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::VisionEngine)
    }
    #[cfg(windows)]
    {
        Box::new(winrt::WindowsEngine)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Box::new(tesseract::TesseractEngine::new())
    }
}

/// The part of a `image_width` × `image_height` image covered by a box in image
/// pixels (fractions allowed, any sign), rounded outwards and clamped. `None` when
/// nothing is left.
pub fn pixel_area(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    image_width: u32,
    image_height: u32,
) -> Option<Rect> {
    if ![x, y, width, height].iter().all(|v| v.is_finite()) {
        return None;
    }
    let (x0, x1) = (x.min(x + width), x.max(x + width));
    let (y0, y1) = (y.min(y + height), y.max(y + height));
    let left = x0.floor().clamp(0.0, f64::from(image_width)) as u32;
    let top = y0.floor().clamp(0.0, f64::from(image_height)) as u32;
    let right = x1.ceil().clamp(0.0, f64::from(image_width)) as u32;
    let bottom = y1.ceil().clamp(0.0, f64::from(image_height)) as u32;
    (right > left && bottom > top)
        .then(|| Rect::new(left as i32, top as i32, right - left, bottom - top))
}

/// `area` of `image` (image pixels), or the whole image for `None`.
pub fn crop_area(image: &RgbaImage, area: Option<Rect>) -> Result<RgbaImage> {
    let Some(area) = area else {
        return Ok(image.clone());
    };
    let full = Rect::new(0, 0, image.width(), image.height());
    let r = area.intersect(&full).ok_or(Error::EmptySelection)?;
    Ok(imageops::crop_imm(image, r.x as u32, r.y as u32, r.width, r.height).to_image())
}

/// One recognised line. Box in any unit with a top-left origin.
#[derive(Clone, PartialEq)]
pub struct TextLine {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub text: String,
}

// Recognised text is private: `Debug` shows the geometry only.
impl std::fmt::Debug for TextLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextLine")
            .field("x", &self.x)
            .field("y", &self.y)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("chars", &self.text.chars().count())
            .finish()
    }
}

/// Join lines top to bottom. Lines whose vertical centres lie within half a line
/// height of each other form one row (left to right, joined by a space).
pub fn reading_order(mut lines: Vec<TextLine>) -> String {
    lines.retain(|l| !l.text.trim().is_empty());
    lines.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut rows: Vec<Vec<TextLine>> = Vec::new();
    for line in lines {
        let centre = line.y + line.height / 2.0;
        let same_row = rows.last().is_some_and(|row| {
            let first = &row[0];
            let first_centre = first.y + first.height / 2.0;
            (centre - first_centre).abs() <= first.height.min(line.height) / 2.0
        });
        match rows.last_mut() {
            Some(row) if same_row => row.push(line),
            _ => rows.push(vec![line]),
        }
    }
    rows.into_iter()
        .map(|mut row| {
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            row.iter()
                .map(|l| l.text.trim())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Normalise engine output: `\n` line ends, no trailing spaces, no form feeds, no
/// leading or trailing blank lines.
pub fn clean_text(raw: &str) -> String {
    let lines: Vec<&str> = raw
        .split('\n')
        .map(|l| l.trim_end_matches(['\r', ' ', '\t', '\u{c}']))
        .collect();
    lines.join("\n").trim_matches('\n').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn line(x: f64, y: f64, text: &str) -> TextLine {
        TextLine {
            x,
            y,
            width: 50.0,
            height: 10.0,
            text: text.into(),
        }
    }

    #[test]
    fn reading_order_is_rows_then_columns() {
        let text = reading_order(vec![
            line(60.0, 31.0, "right"),
            line(0.0, 0.0, "Title"),
            line(0.0, 30.0, "left"),
            line(0.0, 60.0, "  last  "),
            line(0.0, 90.0, "   "),
        ]);
        assert_eq!(text, "Title\nleft right\nlast");
        assert_eq!(reading_order(Vec::new()), "");
    }

    #[test]
    fn text_line_debug_hides_the_text() {
        let dbg = format!("{:?}", line(0.0, 0.0, "secret invoice"));
        assert!(!dbg.contains("secret"));
        assert!(dbg.contains("chars: 14"));
    }

    #[test]
    fn clean_text_normalises_engine_output() {
        assert_eq!(clean_text("\nHello  \r\nWorld\t\n\n\u{c}"), "Hello\nWorld");
        assert_eq!(clean_text("a\n\nb"), "a\n\nb");
        assert_eq!(clean_text(" \n\u{c}"), "");
    }

    #[test]
    fn pixel_area_rounds_outwards_and_clamps() {
        assert_eq!(
            pixel_area(1.5, 2.2, 3.0, 4.0, 100, 100),
            Some(Rect::new(1, 2, 4, 5))
        );
        assert_eq!(
            pixel_area(90.0, 90.0, -10.0, -20.0, 100, 100),
            Some(Rect::new(80, 70, 10, 20))
        );
        assert_eq!(
            pixel_area(-5.0, -5.0, 500.0, 500.0, 40, 30),
            Some(Rect::new(0, 0, 40, 30))
        );
        assert_eq!(pixel_area(200.0, 0.0, 5.0, 5.0, 100, 100), None);
        assert_eq!(pixel_area(1.0, 1.0, 0.0, 5.0, 100, 100), None);
        assert_eq!(pixel_area(f64::NAN, 1.0, 5.0, 5.0, 100, 100), None);
    }

    #[test]
    fn crop_area_cuts_or_keeps_the_image() {
        let mut img = RgbaImage::from_pixel(10, 8, Rgba([0, 0, 0, 255]));
        img.put_pixel(3, 2, Rgba([255, 0, 0, 255]));
        assert_eq!(crop_area(&img, None).unwrap().dimensions(), (10, 8));
        let part = crop_area(&img, Some(Rect::new(3, 2, 4, 3))).unwrap();
        assert_eq!(part.dimensions(), (4, 3));
        assert_eq!(part.get_pixel(0, 0), &Rgba([255, 0, 0, 255]));
        let clipped = crop_area(&img, Some(Rect::new(8, 6, 10, 10))).unwrap();
        assert_eq!(clipped.dimensions(), (2, 2));
        assert!(matches!(
            crop_area(&img, Some(Rect::new(20, 20, 5, 5))),
            Err(Error::EmptySelection)
        ));
    }
}
```

- [ ] **Step 3: The tesseract backend (tests included)**

Create `crates/snapjaw-core/src/ocr/tesseract.rs`. It is compiled on every platform (so its tests run in CI everywhere) and selected by `platform_engine` on Linux only. The image goes in on stdin (`tesseract stdin stdout`), so no recognised content touches the disk; stderr is discarded because tesseract prints progress there.
```rust
//! The `tesseract` command-line program (spec §9: user-installed, not bundled).
//! The image goes in on stdin and the text comes back on stdout, so nothing is
//! written to disk. Selected on Linux; compiled everywhere so it can be tested.

use super::{Availability, OcrEngine, clean_text};
use crate::error::{Error, Result};
use crate::output::{EncodeOptions, encode};
use image::RgbaImage;
use image::imageops::{self, FilterType};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const INSTALL_HINT: &str = "Text recognition needs Tesseract. Install it with your package manager (for example: sudo apt install tesseract-ocr), then try again.";

/// Tesseract reads screen-sized text better at twice the size.
const UPSCALE_BELOW: u32 = 2000;

/// Folders searched after `PATH` (desktop launchers often start apps with a short `PATH`).
const EXTRA_DIRS: [&str; 4] = [
    "/usr/bin",
    "/usr/local/bin",
    "/opt/homebrew/bin",
    "/snap/bin",
];

pub struct TesseractEngine {
    program: PathBuf,
}

impl TesseractEngine {
    /// Finds `tesseract` on `PATH` or in the usual folders.
    pub fn new() -> Self {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let dirs: Vec<PathBuf> = std::env::split_paths(&path)
            .chain(EXTRA_DIRS.iter().map(PathBuf::from))
            .collect();
        Self {
            program: find_program(&dirs).unwrap_or_else(|| PathBuf::from("tesseract")),
        }
    }

    pub fn with_program(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }
}

impl Default for TesseractEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// The first `tesseract` executable in `dirs`.
pub fn find_program(dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter()
        .map(|d| d.join(program_name()))
        .find(|p| p.is_file())
}

fn program_name() -> &'static str {
    if cfg!(windows) {
        "tesseract.exe"
    } else {
        "tesseract"
    }
}

/// The image tesseract reads: doubled when it is small.
pub fn prepare(image: &RgbaImage) -> RgbaImage {
    let (w, h) = image.dimensions();
    if w.max(h) >= UPSCALE_BELOW {
        return image.clone();
    }
    imageops::resize(image, w * 2, h * 2, FilterType::Triangle)
}

fn run(program: &Path, png: Vec<u8>) -> Result<Vec<u8>> {
    let mut child = Command::new(program)
        .args(["stdin", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied => {
                Error::OcrUnavailable(INSTALL_HINT)
            }
            _ => Error::Io(e),
        })?;
    let mut stdin = child.stdin.take().ok_or(Error::Ocr("no stdin".into()))?;
    // Write from another thread so a full stdout pipe cannot deadlock us.
    let writer = std::thread::spawn(move || stdin.write_all(&png));
    let output = child.wait_with_output()?;
    let _ = writer.join();
    if !output.status.success() {
        return Err(Error::Ocr(format!(
            "tesseract exited with {}",
            output.status
        )));
    }
    Ok(output.stdout)
}

impl OcrEngine for TesseractEngine {
    fn availability(&self) -> Availability {
        let ok = Command::new(&self.program)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            Availability::Ready
        } else {
            Availability::Missing(INSTALL_HINT)
        }
    }

    fn recognize(&self, image: &RgbaImage) -> Result<String> {
        let fast = EncodeOptions {
            png_level: 1,
            ..EncodeOptions::default()
        };
        let png = encode(&prepare(image), &fast)?;
        let stdout = run(&self.program, png)?;
        Ok(clean_text(&String::from_utf8_lossy(&stdout)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn missing_program_is_unavailable_with_the_install_hint() {
        let engine = TesseractEngine::with_program("/nonexistent/snapjaw-no-tesseract");
        assert_eq!(engine.availability(), Availability::Missing(INSTALL_HINT));
        let img = RgbaImage::from_pixel(4, 4, Rgba([255, 255, 255, 255]));
        assert!(matches!(
            engine.recognize(&img),
            Err(Error::OcrUnavailable(INSTALL_HINT))
        ));
    }

    #[test]
    fn find_program_looks_in_the_given_folders() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(find_program(&[dir.path().to_path_buf()]), None);
        let exe = dir.path().join(program_name());
        std::fs::write(&exe, b"").unwrap();
        assert_eq!(
            find_program(&[PathBuf::from("/nonexistent"), dir.path().to_path_buf()]),
            Some(exe)
        );
    }

    #[test]
    fn small_images_are_doubled() {
        let small = RgbaImage::new(300, 100);
        assert_eq!(prepare(&small).dimensions(), (600, 200));
        let big = RgbaImage::new(2400, 100);
        assert_eq!(prepare(&big).dimensions(), (2400, 100));
    }
}
```

- [ ] **Step 4: The macOS Vision backend**

Create `crates/snapjaw-core/src/ocr/macos.rs`:
```rust
//! macOS: the Vision framework's text recogniser (`VNRecognizeTextRequest`).

use super::{Availability, OcrEngine, TextLine, reading_order};
use crate::error::{Error, Result};
use image::RgbaImage;
use objc2::AnyThread;
use objc2::rc::autoreleasepool;
use objc2_core_foundation::{CFData, CFRetained};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo,
};
use objc2_foundation::{NSArray, NSDictionary};
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};

pub struct VisionEngine;

impl OcrEngine for VisionEngine {
    fn availability(&self) -> Availability {
        // Vision ships with macOS 10.15+; SnapJaw needs 14.
        Availability::Ready
    }

    fn recognize(&self, image: &RgbaImage) -> Result<String> {
        autoreleasepool(|_| recognize(image))
    }
}

/// Wrap the RGBA pixels in a `CGImage` (alpha ignored: captures are opaque).
fn cg_image(image: &RgbaImage) -> Option<CFRetained<CGImage>> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    let data = CFData::from_bytes(image.as_raw());
    let provider = CGDataProvider::with_cf_data(Some(&data))?;
    let space = CGColorSpace::new_device_rgb()?;
    // SAFETY: `provider` holds w*h*4 bytes laid out as 8-bit RGBX rows of w*4
    // bytes; a null `decode` array means "no remapping".
    unsafe {
        CGImage::new(
            w,
            h,
            8,
            32,
            w * 4,
            Some(&space),
            CGBitmapInfo(CGImageAlphaInfo::NoneSkipLast.0),
            Some(&provider),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}

fn recognize(image: &RgbaImage) -> Result<String> {
    let cg = cg_image(image).ok_or_else(|| Error::Ocr("could not prepare the image".into()))?;
    let request = VNRecognizeTextRequest::new();
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    request.setUsesLanguageCorrection(true);
    request.setAutomaticallyDetectsLanguage(true);
    let options = NSDictionary::new();
    // SAFETY: a valid CGImage and an empty options dictionary of the right type.
    let handler = unsafe {
        VNImageRequestHandler::initWithCGImage_options(
            VNImageRequestHandler::alloc(),
            &cg,
            &options,
        )
    };
    let as_request: &VNRequest = &request;
    let requests = NSArray::from_slice(&[as_request]);
    handler
        .performRequests_error(&requests)
        .map_err(|e| Error::Ocr(e.localizedDescription().to_string()))?;
    let Some(results) = request.results() else {
        return Ok(String::new());
    };
    let mut lines = Vec::new();
    for observation in results.iter() {
        let candidates = observation.topCandidates(1);
        let Some(best) = candidates.firstObject() else {
            continue;
        };
        // SAFETY: plain getter on a live observation.
        let b = unsafe { observation.boundingBox() };
        // Vision boxes are normalised with the origin at the bottom left.
        lines.push(TextLine {
            x: b.origin.x,
            y: 1.0 - (b.origin.y + b.size.height),
            width: b.size.width,
            height: b.size.height,
            text: best.string().to_string(),
        });
    }
    Ok(reading_order(lines))
}
```

Notes: `CGImage::new` wraps the RGBA bytes without copying them again (`CFData::from_bytes` copies once); `NoneSkipLast` ignores alpha (captures are opaque). `performRequests_error` is synchronous, so the caller's worker thread blocks for the duration — that is intended (Task 3 runs it on the blocking pool). The autorelease pool releases Vision's temporaries per call.

- [ ] **Step 5: The Windows backend (compile-unverified)**

Create `crates/snapjaw-core/src/ocr/winrt.rs` (the module is named `winrt`, not `windows`, so it never shadows the `windows` crate):
```rust
//! Windows 10+: Windows.Media.Ocr with the languages of the user's profile.
//! (Compile-unverified on Windows when this plan was written; see the task notes.)

use super::{Availability, OcrEngine, clean_text};
use crate::error::{Error, Result};
use crate::output::thumbnail;
use image::RgbaImage;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine as WinOcrEngine;
use windows::Storage::Streams::DataWriter;

pub const NO_LANGUAGE: &str = "Windows has no text-recognition language installed. In Settings → Time & language → Language & region, add a language that includes \"Optical character recognition\", then try again.";

pub struct WindowsEngine;

/// HRESULT only: Windows error messages can be localised but never carry the text.
fn win(e: windows::core::Error) -> Error {
    Error::Ocr(format!("HRESULT {:#010x}", e.code().0))
}

fn engine() -> Option<WinOcrEngine> {
    // Fails (null engine) when no installed language supports OCR.
    WinOcrEngine::TryCreateFromUserProfileLanguages().ok()
}

impl OcrEngine for WindowsEngine {
    fn availability(&self) -> Availability {
        if engine().is_some() {
            Availability::Ready
        } else {
            Availability::Missing(NO_LANGUAGE)
        }
    }

    fn recognize(&self, image: &RgbaImage) -> Result<String> {
        let engine = engine().ok_or(Error::OcrUnavailable(NO_LANGUAGE))?;
        // Larger images are rejected by the engine; scale them down to fit.
        let max = WinOcrEngine::MaxImageDimension().map_err(win)?;
        let image = if image.width().max(image.height()) > max {
            thumbnail(image, max)
        } else {
            image.clone()
        };
        let (w, h) = image.dimensions();
        let mut bgra = image.into_raw();
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        let writer = DataWriter::new().map_err(win)?;
        writer.WriteBytes(&bgra).map_err(win)?;
        let buffer = writer.DetachBuffer().map_err(win)?;
        let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            w as i32,
            h as i32,
            BitmapAlphaMode::Premultiplied,
        )
        .map_err(win)?;
        let result = engine
            .RecognizeAsync(&bitmap)
            .map_err(win)?
            .join()
            .map_err(win)?;
        let mut lines = Vec::new();
        for line in &result.Lines().map_err(win)? {
            lines.push(line.Text().map_err(win)?.to_string_lossy());
        }
        Ok(clean_text(&lines.join("\n")))
    }
}
```

Notes: windows-rs initialises the multithreaded COM apartment by itself when a WinRT factory is first used on a thread without COM (`windows-core` `factory_cache`), so no explicit `RoInitialize` is needed on worker threads. `IAsyncOperation::join` (windows-future 0.3, `std` feature on by default) blocks until the result is ready. API names were checked against the `windows` 0.62.2 sources (`OcrEngine::TryCreateFromUserProfileLanguages`, `MaxImageDimension`, `RecognizeAsync`, `OcrResult::Lines`, `OcrLine::Text`, `SoftwareBitmap::CreateCopyWithAlphaFromBuffer`, `DataWriter::{new, WriteBytes, DetachBuffer}`), but this file has **not been compiled for Windows**. If CI on Windows (or the owner's Windows build) reports an error here, fix it in this file only and keep the behaviour.

- [ ] **Step 6: Live test (ignored by default)**

Create `crates/snapjaw-core/tests/live_ocr.rs`. It renders text with a tiny built-in 5×7 bitmap font (no font files, no fixtures in git) and checks digits and line order, which both Vision and tesseract read reliably:
```rust
//! Live OCR checks against the real engine of this machine (macOS Vision,
//! Windows.Media.Ocr, or `tesseract`). Ignored by default:
//! `cargo test -p snapjaw-core --test live_ocr -- --ignored --nocapture`

use image::{Rgba, RgbaImage};
use snapjaw_core::ocr::{Availability, OcrEngine, platform_engine, tesseract::TesseractEngine};

/// 5×7 bitmap glyphs (one byte per row, low 5 bits, MSB = left).
fn glyph(c: char) -> [u8; 7] {
    match c {
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        _ => [0; 7],
    }
}

/// Black text on white, `scale` pixels per glyph dot, one line per entry.
fn render(lines: &[&str], scale: u32) -> RgbaImage {
    let cols = lines.iter().map(|l| l.len()).max().unwrap_or(0) as u32;
    let (cell_w, cell_h) = (6 * scale, 10 * scale);
    let mut img = RgbaImage::from_pixel(
        cols * cell_w + 4 * scale,
        lines.len() as u32 * cell_h + 4 * scale,
        Rgba([255, 255, 255, 255]),
    );
    for (row, line) in lines.iter().enumerate() {
        for (col, c) in line.chars().enumerate() {
            for (gy, bits) in glyph(c).iter().enumerate() {
                for gx in 0..5u32 {
                    if bits & (0x10 >> gx) == 0 {
                        continue;
                    }
                    let x0 = 2 * scale + col as u32 * cell_w + gx * scale;
                    let y0 = 2 * scale + row as u32 * cell_h + gy as u32 * scale;
                    for y in y0..y0 + scale {
                        for x in x0..x0 + scale {
                            img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
                        }
                    }
                }
            }
        }
    }
    img
}

fn check(engine: &dyn OcrEngine) {
    if let Availability::Missing(hint) = engine.availability() {
        panic!("engine unavailable: {hint}");
    }
    // Blocky letters are sometimes misread; the digits and the line order are reliable.
    let img = render(&["SNAP 42", "CROP 24"], 8);
    let started = std::time::Instant::now();
    let text = engine.recognize(&img).expect("recognize");
    // A test fixture, not user content, so printing it is fine.
    println!("{} ms: {text:?}", started.elapsed().as_millis());
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 2, "got {text:?}");
    assert!(lines[0].trim_end().ends_with("42"), "got {text:?}");
    assert!(lines[1].trim_end().ends_with("24"), "got {text:?}");
    let blank = RgbaImage::from_pixel(200, 100, Rgba([255, 255, 255, 255]));
    assert_eq!(engine.recognize(&blank).expect("blank").trim(), "");
}

#[test]
#[ignore = "needs the platform OCR engine"]
fn platform_engine_reads_rendered_text() {
    check(platform_engine().as_ref());
}

#[test]
#[ignore = "needs tesseract installed"]
fn tesseract_reads_rendered_text() {
    check(&TesseractEngine::new());
}
```

- [ ] **Step 7: Run the tests**

```bash
cargo test -p snapjaw-core ocr
cargo test -p snapjaw-core --test live_ocr -- --ignored --nocapture
```
Expected: the unit tests pass (`ocr::tests::*` 5, `ocr::tesseract::tests::*` 3). The live test needs no screen, only the engine, so implementers may run it: on macOS `platform_engine_reads_rendered_text` passes (prints e.g. `398 ms: "SNAP 42\nCROP 24"` — a fixture, not user text); `tesseract_reads_rendered_text` passes when tesseract is installed (`brew install tesseract`), otherwise it fails with "engine unavailable: Text recognition needs Tesseract…" — that failure is fine and expected on machines without tesseract.

- [ ] **Step 8: Full checks and commit**

```bash
pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/snapjaw-core Cargo.lock
git commit -m "feat(core): Add OCR engines for Vision, Windows.Media.Ocr and tesseract

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: Core colour format, tool actions and media control

**Files:**
- Modify: `crates/snapjaw-core/Cargo.toml`, `crates/snapjaw-core/src/error.rs`, `crates/snapjaw-core/src/lib.rs`, `crates/snapjaw-core/src/hotkeys.rs`, `crates/snapjaw-core/src/settings.rs`
- Create: `crates/snapjaw-core/src/color.rs`, `crates/snapjaw-core/src/media/mod.rs`, `crates/snapjaw-core/src/media/playerctl.rs`, `crates/snapjaw-core/src/media/macos.rs`, `crates/snapjaw-core/src/media/winrt.rs`

**Interfaces:**
- Produces:
  - `color::ColorFormat { Hex (default), Rgb }` (serde `"hex"`/`"rgb"`, `other()`), `color::Rgb { r, g, b: u8 }` (serde `{r,g,b}`), `Rgb::format(ColorFormat) -> String` (`#1F6FEB` / `rgb(31, 111, 235)`).
  - `CaptureSettings.color_format: ColorFormat` (default Hex; old settings files load unchanged, no version bump).
  - `HotkeyAction::is_tool()` (Ocr, ColorPicker, Ruler); `Settings::effective_freeze` returns `true` for tools.
  - `media::Paused { Nothing, Toggled, Players(Vec<String>) }` (Debug shows only a count), `trait MediaControl: Send + Sync { fn pause(&self) -> Result<Paused>; fn resume(&self, Paused) -> Result<()>; }`, `media::platform_media() -> Box<dyn MediaControl>`, `media::playerctl::{Playerctl, playing_players, STATUS_ARGS, INSTALL_HINT}`.
  - `Error::MediaUnavailable(&'static str)` (display = the hint), `Error::Media(String)`.
- Consumed by: Task 4 (colour pick, overlay init), Task 8 (pause media, settings UI).

- [ ] **Step 1: Dependencies, error variants, modules**

In `crates/snapjaw-core/Cargo.toml`, replace the macOS and Windows sections from Task 1 with:
```toml
[target.'cfg(target_os = "macos")'.dependencies]
objc2 = "0.6"
objc2-core-foundation = { version = "0.3.2", default-features = false, features = ["std", "CFArray", "CFCGTypes", "CFData", "CFDictionary", "CFNumber", "CFString"] }
objc2-core-graphics = { version = "0.3.2", default-features = false, features = ["std", "CGColorSpace", "CGDataProvider", "CGEvent", "CGEventTypes", "CGGeometry", "CGImage", "CGWindow"] }
objc2-foundation = { version = "0.3.2", default-features = false, features = ["std", "NSArray", "NSDictionary", "NSError", "NSGeometry", "NSString"] }
objc2-vision = { version = "0.3.2", default-features = false, features = ["std", "objc2-core-foundation", "objc2-core-graphics", "VNObservation", "VNRecognizeTextRequest", "VNRequest", "VNRequestHandler", "VNTypes"] }
objc2-app-kit = { version = "0.3.2", default-features = false, features = ["std", "objc2-core-graphics", "NSEvent", "NSGraphicsContext"] }

[target.'cfg(windows)'.dependencies]
windows = { version = "0.62", features = ["Foundation", "Foundation_Collections", "Graphics_Imaging", "Media_Control", "Media_Ocr", "Storage_Streams"] }
```

In `crates/snapjaw-core/src/error.rs`, add at the end of `enum Error` (after `Ocr(String)`):
```rust
    /// Media control cannot run here; the text tells the user what to do.
    #[error("{0}")]
    MediaUnavailable(&'static str),
    #[error("media control failed: {0}")]
    Media(String),
```

In `crates/snapjaw-core/src/lib.rs`, add `pub mod color;` after `pub mod capture;` and `pub mod media;` after `pub mod hotkeys;`.

- [ ] **Step 2: Failing tests for tools and the colour setting**

In `crates/snapjaw-core/src/hotkeys.rs`, append inside `mod tests` (after `capture_actions`):
```rust
    #[test]
    fn tool_actions() {
        let tools: Vec<HotkeyAction> = HotkeyAction::ALL
            .into_iter()
            .filter(|a| a.is_tool())
            .collect();
        assert_eq!(
            tools,
            vec![
                HotkeyAction::Ocr,
                HotkeyAction::ColorPicker,
                HotkeyAction::Ruler
            ]
        );
        assert!(tools.iter().all(|a| a.is_capture()));
    }
```

In `crates/snapjaw-core/src/settings.rs`, append inside `mod tests` (after `effective_freeze_and_after_capture`):
```rust
    #[test]
    fn tools_always_freeze() {
        let mut s = Settings::default();
        s.capture.freeze = false;
        for b in &mut s.hotkeys {
            b.freeze = Some(false);
        }
        for tool in [
            HotkeyAction::Ocr,
            HotkeyAction::ColorPicker,
            HotkeyAction::Ruler,
        ] {
            assert!(s.effective_freeze(tool), "{tool:?}");
        }
        assert!(!s.effective_freeze(HotkeyAction::CaptureRegion));
    }

    #[test]
    fn color_format_defaults_to_hex_and_old_files_load() {
        assert_eq!(
            Settings::default().capture.color_format,
            crate::color::ColorFormat::Hex
        );
        let c: CaptureSettings = serde_json::from_str(r#"{"freeze":false}"#).unwrap();
        assert_eq!(c.color_format, crate::color::ColorFormat::Hex);
        let c: CaptureSettings = serde_json::from_str(r#"{"color_format":"rgb"}"#).unwrap();
        assert_eq!(c.color_format, crate::color::ColorFormat::Rgb);
    }
```

- [ ] **Step 3: Colour module (tests included)**

Create `crates/snapjaw-core/src/color.rs`:
```rust
//! Colours picked on screen (spec §2 colour picker): text for the clipboard.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorFormat {
    /// `#1F6FEB`
    #[default]
    Hex,
    /// `rgb(31, 111, 235)`
    Rgb,
}

impl ColorFormat {
    /// The format Shift+click copies instead of the default.
    pub fn other(self) -> Self {
        match self {
            ColorFormat::Hex => ColorFormat::Rgb,
            ColorFormat::Rgb => ColorFormat::Hex,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn format(self, format: ColorFormat) -> String {
        let Rgb { r, g, b } = self;
        match format {
            ColorFormat::Hex => format!("#{r:02X}{g:02X}{b:02X}"),
            ColorFormat::Rgb => format!("rgb({r}, {g}, {b})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        let c = Rgb {
            r: 31,
            g: 111,
            b: 235,
        };
        assert_eq!(c.format(ColorFormat::Hex), "#1F6FEB");
        assert_eq!(c.format(ColorFormat::Rgb), "rgb(31, 111, 235)");
        let black = Rgb { r: 0, g: 0, b: 0 };
        assert_eq!(black.format(ColorFormat::Hex), "#000000");
        assert_eq!(ColorFormat::Hex.other(), ColorFormat::Rgb);
        assert_eq!(ColorFormat::Rgb.other(), ColorFormat::Hex);
        assert_eq!(ColorFormat::default(), ColorFormat::Hex);
        assert_eq!(
            serde_json::to_string(&ColorFormat::Rgb).unwrap(),
            r#""rgb""#
        );
    }
}
```

- [ ] **Step 4: Tool actions and the colour setting**

In `crates/snapjaw-core/src/hotkeys.rs`, replace the doc comment and body of `is_capture` and add `is_tool` after it:
```rust
    /// Actions that open the capture overlay and honour the delay. Capture modes
    /// also honour freeze and after-capture; tools (`is_tool`) always freeze and
    /// have no after-capture step.
    pub fn is_capture(self) -> bool {
        !matches!(
            self,
            HotkeyAction::PinLast | HotkeyAction::OpenLast | HotkeyAction::OpenHistory
        )
    }

    /// OCR, colour picker and ruler: a frozen overlay with that tool (spec §2).
    pub fn is_tool(self) -> bool {
        matches!(
            self,
            HotkeyAction::Ocr | HotkeyAction::ColorPicker | HotkeyAction::Ruler
        )
    }
```

In `crates/snapjaw-core/src/settings.rs`:
- add `use crate::color::ColorFormat;` above `use crate::compose::{GapFill, MultiLayout, OutputResolution};`
- in `struct CaptureSettings`, after `pub screen_confirm: bool,` add:
```rust
    /// What a colour-picker click copies (Shift+click copies the other format).
    pub color_format: ColorFormat,
```
- in `impl Default for CaptureSettings`, after `screen_confirm: false,` add `color_format: ColorFormat::Hex,`
- replace the start of `effective_freeze` (doc comment through the `ScrollingCapture` early return) with:
```rust
    /// Scrolling capture always needs the live screen, so it never freezes; the
    /// tools (OCR, colour picker, ruler) always work on a frozen screen.
    pub fn effective_freeze(&self, action: HotkeyAction) -> bool {
        if action == HotkeyAction::ScrollingCapture {
            return false;
        }
        if action.is_tool() {
            return true;
        }
```
(the rest of the function — the binding override and the global default — stays.)

- [ ] **Step 5: Media control (tests included)**

Create `crates/snapjaw-core/src/media/mod.rs`:
```rust
//! "Also pause media" (spec §2, default off): pause playback while a capture
//! overlay is open and resume it afterwards.
//!
//! - **Windows:** the system media sessions (`Windows.Media.Control`): only
//!   sessions that are playing are paused, and only those are resumed.
//! - **Linux:** MPRIS through the `playerctl` program (user-installed): same
//!   precision as Windows.
//! - **macOS:** there is no public API to ask what is playing, so SnapJaw presses
//!   the system play/pause key (a synthetic `NX_KEYTYPE_PLAY` event through the
//!   public AppKit and Quartz APIs) at the start and again at the end. That needs
//!   Accessibility permission and, if nothing was playing, may start playback.
//!
//! Player names and app ids are not logged.

#[cfg(target_os = "macos")]
mod macos;
pub mod playerctl;
#[cfg(windows)]
mod winrt;

use crate::error::Result;

/// What `pause` did, so `resume` can undo exactly that.
#[derive(Clone, PartialEq, Eq, Default)]
pub enum Paused {
    #[default]
    Nothing,
    /// The play/pause key was pressed once (macOS).
    Toggled,
    /// These players or sessions were playing and are now paused.
    Players(Vec<String>),
}

// Player names can identify apps: `Debug` shows the count only.
impl std::fmt::Debug for Paused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Paused::Nothing => f.write_str("Nothing"),
            Paused::Toggled => f.write_str("Toggled"),
            Paused::Players(p) => write!(f, "Players({})", p.len()),
        }
    }
}

pub trait MediaControl: Send + Sync {
    /// Pause what is playing. Blocks briefly (process spawn or system call).
    fn pause(&self) -> Result<Paused>;
    /// Undo a `pause`.
    fn resume(&self, paused: Paused) -> Result<()>;
}

/// The media control for this platform.
pub fn platform_media() -> Box<dyn MediaControl> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MediaKey)
    }
    #[cfg(windows)]
    {
        Box::new(winrt::MediaSessions)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Box::new(playerctl::Playerctl::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_player_names() {
        let p = Paused::Players(vec!["spotify".into(), "firefox.instance_1".into()]);
        assert_eq!(format!("{p:?}"), "Players(2)");
        assert_eq!(format!("{:?}", Paused::default()), "Nothing");
    }
}
```

Create `crates/snapjaw-core/src/media/playerctl.rs` (Linux backend; compiled everywhere so its parsing is tested on every CI runner). It asks every MPRIS player for `<instance>\t<status>` and pauses/resumes by instance name:
```rust
//! Linux: MPRIS players through the `playerctl` command-line program.
//! Compiled everywhere so the parsing can be tested.

use super::{MediaControl, Paused};
use crate::error::{Error, Result};
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub const INSTALL_HINT: &str = "\"Also pause media\" needs playerctl. Install it with your package manager (for example: sudo apt install playerctl).";

const EXTRA_DIRS: [&str; 3] = ["/usr/bin", "/usr/local/bin", "/snap/bin"];

pub struct Playerctl {
    program: PathBuf,
}

impl Playerctl {
    pub fn new() -> Self {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let program = std::env::split_paths(&path)
            .chain(EXTRA_DIRS.iter().map(PathBuf::from))
            .map(|d| d.join("playerctl"))
            .find(|p| p.is_file())
            .unwrap_or_else(|| PathBuf::from("playerctl"));
        Self { program }
    }

    pub fn with_program(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }

    fn output(&self, args: &[&str]) -> Result<std::process::Output> {
        Command::new(&self.program)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied => {
                    Error::MediaUnavailable(INSTALL_HINT)
                }
                _ => Error::Io(e),
            })
    }
}

impl Default for Playerctl {
    fn default() -> Self {
        Self::new()
    }
}

/// The argument list asking every player for `<instance>\t<status>`.
pub const STATUS_ARGS: [&str; 4] = [
    "--all-players",
    "--format",
    "{{playerInstance}}\t{{status}}",
    "status",
];

/// Players reported as `Playing` by `STATUS_ARGS` output.
pub fn playing_players(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(_, status)| status.trim() == "Playing")
        .map(|(name, _)| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

impl MediaControl for Playerctl {
    fn pause(&self) -> Result<Paused> {
        // Exits non-zero with "No players found" when nothing is open.
        let out = self.output(&STATUS_ARGS)?;
        let playing = playing_players(&String::from_utf8_lossy(&out.stdout));
        let mut paused = Vec::new();
        for name in playing {
            if self
                .output(&["--player", &name, "pause"])
                .is_ok_and(|o| o.status.success())
            {
                paused.push(name);
            }
        }
        Ok(if paused.is_empty() {
            Paused::Nothing
        } else {
            Paused::Players(paused)
        })
    }

    fn resume(&self, paused: Paused) -> Result<()> {
        if let Paused::Players(names) = paused {
            for name in names {
                let _ = self.output(&["--player", &name, "play"]);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_playing_players() {
        let out = "spotify\tPlaying\nfirefox.instance_1_23\tPaused\nvlc\tPlaying\n\tPlaying\nbroken line\n";
        assert_eq!(playing_players(out), vec!["spotify", "vlc"]);
        assert!(playing_players("No players found").is_empty());
    }

    #[test]
    fn missing_program_reports_the_install_hint() {
        let p = Playerctl::with_program("/nonexistent/snapjaw-no-playerctl");
        assert!(matches!(
            p.pause(),
            Err(Error::MediaUnavailable(INSTALL_HINT))
        ));
        assert!(p.resume(Paused::Nothing).is_ok());
    }
}
```

> **If the owner does not approve `playerctl`** (see "Approval needed"): skip `playerctl.rs`, remove `pub mod playerctl;` from `media/mod.rs`, and make the non-macOS/non-Windows arm of `platform_media` return `Box::new(Unsupported)` with this type added to `media/mod.rs`:
> ```rust
> /// Linux without an approved MPRIS client: the setting shows a message instead.
> pub struct Unsupported;
>
> pub const UNSUPPORTED: &str = "\"Also pause media\" is not available on Linux yet.";
>
> impl MediaControl for Unsupported {
>     fn pause(&self) -> Result<Paused> {
>         Err(crate::error::Error::MediaUnavailable(UNSUPPORTED))
>     }
>
>     fn resume(&self, _paused: Paused) -> Result<()> {
>         Ok(())
>     }
> }
> ```
> and follow the matching note in Task 8 Step 3 (Linux hint "Not available on Linux yet.", checkbox disabled on Linux).

Create `crates/snapjaw-core/src/media/macos.rs`. It posts a system-defined `NSEvent` (subtype 8, `NX_KEYTYPE_PLAY` = 16 from IOKit's public `ev_keymap.h`, key down `0x0a`, key up `0x0b`) to the HID event tap with `CGEventPost` — the same public mechanism the keyboard's media key uses. macOS only delivers synthetic events from apps with Accessibility permission, so it checks `AXIsProcessTrusted` first and reports `MediaUnavailable` otherwise:
```rust
//! macOS: press the system play/pause key (`NX_KEYTYPE_PLAY`) by posting a
//! system-defined event, like the keyboard's media key. macOS only delivers
//! synthetic events from apps with Accessibility permission.

use super::{MediaControl, Paused};
use crate::error::{Error, Result};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_graphics::{CGEvent, CGEventTapLocation};
use objc2_foundation::NSPoint;

pub const NEEDS_ACCESSIBILITY: &str = "\"Also pause media\" needs Accessibility permission. Turn SnapJaw on in System Settings → Privacy & Security → Accessibility.";

/// `NX_KEYTYPE_PLAY` from IOKit's `ev_keymap.h`.
const NX_KEYTYPE_PLAY: isize = 16;
/// `NSEventSubtype` for auxiliary-control (media) buttons.
const AUX_CONTROL_BUTTONS: i16 = 8;

pub struct MediaKey;

fn accessibility_trusted() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> u8;
    }
    // SAFETY: takes no arguments and only reads this process's trust state.
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Key down then key up, posted to the HID event tap.
fn press_play_pause() {
    for state in [0x0a_isize, 0x0b] {
        let flags = NSEventModifierFlags::from_bits_retain((state << 8) as usize);
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::SystemDefined,
            NSPoint::new(0.0, 0.0),
            flags,
            0.0,
            0,
            None,
            AUX_CONTROL_BUTTONS,
            (NX_KEYTYPE_PLAY << 16) | (state << 8),
            -1,
        );
        if let Some(cg) = event.and_then(|e| e.CGEvent()) {
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&cg));
        }
    }
}

impl MediaControl for MediaKey {
    fn pause(&self) -> Result<Paused> {
        if !accessibility_trusted() {
            return Err(Error::MediaUnavailable(NEEDS_ACCESSIBILITY));
        }
        press_play_pause();
        Ok(Paused::Toggled)
    }

    fn resume(&self, paused: Paused) -> Result<()> {
        if paused == Paused::Toggled && accessibility_trusted() {
            press_play_pause();
        }
        Ok(())
    }
}
```

Create `crates/snapjaw-core/src/media/winrt.rs` (compile-unverified, like the Windows OCR backend; API names checked against `windows` 0.62.2: `GlobalSystemMediaTransportControlsSessionManager::RequestAsync`, `GetSessions`, `GetPlaybackInfo`, `PlaybackStatus`, `TryPauseAsync`, `TryPlayAsync`, `SourceAppUserModelId`):
```rust
//! Windows 10 1809+: the system media sessions (`Windows.Media.Control`). Only
//! sessions that are playing are paused, and only those are resumed.
//! (Compile-unverified on Windows when this plan was written.)

use super::{MediaControl, Paused};
use crate::error::{Error, Result};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};

pub struct MediaSessions;

fn win(e: windows::core::Error) -> Error {
    Error::Media(format!("HRESULT {:#010x}", e.code().0))
}

fn manager() -> Result<Manager> {
    Manager::RequestAsync().map_err(win)?.join().map_err(win)
}

impl MediaControl for MediaSessions {
    fn pause(&self) -> Result<Paused> {
        let mut paused = Vec::new();
        for session in &manager()?.GetSessions().map_err(win)? {
            let playing = session
                .GetPlaybackInfo()
                .and_then(|i| i.PlaybackStatus())
                .is_ok_and(|s| s == Status::Playing);
            if !playing {
                continue;
            }
            let done = session
                .TryPauseAsync()
                .and_then(|op| op.join())
                .unwrap_or(false);
            if done && let Ok(id) = session.SourceAppUserModelId() {
                paused.push(id.to_string_lossy());
            }
        }
        Ok(if paused.is_empty() {
            Paused::Nothing
        } else {
            Paused::Players(paused)
        })
    }

    fn resume(&self, paused: Paused) -> Result<()> {
        let Paused::Players(ids) = paused else {
            return Ok(());
        };
        for session in &manager()?.GetSessions().map_err(win)? {
            let ours = session
                .SourceAppUserModelId()
                .is_ok_and(|id| ids.contains(&id.to_string_lossy()));
            if ours {
                let _ = session.TryPlayAsync().and_then(|op| op.join());
            }
        }
        Ok(())
    }
}
```

- [ ] **Step 6: Run the tests and commit**

```bash
cargo test -p snapjaw-core
```
Expected: all pass, including `hotkeys::tests::tool_actions`, `settings::tests::tools_always_freeze`, `settings::tests::color_format_defaults_to_hex_and_old_files_load`, `color::tests::formats`, `media::tests::debug_hides_player_names`, `media::playerctl::tests::*` (2). Never call `platform_media().pause()` in a test: on macOS it would press the real play/pause key.

```bash
pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/snapjaw-core Cargo.lock
git commit -m "feat(core): Add colour formats, tool actions and media pause control

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: App OCR — engine state, editor OCR panel, history text

**Files:**
- Modify: `app/src/ocr.rs` (replace the placeholders), `app/src/editor.rs`, `app/src/lib.rs`, `ui/src/editor/api.ts`, `ui/src/editor/Editor.svelte`, `ui/src/editor/SidePanel.svelte`, `ui/src/lib/i18n/editor.en.ts`

**Interfaces:**
- Consumes: Task 1 `snapjaw_core::ocr`.
- Produces:
  - Managed state `ocr::Ocr(pub Arc<dyn OcrEngine>)` (`Default` = `platform_engine()`).
  - `ocr_status() -> { available: bool, message: string | null }` (async; the Linux check starts `tesseract --version`).
  - `ocr_recognize(area: { x, y, width, height } | null) -> string` (async, editor windows only): recognises the calling editor's capture (area in image pixels, fractions allowed, or the whole image), stores the text in the history item's `ocr_text` (FTS search) and emits `history:changed`. Errors are user texts ("Text recognition needs Tesseract…", "The selected area is outside the image.", "Text recognition failed.").
  - `ocr::recognize(&dyn OcrEngine, &RgbaImage) -> Result<String, String>` (blocking; logs size, ms and character count only), `ocr::copy_text_of(&AppHandle, &RgbaImage)` (blocking; OCR overlay mode: copy + toast), `ocr::result_toast`, `ocr::user_message`.
  - `editor::store_in_history` becomes `pub(crate)`.
- Behaviour: the editor's OCR panel switches on by itself (`available: true`); when the engine is missing the panel shows the engine's message instead of "later version".

- [ ] **Step 1: Replace `app/src/ocr.rs` (tests included)**

```rust
//! Text recognition (spec §2 OCR mode, §4 editor OCR panel) with the platform
//! engine from `snapjaw_core::ocr`. Engines run on worker threads. Recognised text
//! is never logged and never shown in toasts (only its length).

use crate::docs::Docs;
use crate::editor;
use crate::flow;
use crate::work;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use snapjaw_core::ocr::{self, Availability, OcrEngine};
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_clipboard_manager::ClipboardExt;

/// The platform engine, managed by Tauri.
pub struct Ocr(pub Arc<dyn OcrEngine>);

impl Default for Ocr {
    fn default() -> Self {
        Self(Arc::from(ocr::platform_engine()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrStatus {
    pub available: bool,
    /// Why it is unavailable and what to do (e.g. "install tesseract").
    pub message: Option<String>,
}

impl From<Availability> for OcrStatus {
    fn from(a: Availability) -> Self {
        match a {
            Availability::Ready => Self {
                available: true,
                message: None,
            },
            Availability::Missing(hint) => Self {
                available: false,
                message: Some(hint.to_string()),
            },
        }
    }
}

/// Text for the UI or a toast. Carries no recognised text and no paths.
pub fn user_message(e: &snapjaw_core::Error) -> String {
    match e {
        snapjaw_core::Error::OcrUnavailable(hint) => (*hint).to_string(),
        snapjaw_core::Error::EmptySelection => "The selected area is empty.".to_string(),
        _ => "Text recognition failed.".to_string(),
    }
}

/// Recognise `image` on the calling thread. Logs size, duration and length only.
pub fn recognize(engine: &dyn OcrEngine, image: &RgbaImage) -> Result<String, String> {
    let started = Instant::now();
    match engine.recognize(image) {
        Ok(text) => {
            tracing::info!(
                width = image.width(),
                height = image.height(),
                ms = started.elapsed().as_millis() as u64,
                chars = text.chars().count(),
                "text recognized"
            );
            Ok(text)
        }
        Err(e) => {
            tracing::warn!(error = %e, "text recognition failed");
            Err(user_message(&e))
        }
    }
}

/// Toast after the OCR overlay mode.
pub fn result_toast(result: &Result<String, String>, copied: bool) -> String {
    match result {
        Ok(text) if text.trim().is_empty() => "No text found in that area.".to_string(),
        Ok(text) if copied => format!("Copied {} characters of text.", text.chars().count()),
        Ok(_) => "Could not copy to the clipboard.".to_string(),
        Err(message) => message.clone(),
    }
}

/// OCR overlay mode: recognise `image` (blocking; call from a worker thread),
/// copy the text and report with a toast.
pub fn copy_text_of(app: &AppHandle, image: &RgbaImage) {
    let engine = Arc::clone(&app.state::<Ocr>().0);
    let result = recognize(engine.as_ref(), image);
    let mut copied = false;
    if let Ok(text) = &result
        && !text.trim().is_empty()
    {
        match app.clipboard().write_text(text.clone()) {
            Ok(()) => copied = true,
            Err(e) => tracing::warn!(error = %e, "clipboard write failed"),
        }
    }
    flow::toast(app, &result_toast(&result, copied));
}

#[tauri::command]
pub async fn ocr_status(app: AppHandle) -> Result<OcrStatus, String> {
    let engine = Arc::clone(&app.state::<Ocr>().0);
    // The Linux check starts `tesseract --version`; keep it off the IPC thread.
    work::blocking(move || Ok(OcrStatus::from(engine.availability()))).await
}

/// A box in image pixels from the editor (fractions allowed).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Recognise text in the calling editor's capture (`area` in image pixels, or the
/// whole image) and store it in the history item for search.
#[tauri::command]
pub async fn ocr_recognize(
    window: WebviewWindow,
    app: AppHandle,
    area: Option<Area>,
) -> Result<String, String> {
    let id = editor::doc_id_of(window.label()).ok_or("Not an editor window.")?;
    let (image, history_id) = app
        .state::<Docs>()
        .with(id, |d| (Arc::clone(&d.image), d.history_id))
        .ok_or("This capture is no longer open.")?;
    let engine = Arc::clone(&app.state::<Ocr>().0);
    let text = work::blocking(move || {
        let rect = match area {
            None => None,
            Some(a) => Some(
                ocr::pixel_area(a.x, a.y, a.width, a.height, image.width(), image.height())
                    .ok_or("The selected area is outside the image.")?,
            ),
        };
        let part = ocr::crop_area(&image, rect).map_err(|e| user_message(&e))?;
        recognize(engine.as_ref(), &part)
    })
    .await?;
    if editor::store_in_history(&app, history_id, |store, hid| {
        store.set_ocr_text(hid, &text)
    })
    .is_ok()
        && history_id.is_some()
    {
        let _ = app.emit("history:changed", ());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_from_availability() {
        assert_eq!(
            OcrStatus::from(Availability::Ready),
            OcrStatus {
                available: true,
                message: None
            }
        );
        let missing = OcrStatus::from(Availability::Missing("install tesseract"));
        assert!(!missing.available);
        assert_eq!(missing.message.as_deref(), Some("install tesseract"));
        assert_eq!(
            serde_json::to_string(&missing).unwrap(),
            r#"{"available":false,"message":"install tesseract"}"#
        );
    }

    #[test]
    fn messages_never_contain_text() {
        assert_eq!(
            user_message(&snapjaw_core::Error::OcrUnavailable("Install it.")),
            "Install it."
        );
        assert_eq!(
            user_message(&snapjaw_core::Error::Ocr("HRESULT 0x80004005".into())),
            "Text recognition failed."
        );
        let secret = Ok("Invoice 4471".to_string());
        let toast = result_toast(&secret, true);
        assert_eq!(toast, "Copied 12 characters of text.");
        assert!(!toast.contains("Invoice"));
        assert_eq!(
            result_toast(&Ok("  \n".into()), false),
            "No text found in that area."
        );
        assert_eq!(
            result_toast(&secret, false),
            "Could not copy to the clipboard."
        );
        assert_eq!(
            result_toast(&Err("Install it.".into()), false),
            "Install it."
        );
    }

    #[test]
    fn area_json_from_the_editor() {
        let a: Area = serde_json::from_str(r#"{"x":1.5,"y":2,"width":30.25,"height":4}"#).unwrap();
        assert_eq!(
            a,
            Area {
                x: 1.5,
                y: 2.0,
                width: 30.25,
                height: 4.0
            }
        );
    }
}
```

In `app/src/editor.rs`, change `fn store_in_history(` to `pub(crate) fn store_in_history(` (the OCR command stores its text through it; `NotFound` — a deleted history item — is still treated as nothing to do).

In `app/src/lib.rs` `setup`, after `app.manage(preview::Preview::default());` add:
```rust
    app.manage(ocr::Ocr::default());
```

- [ ] **Step 2: Run the Rust tests**

```bash
pnpm build
cargo test -p snapjaw-app ocr
```
Expected: `ocr::tests::status_from_availability`, `messages_never_contain_text`, `area_json_from_the_editor` pass.

- [ ] **Step 3: Editor panel**

`ui/src/editor/api.ts` — replace the `OcrStatus` interface:
```ts
export interface OcrStatus {
  available: boolean;
  /** Why OCR is unavailable and what to do (from Rust). */
  message: string | null;
}
```

`ui/src/editor/Editor.svelte` — two replacements:
```svelte
  let ocr = $state<api.OcrStatus>({ available: false, message: null });
```
```svelte
      ocr = await api.ocrStatus().catch(() => ({ available: false, message: null }));
```

`ui/src/editor/SidePanel.svelte` — replace `<p class="muted">{t('editor.ocrLater')}</p>` with:
```svelte
      <p class="muted">{ocr.message ?? t('editor.ocrUnavailable')}</p>
```

`ui/src/lib/i18n/editor.en.ts` — replace the `'editor.ocrLater'` entry with:
```ts
  'editor.ocrUnavailable': 'Text recognition is not available on this computer.',
```

The panel already passes `doc.crop` (image pixels, possibly fractional) or `null` to `ocrRecognize`, which matches `ocr::Area`. The result textarea stays editable; only the recognised text is stored in history.

- [ ] **Step 4: Checks and commit**

```bash
pnpm check && pnpm test && pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add app/src ui/src
git commit -m "feat(ocr): Recognize text in the editor and store it in history

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```
(The live check of the editor's OCR panel is part of the Task 5 OWNER RUN.)

---

### Task 4: Tool overlay modes — backend (OCR mode, colour pick, ruler), tray and CLI

**Files:**
- Modify: `app/src/session.rs`, `app/src/flow.rs`, `app/src/commands.rs`, `app/src/lib.rs`, `app/src/command_list.rs`, `app/capabilities/overlay.json`, `app/src/registration.rs`, `app/src/tray.rs`, `app/src/cli.rs`

**Interfaces:**
- Consumes: Task 2 (`color::{Rgb, ColorFormat}`, `CaptureSettings.color_format`, tools always freeze), Task 3 (`ocr::copy_text_of`).
- Produces:
  - `session::OverlayMode` gains `Ocr`, `ColorPicker`, `Ruler` (serde `"ocr"`, `"color_picker"`, `"ruler"`); `OverlayInit.color_format` (`colorFormat` in JSON).
  - Hotkey/tray/CLI `Ocr`, `ColorPicker`, `Ruler` open the frozen overlay in that mode (they honour the hotkey delay; freeze is forced on; never multi-capture).
  - OCR mode: the overlay finishes with `overlay_finish(sessionId, {kind:"areas", rects:[…]})` like a region; Rust crops at Native resolution, recognises on the capture worker thread, copies the text and toasts "Copied N characters of text." / "No text found in that area." / the engine message. Nothing is saved and no history entry is made.
  - New command `overlay_pick_color(sessionId: u64, color: {r,g,b}, alternate: bool)` (overlay windows only): copies the colour in the default format (`alternate` = Shift: the other one), toasts "Copied #1F6FEB", closes the overlay.
  - Ruler mode: UI only; Esc → existing `overlay_cancel`.
  - `flow::pick_color(&AppHandle, session_id, Rgb, alternate)`, private `flow::take_session`.
  - `registration::implemented` is `true` for `Ocr`, `ColorPicker`, `Ruler`.
  - Tray items "Recognize Text", "Pick Color", "Ruler"; CLI `snapjaw capture ocr|color|ruler` (aliases `text`, `color-picker`, `colour`).

- [ ] **Step 1: Failing tests**

In `app/src/session.rs` tests:
- in `overlay_init_carries_geometry_but_no_names`, after `assert!(!init.multi, "multi-capture applies to region mode only");` add `assert_eq!(init.color_format, ColorFormat::Hex);` and after `assert!(json.contains("\"sessionId\":42"));` add `assert!(json.contains("\"colorFormat\":\"hex\""));`
- add before `fn frame_urls_round_trip`:
```rust
    #[test]
    fn tool_modes_serialize_and_never_multi() {
        assert_eq!(
            serde_json::to_string(&OverlayMode::ColorPicker).unwrap(),
            r#""color_picker""#
        );
        let cap = CaptureSettings {
            multi_capture: true,
            ..CaptureSettings::default()
        };
        for mode in [OverlayMode::Ocr, OverlayMode::ColorPicker, OverlayMode::Ruler] {
            let init = session(mode, true)
                .overlay_init(0, &cap, Units::Points, false)
                .unwrap();
            assert!(!init.multi, "{mode:?}");
            assert!(init.windows.is_empty());
        }
    }
```

In `app/src/registration.rs` tests, add:
```rust
    #[test]
    fn tools_register_when_bound() {
        let s = Settings {
            hotkeys: vec![
                HotkeyBinding::new(HotkeyAction::Ocr, Some("Alt+Shift+O")),
                HotkeyBinding::new(HotkeyAction::ColorPicker, Some("Alt+Shift+C")),
                HotkeyBinding::new(HotkeyAction::Ruler, Some("Alt+Shift+R")),
            ],
            ..Settings::default()
        };
        let (reg, status) = plan(&s, Platform::Other);
        assert_eq!(reg.len(), 3);
        assert!(status.is_empty());
    }
```
(`phase_two_actions_are_not_available_yet` still uses `PinLast` and stays valid until Task 6.)

In `app/src/tray.rs` `menu_ids_map_to_actions`, add:
```rust
        assert_eq!(action_for("ocr"), Some(HotkeyAction::Ocr));
        assert_eq!(action_for("color_picker"), Some(HotkeyAction::ColorPicker));
        assert_eq!(action_for("ruler"), Some(HotkeyAction::Ruler));
```

In `app/src/cli.rs` `capture_modes`, add:
```rust
        assert_eq!(p(&["capture", "ocr"]), Cli::Capture(HotkeyAction::Ocr));
        assert_eq!(
            p(&["capture", "color"]),
            Cli::Capture(HotkeyAction::ColorPicker)
        );
        assert_eq!(p(&["capture", "ruler"]), Cli::Capture(HotkeyAction::Ruler));
```

- [ ] **Step 2: Session**

In `app/src/session.rs`:
- add `use snapjaw_core::color::ColorFormat;` after `use snapjaw_core::capture::{WindowInfo, window_at};`
- extend the enum:
```rust
pub enum OverlayMode {
    Region,
    Window,
    Screen,
    /// Select an area; its text is copied (phase 2).
    Ocr,
    /// Click a pixel; its colour is copied (phase 2).
    ColorPicker,
    /// Drag to measure; nothing is captured (phase 2).
    Ruler,
}
```
- in `struct OverlayInit`, after `pub magnifier_zoom: u8,` add:
```rust
    /// What a colour-picker click copies (Shift+click: the other format).
    pub color_format: ColorFormat,
```
- in `Session::overlay_init`, after `magnifier_zoom: capture.magnifier_zoom,` add `color_format: capture.color_format,`

(`multi` is already `capture.multi_capture && self.overlay == OverlayMode::Region`, so tools never get multi-capture.)

- [ ] **Step 3: Flow**

In `app/src/flow.rs`:
- imports: add `use crate::ocr;` before `use crate::overlay;`, and after `use snapjaw_core::capture::{…};` add:
```rust
use snapjaw_core::color::Rgb;
use snapjaw_core::compose::OutputResolution;
```
- in `start`, extend the overlay mode match:
```rust
        HotkeyAction::CaptureScreen => OverlayMode::Screen,
        HotkeyAction::CaptureWindow => OverlayMode::Window,
        HotkeyAction::Ocr => OverlayMode::Ocr,
        HotkeyAction::ColorPicker => OverlayMode::ColorPicker,
        HotkeyAction::Ruler => OverlayMode::Ruler,
        _ => OverlayMode::Region,
```
- replace the beginning of `finish` (from its doc comment through `overlay::hide_all(app);`) with:
```rust
/// The open session if it is `session_id` (a stale overlay message does nothing).
fn take_session(app: &AppHandle, session_id: u64) -> Option<Session> {
    let state = app.state::<AppState>();
    let mut guard = lock(&state.session);
    match guard.take() {
        Some(s) if s.id == session_id => Some(s),
        other => {
            *guard = other;
            None
        }
    }
}

/// Overlay finished with `selection` for session `session_id`.
pub fn finish(app: &AppHandle, session_id: u64, selection: Selection) {
    let state = app.state::<AppState>();
    let Some(session) = take_session(app, session_id) else {
        return;
    };
    overlay::hide_all(app);
```
- inside `finish`'s closure, right after the `let frames = if frozen { … };` statement and before `let composed = session::compose(`, insert:
```rust
        if action == HotkeyAction::Ocr {
            // OCR mode: the text goes to the clipboard; nothing is saved or stored.
            let area = session::compose(
                &frames,
                &[],
                None,
                &selection,
                &settings.capture,
                OutputResolution::Native,
            )?;
            end(app);
            ocr::copy_text_of(app, &area.image);
            return Ok(());
        }
```
- add before `/// Esc in the overlay, or the overlay failed.`:
```rust
/// Colour-picker click in session `session_id`: copy the colour (the default
/// format, or the other one with `alternate`) and close the overlay.
pub fn pick_color(app: &AppHandle, session_id: u64, color: Rgb, alternate: bool) {
    if take_session(app, session_id).is_none() {
        return;
    }
    overlay::hide_all(app);
    end(app);
    let format = app.state::<AppState>().settings().capture.color_format;
    let format = if alternate { format.other() } else { format };
    let text = color.format(format);
    // Picked colours are not private (see Global Constraints).
    tracing::info!(color = %text, "colour picked");
    match app.clipboard().write_text(text.clone()) {
        Ok(()) => toast(app, &format!("Copied {text}")),
        Err(e) => {
            tracing::warn!(error = %e, "clipboard write failed");
            toast(app, "Could not copy to the clipboard.");
        }
    }
}
```

`finish` runs on the thread `overlay_finish` spawns, so OCR never blocks the IPC or main thread.

- [ ] **Step 4: Command, ACL, registration, tray, CLI**

`app/src/commands.rs` — add `use snapjaw_core::color::Rgb;` above `use snapjaw_core::hotkeys::HotkeyAction;` and, before `overlay_cancel`:
```rust
/// Colour-picker click: copy `color` (Shift held: the other format) and close.
#[tauri::command]
pub fn overlay_pick_color(app: AppHandle, session_id: u64, color: Rgb, alternate: bool) {
    std::thread::spawn(move || flow::pick_color(&app, session_id, color, alternate));
}
```

`app/src/lib.rs` — in `generate_handler!`, after `commands::overlay_cancel,` add `commands::overlay_pick_color,`.
`app/src/command_list.rs` — after `"overlay_cancel",` add `"overlay_pick_color",`.
`app/capabilities/overlay.json`:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "overlay",
  "description": "Capture overlays: events, focusing the overlay under the pointer, and the overlay's own commands (incl. the colour picker).",
  "windows": ["overlay-*"],
  "permissions": [
    "core:event:default",
    "core:window:allow-set-focus",
    "allow-overlay-init",
    "allow-overlay-ready",
    "allow-overlay-finish",
    "allow-overlay-cancel",
    "allow-overlay-pick-color"
  ]
}
```

`app/src/registration.rs` — `implemented`:
```rust
/// Actions this build can run. Pin (Task 6) and phase 3 (scrolling) add theirs here.
pub fn implemented(action: HotkeyAction) -> bool {
    match action {
        HotkeyAction::CaptureRegion
        | HotkeyAction::CaptureWindow
        | HotkeyAction::CaptureScreen
        | HotkeyAction::CaptureAllScreens
        | HotkeyAction::Ocr
        | HotkeyAction::ColorPicker
        | HotkeyAction::Ruler
        | HotkeyAction::OpenLast => true,
        // Until the History window exists the hotkey reports "Coming in a later version".
        HotkeyAction::OpenHistory => HISTORY_WINDOW_READY,
        _ => false,
    }
}
```
Tools stay unbound by default (no default shortcuts: fewer clashes with other apps); users bind them in Settings → Hotkeys or use the tray / CLI.

`app/src/tray.rs` — the capture list becomes 7 items:
```rust
const CAPTURES: [(&str, &str, HotkeyAction); 7] = [
    (
        "capture_region",
        "Capture Region",
        HotkeyAction::CaptureRegion,
    ),
    (
        "capture_window",
        "Capture Window",
        HotkeyAction::CaptureWindow,
    ),
    (
        "capture_screen",
        "Capture Screen",
        HotkeyAction::CaptureScreen,
    ),
    (
        "capture_all",
        "Capture All Screens",
        HotkeyAction::CaptureAllScreens,
    ),
    ("ocr", "Recognize Text", HotkeyAction::Ocr),
    ("color_picker", "Pick Color", HotkeyAction::ColorPicker),
    ("ruler", "Ruler", HotkeyAction::Ruler),
];
```

`app/src/cli.rs` — in `USAGE`, after the `capture all-screens` line add:
```text
  capture ocr           Select an area and copy its text
  capture color         Click a pixel and copy its colour
  capture ruler         Measure on screen
```
and in `capture_action`, after the `"all-screens" | "all"` arm:
```rust
        "ocr" | "text" => HotkeyAction::Ocr,
        "color" | "color-picker" | "colour" => HotkeyAction::ColorPicker,
        "ruler" => HotkeyAction::Ruler,
```

- [ ] **Step 5: Run the tests and commit**

```bash
pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```
Expected: all pass, including `session::tests::tool_modes_serialize_and_never_multi`, `registration::tests::tools_register_when_bound`, `acl_tests::*` (the new command is listed, registered and granted).

```bash
git add app
git commit -m "feat(app): Add OCR, colour picker and ruler overlay modes

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```
(The overlay UI learns the new modes in Task 5; do not launch the app between Tasks 4 and 5.)

---

### Task 5: Tool overlay modes — UI (OCR selection, colour loupe, ruler)

**Files:**
- Create: `ui/src/overlay/tools.ts`, `ui/src/overlay/tools.test.ts`, `ui/src/lib/i18n/overlay.en.ts`
- Modify: `ui/src/overlay/types.ts`, `ui/src/overlay/api.ts`, `ui/src/overlay/Overlay.svelte` (full replacement), `ui/src/lib/i18n/index.ts`

**Interfaces:**
- Consumes: Task 4 (`OverlayInit.mode` ∈ `ocr | color_picker | ruler`, `colorFormat`, `overlay_pick_color`).
- Produces (pure TS, `overlay/tools.ts`): `formatColor(Rgb, ColorFormat)` (same text as Rust), `otherFormat`, `imagePixel(cssPoint, imagePerCss, width, height)`, `constrain(a, b, shift)`, `measure(a, b, perCss)`, `rulerLabels(a, b, imagePerCss, units)` (`["W × H px · L px", "W × H pt · L pt" (macOS only)]`).
- Behaviour:
  - **OCR mode:** dimmed frozen screen, drag an area (loupe and size label as in region mode), release → `overlay_finish`; Enter finishes with the areas so far; Esc cancels. Hint at the top: "Select an area to copy its text · Esc cancels".
  - **Colour picker:** undimmed frozen screen; the loupe follows the pointer with the HEX and RGB values and a swatch; click (or Enter) copies the default format, Shift+click (Shift+Enter) the other one, then the overlay closes. Pixels are read from the frozen frame canvas (exact screen pixels, not the dimmed UI layer).
  - **Ruler:** undimmed; drag draws a line with end handles, the dashed bounding box and a label (frame pixels; points too on macOS). Shift keeps the line horizontal or vertical. Dragging again replaces the measurement; Esc closes. Each monitor's overlay measures on its own monitor.

- [ ] **Step 1: Failing tests**

Create `ui/src/overlay/tools.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { constrain, formatColor, imagePixel, measure, otherFormat, rulerLabels } from './tools';

describe('colour picker', () => {
  it('formats like the Rust side', () => {
    expect(formatColor({ r: 31, g: 111, b: 235 }, 'hex')).toBe('#1F6FEB');
    expect(formatColor({ r: 0, g: 0, b: 0 }, 'hex')).toBe('#000000');
    expect(formatColor({ r: 31, g: 111, b: 235 }, 'rgb')).toBe('rgb(31, 111, 235)');
    expect(otherFormat('hex')).toBe('rgb');
    expect(otherFormat('rgb')).toBe('hex');
  });

  it('maps CSS points to clamped image pixels', () => {
    expect(imagePixel({ x: 10.6, y: 3.2 }, 2, 100, 100)).toEqual({ x: 21, y: 6 });
    expect(imagePixel({ x: -4, y: 500 }, 2, 100, 100)).toEqual({ x: 0, y: 99 });
  });
});

describe('ruler', () => {
  it('measures box and line', () => {
    expect(measure({ x: 0, y: 0 }, { x: 30, y: -40 }, 1)).toEqual({ width: 30, height: 40, length: 50 });
    expect(measure({ x: 0, y: 0 }, { x: 30, y: 40 }, 2).length).toBe(100);
  });

  it('constrains with shift', () => {
    const a = { x: 10, y: 10 };
    expect(constrain(a, { x: 50, y: 20 }, true)).toEqual({ x: 50, y: 10 });
    expect(constrain(a, { x: 12, y: 60 }, true)).toEqual({ x: 10, y: 60 });
    expect(constrain(a, { x: 12, y: 60 }, false)).toEqual({ x: 12, y: 60 });
  });

  it('labels pixels everywhere and points on macOS', () => {
    const a = { x: 0, y: 0 };
    const b = { x: 30, y: 40 };
    expect(rulerLabels(a, b, 2, 'points')).toEqual(['60 × 80 px · 100 px', '30 × 40 pt · 50 pt']);
    expect(rulerLabels(a, b, 1.5, 'physical')).toEqual(['45 × 60 px · 75 px']);
  });
});
```

Run `pnpm test` — expected: fails (`./tools` does not exist).

- [ ] **Step 2: Helpers, types, API, strings**

Create `ui/src/overlay/tools.ts`:
```ts
// Pure helpers for the overlay tools (phase 2): colour picker and ruler.

import type { ColorFormat, Units } from './types';

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export interface CssPoint {
  x: number;
  y: number;
}

const hex2 = (n: number) => n.toString(16).toUpperCase().padStart(2, '0');

/** Same text as `snapjaw_core::color::Rgb::format` (what gets copied). */
export function formatColor(c: Rgb, format: ColorFormat): string {
  return format === 'hex' ? `#${hex2(c.r)}${hex2(c.g)}${hex2(c.b)}` : `rgb(${c.r}, ${c.g}, ${c.b})`;
}

export const otherFormat = (f: ColorFormat): ColorFormat => (f === 'hex' ? 'rgb' : 'hex');

/** Frame-image pixel under a CSS point, clamped into the image. */
export function imagePixel(p: CssPoint, imagePerCss: number, width: number, height: number): CssPoint {
  const clamp = (v: number, max: number) => Math.min(Math.max(Math.floor(v), 0), max - 1);
  return { x: clamp(p.x * imagePerCss, width), y: clamp(p.y * imagePerCss, height) };
}

/** With Shift, keep the drag horizontal or vertical (the longer direction wins). */
export function constrain(a: CssPoint, b: CssPoint, shift: boolean): CssPoint {
  if (!shift) return b;
  return Math.abs(b.x - a.x) >= Math.abs(b.y - a.y) ? { x: b.x, y: a.y } : { x: a.x, y: b.y };
}

export interface Measure {
  width: number;
  height: number;
  length: number;
}

/** Size of the box spanned by `a`–`b` and the length of the line, in units of `perCss` per CSS pixel. */
export function measure(a: CssPoint, b: CssPoint, perCss: number): Measure {
  const width = Math.abs(b.x - a.x) * perCss;
  const height = Math.abs(b.y - a.y) * perCss;
  return { width, height, length: Math.hypot(width, height) };
}

const fmt = (m: Measure, unit: string) =>
  `${Math.round(m.width)} × ${Math.round(m.height)} ${unit} · ${Math.round(m.length)} ${unit}`;

/**
 * Ruler label lines. Pixels are frame (physical) pixels; on macOS, where one CSS
 * pixel is one point, a second line gives points.
 */
export function rulerLabels(a: CssPoint, b: CssPoint, imagePerCss: number, units: Units): string[] {
  const lines = [fmt(measure(a, b, imagePerCss), 'px')];
  if (units === 'points') lines.push(fmt(measure(a, b, 1), 'pt'));
  return lines;
}
```

`ui/src/overlay/types.ts` — replace the `OverlayMode` line with:
```ts
export type OverlayMode = 'region' | 'window' | 'screen' | 'ocr' | 'color_picker' | 'ruler';
export type ColorFormat = 'hex' | 'rgb';
```
and in `OverlayInit`, after `magnifierZoom: number;` add `colorFormat: ColorFormat;`.

`ui/src/overlay/api.ts` — add `import type { Rgb } from './tools';` above the `./types` import and, after `overlayCancel`:
```ts
export const overlayPickColor = (sessionId: number, color: Rgb, alternate: boolean) =>
  invoke<void>('overlay_pick_color', { sessionId, color, alternate });
```

Create `ui/src/lib/i18n/overlay.en.ts`:
```ts
export const overlay = {
  'overlay.hint.ocr': 'Select an area to copy its text · Esc cancels',
  'overlay.hint.color_picker': 'Click to copy the color · Shift+click copies {other} · Esc cancels',
  'overlay.hint.ruler': 'Drag to measure · Shift keeps the line straight · Esc closes',
  'overlay.format.hex': 'HEX',
  'overlay.format.rgb': 'RGB',
} as const;
```

`ui/src/lib/i18n/index.ts` — add `import { overlay } from './overlay.en';` after the `editor` import and spread it: `const en = { ...common, ...editor, ...overlay, ...preview, ...settings, ...welcome } as const;`

- [ ] **Step 3: Overlay component**

Replace `ui/src/overlay/Overlay.svelte` with the version below. Compared with the current file it: adds `selectsAreas` (region and OCR share the region state machine); skips the dimming for the colour picker and ruler; draws the colour loupe (`pixelAt` reads the frame canvas, created with `willReadFrequently` in colour-picker mode), the ruler (`drawRuler`) and a top hint for the three tools; `pickColor` sends `overlay_pick_color`; and keeps every region/window/screen behaviour (multi-capture, mirrored areas, Enter/Esc) unchanged.
```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { t, type StringKey } from '../lib/i18n';
  import { cssToDesktop, desktopRectToCss, hit, unitsPerCss, type Frame, type Point } from './coords';
  import { confirm, initial, move, press, release, visible, type RegionState } from './selection';
  import { loupeSource, sizeLabel } from './loupe';
  import { constrain, formatColor, imagePixel, otherFormat, rulerLabels, type CssPoint, type Rgb } from './tools';
  import {
    focusSelf,
    onAreas,
    onStart,
    overlayCancel,
    overlayFinish,
    overlayInit,
    overlayPickColor,
    overlayReady,
    shareAreas,
    type SharedAreas,
  } from './api';
  import type { OverlayInit, Rect, Selection } from './types';

  const LOUPE_CSS = 120;
  const ACCENT = '#1f6feb';

  let frameCanvas = $state<HTMLCanvasElement>();
  let uiCanvas = $state<HTMLCanvasElement>();

  // Imperative drawing state (not rendered by Svelte).
  let init: OverlayInit | null = null;
  let frame: Frame = { originX: 0, originY: 0, unitsPerCss: 1 };
  let region: RegionState = initial(false);
  let others = new Map<number, SharedAreas>();
  let cursor: Point | null = null;
  let cursorCss: { x: number; y: number } | null = null;
  let finishing = false;
  // Ruler: the measured line in CSS pixels of this overlay.
  let ruler: { from: CssPoint; to: CssPoint; dragging: boolean } | null = null;

  /** Region-like modes select areas with the region state machine. */
  const selectsAreas = (i: OverlayInit) => i.mode === 'region' || i.mode === 'ocr';

  async function start() {
    const next = await overlayInit();
    if (!next) return;
    init = next;
    finishing = false;
    region = initial(next.multi);
    others = new Map();
    cursor = null;
    cursorCss = null;
    ruler = null;
    frame = {
      originX: next.bounds.x,
      originY: next.bounds.y,
      unitsPerCss: unitsPerCss(next.units, window.devicePixelRatio),
    };
    if (!(await drawFrame(next))) {
      await overlayCancel();
      return;
    }
    draw();
    await overlayReady(next.sessionId);
  }

  async function drawFrame(i: OverlayInit): Promise<boolean> {
    const canvas = frameCanvas!;
    const ctx = canvas.getContext('2d', { willReadFrequently: i.mode === 'color_picker' })!;
    canvas.width = i.imageWidth;
    canvas.height = i.imageHeight;
    if (!i.frameUrl) {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      return true; // freeze off: the live desktop shows through
    }
    try {
      const response = await fetch(i.frameUrl);
      const bytes = await response.arrayBuffer();
      ctx.putImageData(new ImageData(new Uint8ClampedArray(bytes), i.imageWidth, i.imageHeight), 0, 0);
      return true;
    } catch {
      return false;
    }
  }

  function othersAreas(): Rect[] {
    return [...others.values()].flatMap((o) => o.areas);
  }

  function highlights(i: OverlayInit): Rect[] {
    switch (i.mode) {
      case 'region':
      case 'ocr': {
        const mirrored = [...others.values()].flatMap((o) => (o.drag ? [...o.areas, o.drag] : o.areas));
        return [...mirrored, ...visible(region)];
      }
      case 'window': {
        const w = cursor ? hit(i.windows, cursor) : undefined;
        return w ? [w] : [];
      }
      case 'screen': {
        const m = cursor ? hit(i.monitors, cursor) : undefined;
        return m ? [m] : [];
      }
      case 'color_picker':
      case 'ruler':
        return [];
    }
  }

  function pixelAt(i: OverlayInit, x: number, y: number): Rgb {
    const p = imagePixel({ x, y }, i.imageWidth / window.innerWidth, i.imageWidth, i.imageHeight);
    const d = frameCanvas!.getContext('2d', { willReadFrequently: true })!.getImageData(p.x, p.y, 1, 1).data;
    return { r: d[0], g: d[1], b: d[2] };
  }

  function draw() {
    const canvas = uiCanvas;
    if (!canvas) return;
    const dpr = window.devicePixelRatio;
    const w = window.innerWidth;
    const h = window.innerHeight;
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    const ctx = canvas.getContext('2d')!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    if (!init) return;

    // The colour picker and ruler look at the screen as it is: no dimming.
    if (init.mode !== 'color_picker' && init.mode !== 'ruler') {
      ctx.fillStyle = 'rgba(0, 0, 0, 0.35)';
      ctx.fillRect(0, 0, w, h);
    }
    const rects = highlights(init);
    for (const r of rects) {
      const c = desktopRectToCss(frame, r);
      ctx.clearRect(c.x, c.y, c.width, c.height);
      ctx.strokeStyle = ACCENT;
      ctx.lineWidth = 2;
      ctx.strokeRect(c.x + 1, c.y + 1, Math.max(0, c.width - 2), Math.max(0, c.height - 2));
    }
    const last = rects.at(-1);
    if (selectsAreas(init) && last) {
      const c = desktopRectToCss(frame, last);
      const scale = init.imageWidth / init.bounds.width;
      drawLabel(ctx, sizeLabel(last.width, last.height, scale), c.x, Math.max(0, c.y - 26));
    }
    if (init.mode === 'ruler' && ruler) drawRuler(ctx, init, ruler.from, ruler.to);
    if (cursorCss && cursor && init.frameUrl) {
      if (selectsAreas(init)) {
        drawLoupe(ctx, init, cursorCss.x, cursorCss.y, [`${cursor.x}, ${cursor.y}`]);
      } else if (init.mode === 'color_picker') {
        const c = pixelAt(init, cursorCss.x, cursorCss.y);
        drawLoupe(ctx, init, cursorCss.x, cursorCss.y, [formatColor(c, 'hex'), formatColor(c, 'rgb')], c);
      }
    }
    if (init.mode === 'ocr' || init.mode === 'color_picker' || init.mode === 'ruler') {
      const other = t(`overlay.format.${otherFormat(init.colorFormat)}` as StringKey);
      const hint = t(`overlay.hint.${init.mode}` as StringKey, { other });
      ctx.font = '13px system-ui, sans-serif';
      const width = ctx.measureText(hint).width + 12;
      drawLabel(ctx, hint, (w - width) / 2, 12);
    }
  }

  function drawLabel(ctx: CanvasRenderingContext2D, text: string, x: number, y: number) {
    ctx.font = '12px system-ui, sans-serif';
    const width = ctx.measureText(text).width + 12;
    ctx.fillStyle = 'rgba(0, 0, 0, 0.75)';
    ctx.fillRect(x, y, width, 22);
    ctx.fillStyle = '#ffffff';
    ctx.fillText(text, x + 6, y + 15);
  }

  function drawLoupe(
    ctx: CanvasRenderingContext2D,
    i: OverlayInit,
    x: number,
    y: number,
    labels: string[],
    swatch?: Rgb,
  ) {
    const imagePerCss = i.imageWidth / window.innerWidth;
    const src = loupeSource(x, y, imagePerCss, i.magnifierZoom, LOUPE_CSS, window.devicePixelRatio);
    const below = labels.length * 26;
    // Keep the loupe on screen: flip to the other side near the right/bottom edges.
    const lx = x + 20 + LOUPE_CSS > window.innerWidth ? x - 20 - LOUPE_CSS : x + 20;
    const ly = y + 20 + LOUPE_CSS + below > window.innerHeight ? y - 20 - LOUPE_CSS - below : y + 20;
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(frameCanvas!, src.sx, src.sy, src.sw, src.sh, lx, ly, LOUPE_CSS, LOUPE_CSS);
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = 2;
    ctx.strokeRect(lx, ly, LOUPE_CSS, LOUPE_CSS);
    ctx.strokeStyle = ACCENT;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(lx + LOUPE_CSS / 2, ly);
    ctx.lineTo(lx + LOUPE_CSS / 2, ly + LOUPE_CSS);
    ctx.moveTo(lx, ly + LOUPE_CSS / 2);
    ctx.lineTo(lx + LOUPE_CSS, ly + LOUPE_CSS / 2);
    ctx.stroke();
    labels.forEach((text, n) => drawLabel(ctx, text, lx, ly + LOUPE_CSS + 4 + n * 26));
    if (swatch) {
      ctx.fillStyle = `rgb(${swatch.r}, ${swatch.g}, ${swatch.b})`;
      ctx.fillRect(lx + LOUPE_CSS - 22, ly + LOUPE_CSS + 4, 22, 22);
      ctx.strokeStyle = '#ffffff';
      ctx.strokeRect(lx + LOUPE_CSS - 22, ly + LOUPE_CSS + 4, 22, 22);
    }
  }

  function drawRuler(ctx: CanvasRenderingContext2D, i: OverlayInit, a: CssPoint, b: CssPoint) {
    ctx.strokeStyle = 'rgba(31, 111, 235, 0.6)';
    ctx.setLineDash([4, 4]);
    ctx.lineWidth = 1;
    ctx.strokeRect(Math.min(a.x, b.x) + 0.5, Math.min(a.y, b.y) + 0.5, Math.abs(b.x - a.x), Math.abs(b.y - a.y));
    ctx.setLineDash([]);
    ctx.strokeStyle = ACCENT;
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
    ctx.stroke();
    for (const p of [a, b]) {
      ctx.fillStyle = ACCENT;
      ctx.fillRect(p.x - 3, p.y - 3, 6, 6);
    }
    const lines = rulerLabels(a, b, i.imageWidth / window.innerWidth, i.units);
    const lx = Math.min(Math.max(b.x + 12, 0), window.innerWidth - 220);
    const ly = Math.min(Math.max(b.y + 12, 0), window.innerHeight - lines.length * 26);
    lines.forEach((text, n) => drawLabel(ctx, text, lx, ly + n * 26));
  }

  function share() {
    if (!init) return;
    const drag = region.drag;
    void shareAreas({
      sessionId: init.sessionId,
      monitorId: init.monitorId,
      areas: region.areas,
      drag: drag ? visible(region).at(-1)! : null,
    });
  }

  function finish(selection: Selection) {
    if (!init || finishing) return;
    finishing = true;
    const sessionId = init.sessionId;
    init = null;
    draw();
    void overlayFinish(sessionId, selection);
  }

  function pickColor(i: OverlayInit, x: number, y: number, alternate: boolean) {
    if (finishing) return;
    finishing = true;
    const color = pixelAt(i, x, y);
    init = null;
    draw();
    void overlayPickColor(i.sessionId, color, alternate);
  }

  function cancel() {
    init = null;
    draw();
    void overlayCancel();
  }

  function at(e: PointerEvent): Point {
    return cssToDesktop(frame, e.clientX, e.clientY);
  }

  function onDown(e: PointerEvent) {
    if (!init || e.button !== 0) return;
    uiCanvas!.setPointerCapture(e.pointerId);
    if (selectsAreas(init)) region = press(region, at(e), e.shiftKey);
    if (init.mode === 'ruler') {
      const p = { x: e.clientX, y: e.clientY };
      ruler = { from: p, to: p, dragging: true };
    }
    draw();
  }

  function onMove(e: PointerEvent) {
    if (!init) return;
    cursor = at(e);
    cursorCss = { x: e.clientX, y: e.clientY };
    if (selectsAreas(init) && region.drag) {
      region = move(region, cursor);
      share();
    }
    if (init.mode === 'ruler' && ruler?.dragging) {
      ruler = { ...ruler, to: constrain(ruler.from, cursorCss, e.shiftKey) };
    }
    draw();
  }

  function onUp(e: PointerEvent) {
    if (!init || e.button !== 0) return;
    const p = at(e);
    if (selectsAreas(init)) {
      const step = release(move(region, p));
      region = step.state;
      share();
      if (step.done) finish({ kind: 'areas', rects: [...othersAreas(), ...step.done] });
    } else if (init.mode === 'window') {
      const w = hit(init.windows, p);
      if (w) finish({ kind: 'window', id: w.id });
    } else if (init.mode === 'screen') {
      const m = hit(init.monitors, p);
      if (m) finish({ kind: 'screen', monitor_id: m.id });
    } else if (init.mode === 'color_picker') {
      pickColor(init, e.clientX, e.clientY, e.shiftKey);
    } else if (init.mode === 'ruler' && ruler) {
      ruler = { ...ruler, to: constrain(ruler.from, { x: e.clientX, y: e.clientY }, e.shiftKey), dragging: false };
    }
    draw();
  }

  function onKey(e: KeyboardEvent) {
    if (!init) return;
    if (e.key === 'Escape') {
      cancel();
    } else if (e.key === 'Enter') {
      if (selectsAreas(init)) {
        const own = confirm(region) ?? [];
        const all = [...othersAreas(), ...own];
        if (all.length > 0) finish({ kind: 'areas', rects: all });
      } else if (init.mode === 'window') {
        const w = cursor ? hit(init.windows, cursor) : undefined;
        if (w) finish({ kind: 'window', id: w.id });
      } else if (init.mode === 'screen') {
        const m = cursor ? hit(init.monitors, cursor) : undefined;
        if (m) finish({ kind: 'screen', monitor_id: m.id });
      } else if (init.mode === 'color_picker' && cursorCss) {
        pickColor(init, cursorCss.x, cursorCss.y, e.shiftKey);
      }
    }
  }

  onMount(() => {
    const unlisten = [
      onStart(() => void start()),
      onAreas((p) => {
        if (init && p.sessionId === init.sessionId && p.monitorId !== init.monitorId) {
          others.set(p.monitorId, p);
          draw();
        }
      }),
    ];
    void start();
    return () => unlisten.forEach((u) => void u.then((f) => f()));
  });
</script>

<svelte:window onkeydown={onKey} />

<canvas bind:this={frameCanvas} class="frame"></canvas>
<canvas
  bind:this={uiCanvas}
  class="ui"
  onpointerdown={onDown}
  onpointermove={onMove}
  onpointerup={onUp}
  onpointerenter={() => void focusSelf()}
></canvas>

<style>
  canvas {
    position: fixed;
    inset: 0;
    width: 100vw;
    height: 100vh;
    display: block;
  }
</style>
```

- [ ] **Step 4: Checks and commit**

```bash
pnpm check && pnpm test && pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```
Expected: `overlay/tools.test.ts` passes (5 tests); no Svelte compiler warnings from `pnpm build`.
```bash
git add ui/src
git commit -m "feat(overlay): Add OCR, colour picker and ruler modes to the overlay

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 5: OWNER RUN — OCR, colour picker, ruler on macOS**

Ask the owner to run `scripts/dev-bundle.sh --open` from the repo root (tesseract not needed on macOS), then check and report pass/fail per item:
1. Tray → **Recognize Text**: the screen freezes dimmed with the hint at the top. Drag over a paragraph (e.g. this plan in an editor): the overlay closes and a toast says "Copied N characters of text." Paste into TextEdit: the text matches, line by line. Esc instead of dragging cancels cleanly.
2. Recognize Text over an empty area (plain wallpaper): toast "No text found in that area."; the clipboard is unchanged.
3. Tray → **Pick Color**: the screen freezes *without* dimming; a loupe follows the pointer showing `#RRGGBB`, `rgb(r, g, b)` and a swatch. Click a known colour (e.g. a pure red pixel in an image): toast "Copied #FF0000"; paste shows `#FF0000`. Repeat with **Shift+click**: the clipboard gets `rgb(255, 0, 0)`.
4. Tray → **Ruler**: drag across a window: a blue line, a dashed box and a label like `1200 × 340 px · 1247 px` plus a `pt` line (on a Retina screen the px values are twice the pt values). Hold Shift while dragging: the line snaps horizontal/vertical. Drag again: the old measurement is replaced. Esc closes.
5. With two monitors: each tool works on the second monitor too (the hint shows on every monitor).
6. In Settings → Hotkeys, bind **Recognize text (OCR)** to e.g. ⌥⇧O and press it: same as item 1 (the row no longer says "Coming in a later version" once saved).
7. Terminal: `target/debug/bundle/macos/SnapJaw.app/Contents/MacOS/snapjaw capture color` starts the colour picker in the running app.
8. Editor OCR: ⌥⇧1, drag a region with text → in the editor's side panel click **Recognize text**: the text appears, editable, **Copy text** copies it. Crop part of the image with the crop tool, recognise again: only the cropped part's text. (History search over this text is checked once the History window ships.)
9. `~/Library/Logs/org.snapjaw.desktop/snapjaw.log` has `text recognized` lines with width/height/ms/chars and `colour picked` lines with the colour — **no recognised text anywhere**.

---

### Task 6: Pin windows — backend, "Pin" after-capture, "Pin last capture", editor Pin command

**Files:**
- Create: `app/src/pin.rs`, `app/capabilities/pin.json`
- Modify: `app/src/state.rs`, `app/src/session.rs`, `app/src/flow.rs`, `app/src/lib.rs`, `app/src/command_list.rs`, `app/src/acl_tests.rs`, `app/capabilities/editor.json`, `app/src/registration.rs`, `app/src/actions.rs`, `app/src/tray.rs`

**Interfaces:**
- Consumes: `docs::Docs`, `media::{doc_path, url}`, `overlay::place`, `editor::{show, open_history_item, doc_id_of}`, `clip::png_body`, `output_files::decode_png`, `work::blocking`.
- Produces:
  - `session::Composed.source: Option<Rect>` and `state::Delivered.source: Option<Rect>` (desktop units): the area of a single-area capture or the window of a window capture; `None` for multi-area, screen and all-screens.
  - `pin::open_delivered(&AppHandle, &Delivered)` — the `AfterCaptureHandlers.pin` handler: the "Pin" after-capture action no longer falls back to Instant. With a `source` the pin opens exactly over the captured spot (pinned in place); otherwise centred on the monitor under the pointer, shrunk to at most 80 % of its work area.
  - `pin::open_image(&AppHandle, RgbaImage, Option<i64>, String)`, `pin::pin_last(&AppHandle)` (newest history item, original image, decoded off-thread).
  - Window `pin-<doc id>` (page `pin.html`, Task 7): borderless, transparent, shadowed, always on top, not in the taskbar, accepts the first click.
  - Commands, pin windows only: `pin_init() -> { imageUrl, width, height, zoom } | null`; `pin_zoom(zoom: f64) -> f64` (resize to zoom × natural size around the centre, clamped to a 32 px short side … 8×; returns the zoom used); `pin_edit()` (async: opens the history item — with its annotations — in the editor, or a new editor doc when history is off; the pin stays); `pin_close()` (async: destroys the window; its doc is freed on `Destroyed`).
  - Command, editor windows only: `editor_pin(<PNG raw body>)` (async: pins the flattened image, keeping the history link).
  - `registration::implemented(PinLast) == true`; `actions::run(PinLast)` → `pin::pin_last`; tray item "Pin Last Capture".
- Pure helpers (tested): `pin::{label, doc_id_of, fit_zoom, clamp_zoom, keep_centre}`.

- [ ] **Step 1: Source rectangle (tests first)**

In `app/src/session.rs` tests, add to `single_area_is_region_and_several_are_multi`:
after `assert_eq!(c.app.as_deref(), Some("Terminal"));` → `assert_eq!(c.source, Some(Rect::new(0, 0, 10, 10)));`, and after `assert_eq!(c.mode, CaptureMode::Multi);` → `assert_eq!(c.source, None);`.
In `window_uses_its_bounds_and_app`, after `assert_eq!(c.app.as_deref(), Some("Safari"));` → `assert_eq!(c.source, Some(Rect::new(10, 10, 20, 10)));`.

Then in `app/src/session.rs` add the field:
```rust
/// Composed result plus the name inputs.
pub struct Composed {
    pub image: RgbaImage,
    pub mode: CaptureMode,
    pub app: Option<String>,
    /// Where a single area or window was on the desktop (desktop units), so a pin
    /// can open in place. `None` for multi-area, screen and all-screens captures.
    pub source: Option<Rect>,
}
```
and set it in `compose`: `source: Some(*one)` for the single area, `source: None` for multi-area, `source: Some(w.bounds)` for the window, `source: None` for screen and all screens.

In `app/src/state.rs`: add `use snapjaw_core::geometry::Rect;` above `use snapjaw_core::history::HistoryStore;` and the field
```rust
    /// Desktop rectangle of a single area or window (pins open there).
    pub source: Option<Rect>,
```
at the end of `struct Delivered`.

In `app/src/flow.rs` `deliver_capture`: after `let steps = dispatch::steps(…);` add `let source = composed.source;` and pass `source,` after `file_stem: stem,` in the `Delivered { … }` literal.

- [ ] **Step 2: Pin module (tests included)**

Create `app/src/pin.rs`:
```rust
//! Pin windows (spec §4): a borderless, always-on-top window showing one image.
//! Drag to move, scroll to resize (around the centre), opacity slider, double-click
//! opens the editor, Esc closes. Each pin is a doc (`docs.rs`) shown through the
//! `snapjaw://` scheme; its window is `pin-<doc id>`.

use crate::clip::png_body;
use crate::coords::Units;
use crate::docs::{Doc, Docs};
use crate::editor;
use crate::flow;
use crate::media::{self, Part};
use crate::output_files;
use crate::overlay;
use crate::state::{AppState, Delivered, lock};
use crate::work;
use image::RgbaImage;
use serde::Serialize;
use snapjaw_core::geometry::Rect;
use snapjaw_core::history::ListFilter;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::ipc::Request;
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

pub const LABEL_PREFIX: &str = "pin-";
/// A new pin covers at most this share of its monitor's work area.
pub const MAX_SHARE: f64 = 0.8;
/// Smallest pin side, in logical pixels.
pub const MIN_SIDE: f64 = 32.0;
/// Largest zoom relative to the pin's natural size.
pub const MAX_ZOOM: f64 = 8.0;

pub fn label(doc_id: u64) -> String {
    format!("{LABEL_PREFIX}{doc_id}")
}

pub fn doc_id_of(label: &str) -> Option<u64> {
    label.strip_prefix(LABEL_PREFIX)?.parse().ok()
}

/// Zoom at which `natural` (logical size) fits in `share` of `area`; never above 1.
pub fn fit_zoom(natural: (f64, f64), area: (f64, f64), share: f64) -> f64 {
    let z = (area.0 * share / natural.0).min(area.1 * share / natural.1);
    if z.is_finite() { z.min(1.0) } else { 1.0 }
}

/// Keep the short side at least `MIN_SIDE` and the zoom at most `MAX_ZOOM`.
pub fn clamp_zoom(zoom: f64, natural: (f64, f64)) -> f64 {
    let short = natural.0.min(natural.1).max(1.0);
    let min = (MIN_SIDE / short).min(1.0);
    if zoom.is_finite() {
        zoom.clamp(min, MAX_ZOOM)
    } else {
        1.0
    }
}

/// Top-left that keeps the centre of `pos`/`size` when the size becomes `new_size`.
pub fn keep_centre(pos: (f64, f64), size: (f64, f64), new_size: (f64, f64)) -> (f64, f64) {
    (
        pos.0 + (size.0 - new_size.0) / 2.0,
        pos.1 + (size.1 - new_size.1) / 2.0,
    )
}

/// Natural (zoom 1) logical size of each open pin, by doc id.
#[derive(Default)]
pub struct Pins(Mutex<HashMap<u64, (f64, f64)>>);

/// After-capture handler for "Pin" (registered in `lib.rs`).
pub fn open_delivered(app: &AppHandle, delivered: &Delivered) {
    let doc = Doc::new(
        Arc::new(delivered.image.clone()),
        delivered.history_id,
        delivered.file_stem.clone(),
    );
    open_or_report(app, doc, delivered.source);
}

fn open_or_report(app: &AppHandle, doc: Doc, source: Option<Rect>) {
    let id = app.state::<Docs>().insert(doc);
    if let Err(e) = open(app, id, source) {
        tracing::warn!(error = %e, "pin window could not be opened");
        if let Some(window) = app.get_webview_window(&label(id)) {
            let _ = window.destroy();
        }
        app.state::<Docs>().remove(id);
        flow::toast(app, "The pin could not be opened.");
    }
}

/// Pin `image` (from the editor or history) centred on the monitor under the cursor.
pub fn open_image(app: &AppHandle, image: RgbaImage, history_id: Option<i64>, file_stem: String) {
    open_or_report(app, Doc::new(Arc::new(image), history_id, file_stem), None);
}

/// "Pin last capture": the newest history item (its original image).
pub fn pin_last(app: &AppHandle) {
    let newest = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        guard
            .as_ref()
            .and_then(|store| {
                store
                    .list(&ListFilter {
                        limit: 1,
                        ..ListFilter::default()
                    })
                    .ok()
            })
            .and_then(|records| records.into_iter().next())
    };
    let Some(record) = newest else {
        flow::toast(app, "There is no capture in history yet.");
        return;
    };
    let app = app.clone();
    // Decoding a large PNG takes a moment; keep it off the caller's thread.
    std::thread::spawn(move || match image::open(&record.image_path) {
        Ok(img) => {
            let stem = record
                .image_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("snapjaw")
                .to_string();
            open_image(&app, img.to_rgba8(), Some(record.id), stem);
        }
        Err(e) => {
            tracing::warn!(error = %e, "history image could not be read");
            flow::toast(&app, "That capture could not be opened.");
        }
    });
}

fn build(app: &AppHandle, id: u64) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, label(id), WebviewUrl::App("pin.html".into()))
        .title("SnapJaw Pin")
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .accept_first_mouse(true)
        .focused(true)
        .visible(false)
        .build()
}

/// Create the pin window for doc `id`: over `source` (desktop units) when known,
/// else centred on the monitor under the cursor and fitted to it.
fn open(app: &AppHandle, id: u64, source: Option<Rect>) -> tauri::Result<()> {
    let (width, height) = app
        .state::<Docs>()
        .with(id, |d| d.image.dimensions())
        .ok_or(tauri::Error::WindowNotFound)?;
    let window = build(app, id)?;
    let natural = match source {
        Some(rect) => {
            overlay::place(&window, rect, Units::current())?;
            let scale = window.scale_factor()?;
            let size = window.inner_size()?.to_logical::<f64>(scale);
            (size.width, size.height)
        }
        None => centre_on_cursor_monitor(app, &window, (width, height))?,
    };
    lock(&app.state::<Pins>().0).insert(id, natural);
    let app_for_events = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            lock(&app_for_events.state::<Pins>().0).remove(&id);
            app_for_events.state::<Docs>().remove(id);
        }
    });
    window.show()?;
    window.set_focus()?;
    tracing::info!(width, height, in_place = source.is_some(), "pin opened");
    Ok(())
}

/// Natural size = image pixels at the monitor's scale; shrunk to fit.
fn centre_on_cursor_monitor(
    app: &AppHandle,
    window: &WebviewWindow,
    pixels: (u32, u32),
) -> tauri::Result<(f64, f64)> {
    let cursor = app.cursor_position()?;
    let monitor = match app.monitor_from_point(cursor.x, cursor.y)? {
        Some(m) => Some(m),
        None => app.primary_monitor()?,
    };
    let Some(monitor) = monitor else {
        let natural = (f64::from(pixels.0), f64::from(pixels.1));
        window.set_size(LogicalSize::new(natural.0, natural.1))?;
        return Ok(natural);
    };
    let scale = monitor.scale_factor();
    let natural = (f64::from(pixels.0) / scale, f64::from(pixels.1) / scale);
    let area = monitor.work_area();
    let area_logical = (
        f64::from(area.size.width) / scale,
        f64::from(area.size.height) / scale,
    );
    let zoom = fit_zoom(natural, area_logical, MAX_SHARE);
    let size = (natural.0 * zoom, natural.1 * zoom);
    let (x, y) = keep_centre(
        (f64::from(area.position.x), f64::from(area.position.y)),
        (f64::from(area.size.width), f64::from(area.size.height)),
        (size.0 * scale, size.1 * scale),
    );
    window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32))?;
    window.set_size(LogicalSize::new(size.0, size.1))?;
    Ok(natural)
}

fn pin_id(window: &WebviewWindow) -> Result<u64, String> {
    doc_id_of(window.label()).ok_or_else(|| "Not a pin window.".to_string())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinInit {
    pub image_url: String,
    pub width: u32,
    pub height: u32,
    /// Current zoom relative to the natural size (below 1 when fitted to the screen).
    pub zoom: f64,
}

#[tauri::command]
pub fn pin_init(window: WebviewWindow, app: AppHandle) -> Option<PinInit> {
    let id = doc_id_of(window.label())?;
    let (width, height) = app.state::<Docs>().with(id, |d| d.image.dimensions())?;
    let natural = *lock(&app.state::<Pins>().0).get(&id)?;
    let scale = window.scale_factor().ok()?;
    let size = window.inner_size().ok()?.to_logical::<f64>(scale);
    Some(PinInit {
        image_url: media::url(cfg!(windows), &media::doc_path(id, Part::Image)),
        width,
        height,
        zoom: size.width / natural.0,
    })
}

/// Resize to `zoom` × the natural size, keeping the centre. Returns the zoom used.
#[tauri::command]
pub fn pin_zoom(window: WebviewWindow, app: AppHandle, zoom: f64) -> Result<f64, String> {
    let id = pin_id(&window)?;
    let natural = *lock(&app.state::<Pins>().0)
        .get(&id)
        .ok_or("This pin is closed.")?;
    let zoom = clamp_zoom(zoom, natural);
    let resize = || -> tauri::Result<()> {
        let scale = window.scale_factor()?;
        let pos = window.outer_position()?;
        let size = window.outer_size()?;
        let new = (natural.0 * zoom, natural.1 * zoom);
        let (x, y) = keep_centre(
            (f64::from(pos.x), f64::from(pos.y)),
            (f64::from(size.width), f64::from(size.height)),
            (new.0 * scale, new.1 * scale),
        );
        window.set_size(LogicalSize::new(new.0, new.1))?;
        window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32))
    };
    resize().map_err(|e| {
        tracing::warn!(error = %e, "pin could not be resized");
        "The pin could not be resized.".to_string()
    })?;
    Ok(zoom)
}

/// Double-click: open the capture in the editor (the history item with its
/// annotations when there is one). The pin stays open.
#[tauri::command]
pub async fn pin_edit(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    let id = pin_id(&window)?;
    let (image, history_id, stem) = app
        .state::<Docs>()
        .with(id, |d| {
            (Arc::clone(&d.image), d.history_id, d.file_stem.clone())
        })
        .ok_or("This pin is closed.")?;
    match history_id {
        Some(hid) => editor::open_history_item(&app, hid),
        None => {
            let doc_id = app.state::<Docs>().insert(Doc::new(image, None, stem));
            if let Err(e) = editor::show(&app, doc_id) {
                tracing::warn!(error = %e, "editor window could not be opened");
                app.state::<Docs>().remove(doc_id);
                return Err("The editor could not be opened.".into());
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn pin_close(window: WebviewWindow) -> Result<(), String> {
    pin_id(&window)?;
    window.destroy().map_err(|e| e.to_string())
}

/// The editor's Pin button: pin the flattened image (PNG bytes as the raw body).
#[tauri::command]
pub async fn editor_pin(
    window: WebviewWindow,
    app: AppHandle,
    request: Request<'_>,
) -> Result<(), String> {
    let id = editor::doc_id_of(window.label()).ok_or("Not an editor window.")?;
    let png = png_body(&request)?;
    let (history_id, stem) = app
        .state::<Docs>()
        .with(id, |d| (d.history_id, d.file_stem.clone()))
        .ok_or("This capture is no longer open.")?;
    let image = work::blocking(move || {
        output_files::decode_png(&png).map_err(|e| {
            tracing::warn!(error = %e, "editor image could not be decoded");
            "The image could not be prepared.".to_string()
        })
    })
    .await?;
    open_image(&app, image, history_id, stem);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip() {
        assert_eq!(label(7), "pin-7");
        assert_eq!(doc_id_of("pin-7"), Some(7));
        assert_eq!(doc_id_of("pin-x"), None);
        assert_eq!(doc_id_of("editor-7"), None);
    }

    #[test]
    fn fit_zoom_shrinks_big_images_only() {
        assert_eq!(fit_zoom((400.0, 300.0), (1000.0, 800.0), 0.8), 1.0);
        assert_eq!(fit_zoom((2000.0, 500.0), (1000.0, 800.0), 0.8), 0.4);
        assert_eq!(fit_zoom((500.0, 2000.0), (1000.0, 800.0), 0.8), 0.32);
        assert_eq!(fit_zoom((0.0, 0.0), (1000.0, 800.0), 0.8), 1.0);
    }

    #[test]
    fn clamp_zoom_limits() {
        assert_eq!(clamp_zoom(20.0, (100.0, 50.0)), MAX_ZOOM);
        assert_eq!(clamp_zoom(0.01, (100.0, 50.0)), MIN_SIDE / 50.0);
        assert_eq!(
            clamp_zoom(0.01, (20.0, 10.0)),
            1.0,
            "tiny pins never shrink"
        );
        assert_eq!(clamp_zoom(f64::NAN, (100.0, 50.0)), 1.0);
        assert_eq!(clamp_zoom(1.5, (100.0, 50.0)), 1.5);
    }

    #[test]
    fn keep_centre_moves_by_half_the_change() {
        assert_eq!(
            keep_centre((100.0, 100.0), (200.0, 100.0), (400.0, 200.0)),
            (0.0, 50.0)
        );
        assert_eq!(
            keep_centre((0.0, 0.0), (200.0, 100.0), (100.0, 50.0)),
            (50.0, 25.0)
        );
    }
}
```

Notes:
- Placement with a source uses `overlay::place`, which already maps desktop units to Tauri coordinates per platform (points on macOS, physical pixels elsewhere); the natural (zoom 1) size is read back from the window, so a Native-resolution Retina capture is shown at its real on-screen size.
- `pin_zoom` is a sync command (it creates no window); `pin_edit`, `pin_close` and `editor_pin` are async (window creation/destruction, PNG decoding on the blocking pool).
- Pins are not restored after a restart (not in spec §4).

- [ ] **Step 3: Wire it up**

`app/src/lib.rs`:
- module list: add `pub mod pin;` after `pub mod permissions;`
- `generate_handler!`: after `ocr::ocr_recognize,` add
```rust
            pin::pin_init,
            pin::pin_zoom,
            pin::pin_edit,
            pin::pin_close,
            pin::editor_pin,
```
- `setup`: after `state.handlers.preview = Some(Box::new(preview::show_delivered));` add `state.handlers.pin = Some(Box::new(pin::open_delivered));`, and after `app.manage(ocr::Ocr::default());` add `app.manage(pin::Pins::default());`

`app/src/command_list.rs` — after `"ocr_recognize",` add:
```rust
    "pin_init",
    "pin_zoom",
    "pin_edit",
    "pin_close",
    "editor_pin",
```

`app/src/acl_tests.rs` — in `CAPABILITIES`, after the `welcome` entry add `("pin", include_str!("../capabilities/pin.json")),`.

Create `app/capabilities/pin.json` (`core:window:allow-start-dragging` lets the page move its own window; nothing else of the window API is granted):
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "pin",
  "description": "Pin windows: their own image, resize, open in the editor, close; moving by drag; settings for theme.",
  "windows": ["pin-*"],
  "permissions": [
    "core:event:default",
    "core:window:allow-start-dragging",
    "allow-get-settings",
    "allow-pin-init",
    "allow-pin-zoom",
    "allow-pin-edit",
    "allow-pin-close"
  ]
}
```

`app/capabilities/editor.json` — description `"Editor windows: their own doc's commands, clipboard, OCR, pinning and settings for theme."`, and after `"allow-ocr-recognize"` add `"allow-editor-pin"` (mind the comma).

`app/src/registration.rs`:
- in `implemented`, add `| HotkeyAction::PinLast` before `| HotkeyAction::OpenLast => true,` and change the doc comment to `/// Actions this build can run. Phase 3 (scrolling) adds its own here.`
- replace the test `phase_two_actions_are_not_available_yet` with:
```rust
    #[test]
    fn scrolling_capture_is_not_available_yet() {
        let s = Settings {
            hotkeys: vec![HotkeyBinding::new(
                HotkeyAction::ScrollingCapture,
                Some("Alt+Shift+S"),
            )],
            ..Settings::default()
        };
        let (reg, status) = plan(&s, Platform::Other);
        assert!(reg.is_empty());
        assert_eq!(
            status[&HotkeyAction::ScrollingCapture],
            HotkeyStatus::NotAvailable
        );
    }

    #[test]
    fn pin_last_registers_when_bound() {
        let s = Settings {
            hotkeys: vec![HotkeyBinding::new(
                HotkeyAction::PinLast,
                Some("Alt+Shift+P"),
            )],
            ..Settings::default()
        };
        let (reg, _) = plan(&s, Platform::Other);
        assert_eq!(
            reg,
            vec![(HotkeyAction::PinLast, "Alt+Shift+P".to_string())]
        );
    }
```

`app/src/actions.rs` — add `use crate::pin;` and the arm `HotkeyAction::PinLast => pin::pin_last(app),` after the `OpenLast` arm.

`app/src/tray.rs`:
```rust
const WINDOWS: [(&str, &str, HotkeyAction); 3] = [
    ("open_history", "Open History…", HotkeyAction::OpenHistory),
    ("open_last", "Open Last Capture", HotkeyAction::OpenLast),
    ("pin_last", "Pin Last Capture", HotkeyAction::PinLast),
];
```
and in its test add `assert_eq!(action_for("pin_last"), Some(HotkeyAction::PinLast));`.

- [ ] **Step 4: Run the tests and commit**

```bash
pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```
Expected: all pass, including `pin::tests::*` (4), the session source assertions, `registration::tests::{scrolling_capture_is_not_available_yet, pin_last_registers_when_bound}`, `dispatch` tests unchanged, and the ACL tests with the new `pin` capability.
```bash
git add app
git commit -m "feat(pin): Add pin windows for captures, the editor and the last capture

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: Pin window UI and the editor's Pin button

**Files:**
- Create: `ui/pin.html`, `ui/src/pin/main.ts`, `ui/src/pin/api.ts`, `ui/src/pin/gesture.ts`, `ui/src/pin/gesture.test.ts`, `ui/src/pin/Pin.svelte`, `ui/src/lib/i18n/pin.en.ts`
- Modify: `vite.config.ts`, `ui/src/lib/i18n/index.ts`, `ui/src/lib/logical-css.test.ts`, `ui/src/editor/api.ts`, `ui/src/editor/Editor.svelte`, `ui/src/editor/Toolbar.svelte`, `ui/src/lib/i18n/editor.en.ts`, `ui/src/lib/i18n/settings.en.ts`

**Interfaces:**
- Consumes: Task 6 commands (`pin_init`, `pin_zoom`, `pin_edit`, `pin_close`, `editor_pin`), `core:window:allow-start-dragging`.
- Produces: the pin page; `gesture.ts` pure helpers `nextZoom(zoom, deltaY, deltaMode)`, `movedBeyond(a, b, slop = 3)`, `opacityFromPercent(percent)` (20 %…100 %).
- Behaviour:
  - The image fills the window (fetched raw RGBA into a canvas, CSS-scaled; transparent page background so lowered opacity shows the desktop).
  - **Drag to move:** a press that moves more than 3 px calls `startDragging()` (so a still double-click is never swallowed by a native drag).
  - **Scroll to resize:** exponential wheel zoom; one `pin_zoom` in flight at a time, later wheel events merged.
  - **Opacity slider** and a close button in a bar that appears on hover (hidden on pins smaller than 120×60).
  - **Double-click** opens the editor; **Esc** closes the pin.
  - Editor toolbar **Pin** button (enabled): pins the flattened image (annotations and crop included); status "Pinned.".

- [ ] **Step 1: Failing tests**

Create `ui/src/pin/gesture.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { movedBeyond, nextZoom, opacityFromPercent } from './gesture';

describe('pin gestures', () => {
  it('zooms in on scroll up and out on scroll down, symmetrically', () => {
    const up = nextZoom(1, -100, 0);
    const down = nextZoom(1, 100, 0);
    expect(up).toBeGreaterThan(1);
    expect(down).toBeLessThan(1);
    expect(up * down).toBeCloseTo(1);
    expect(nextZoom(1, 1, 1)).toBeCloseTo(nextZoom(1, 16, 0));
  });

  it('tells clicks from drags', () => {
    expect(movedBeyond({ x: 0, y: 0 }, { x: 3, y: -3 })).toBe(false);
    expect(movedBeyond({ x: 0, y: 0 }, { x: 0, y: 4 })).toBe(true);
  });

  it('keeps opacity visible', () => {
    expect(opacityFromPercent(100)).toBe(1);
    expect(opacityFromPercent(55)).toBe(0.55);
    expect(opacityFromPercent(0)).toBe(0.2);
    expect(opacityFromPercent(Number.NaN)).toBe(1);
  });
});
```

`ui/src/lib/logical-css.test.ts` — add `'pin'` to `CHECKED`:
```ts
const CHECKED = ['lib', 'editor', 'history', 'settings', 'preview', 'welcome', 'pin'];
```

Run `pnpm test` — expected: fails (`./gesture` does not exist).

- [ ] **Step 2: Pin page**

Create `ui/src/pin/gesture.ts`:
```ts
// Pure helpers for the pin window: wheel zoom, drag threshold, opacity.

/** Pointer travel (CSS px) before a press becomes a window drag; shorter is a click. */
export const DRAG_SLOP = 3;
/** Zoom factor per wheel pixel (exponential, so in and out feel the same). */
export const WHEEL_STEP = 0.0015;
export const MIN_OPACITY = 0.2;

/** The zoom after one wheel event. `deltaMode` 1 = lines, 2 = pages. */
export function nextZoom(zoom: number, deltaY: number, deltaMode: number): number {
  const px = deltaMode === 1 ? deltaY * 16 : deltaMode === 2 ? deltaY * 400 : deltaY;
  return zoom * Math.exp(-px * WHEEL_STEP);
}

export function movedBeyond(a: { x: number; y: number }, b: { x: number; y: number }, slop = DRAG_SLOP): boolean {
  return Math.abs(b.x - a.x) > slop || Math.abs(b.y - a.y) > slop;
}

/** Slider percent (any number) → opacity in [MIN_OPACITY, 1]. */
export function opacityFromPercent(percent: number): number {
  if (!Number.isFinite(percent)) return 1;
  return Math.min(1, Math.max(MIN_OPACITY, percent / 100));
}
```

Create `ui/src/pin/api.ts`:
```ts
// The pin window's IPC (app/src/pin.rs). The pin is always the calling window's own.

import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

export interface PinInit {
  imageUrl: string;
  width: number;
  height: number;
  zoom: number;
}

export const init = () => invoke<PinInit | null>('pin_init');
/** Resize around the centre; resolves with the zoom Rust applied (clamped). */
export const zoomTo = (zoom: number) => invoke<number>('pin_zoom', { zoom });
export const edit = () => invoke<void>('pin_edit');
export const close = () => invoke<void>('pin_close');
export const startDrag = () => getCurrentWindow().startDragging();
```

Create `ui/src/lib/i18n/pin.en.ts`:
```ts
export const pin = {
  'pin.opacity': 'Opacity',
  'pin.close': 'Close pin (Esc)',
  'pin.hint': 'Drag to move · Scroll to resize · Double-click to edit · Esc closes',
  'pin.failed': 'This pin could not be shown.',
} as const;
```

`ui/src/lib/i18n/index.ts` — add `import { pin } from './pin.en';` after the `overlay` import and spread it:
```ts
const en = { ...common, ...editor, ...overlay, ...pin, ...preview, ...settings, ...welcome } as const;
```

Create `ui/src/pin/Pin.svelte`:
```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../lib/Icon.svelte';
  import { t } from '../lib/i18n';
  import { loadRgba } from '../lib/images';
  import * as api from './api';
  import { movedBeyond, nextZoom, opacityFromPercent } from './gesture';

  let host = $state<HTMLDivElement>();
  let failed = $state(false);
  let opacity = $state(1);

  // Imperative state (not rendered).
  let zoom = 1;
  let wanted: number | null = null;
  let sending = false;
  let press: { x: number; y: number } | null = null;

  async function load() {
    try {
      const i = await api.init();
      if (!i) {
        failed = true;
        return;
      }
      const canvas = await loadRgba(i.imageUrl, i.width, i.height);
      canvas.className = 'image';
      host!.replaceChildren(canvas);
      zoom = i.zoom;
    } catch {
      failed = true;
    }
  }

  /** Send the latest wanted zoom; wheel events that arrive meanwhile are merged. */
  async function flushZoom() {
    if (sending || wanted === null) return;
    sending = true;
    const next = wanted;
    wanted = null;
    try {
      zoom = await api.zoomTo(next);
    } catch {
      // Keep the current size.
    } finally {
      sending = false;
    }
    void flushZoom();
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    wanted = nextZoom(wanted ?? zoom, e.deltaY, e.deltaMode);
    void flushZoom();
  }

  const onBar = (e: Event) => (e.target as HTMLElement | null)?.closest('.bar') != null;

  function onDown(e: PointerEvent) {
    if (e.button !== 0 || onBar(e)) return;
    press = { x: e.screenX, y: e.screenY };
  }

  function onMove(e: PointerEvent) {
    // Only a press that moves becomes a window drag, so double-clicks still arrive.
    if (press && (e.buttons & 1) === 1 && movedBeyond(press, { x: e.screenX, y: e.screenY })) {
      press = null;
      void api.startDrag();
    }
  }

  function onDouble(e: MouseEvent) {
    if (!onBar(e)) void api.edit();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') void api.close();
  }

  onMount(() => {
    void load();
    const target = host;
    target?.addEventListener('wheel', onWheel, { passive: false });
    return () => target?.removeEventListener('wheel', onWheel);
  });
</script>

<svelte:window onkeydown={onKey} />

<div
  class="pin"
  role="presentation"
  title={t('pin.hint')}
  onpointerdown={onDown}
  onpointermove={onMove}
  onpointerup={() => (press = null)}
  ondblclick={onDouble}
>
  <div class="host" bind:this={host} style:opacity></div>
  {#if failed}
    <p class="failed">{t('pin.failed')}</p>
  {/if}
  <div class="bar">
    <input
      type="range"
      min="20"
      max="100"
      step="5"
      value={Math.round(opacity * 100)}
      aria-label={t('pin.opacity')}
      title={t('pin.opacity')}
      oninput={(e) => (opacity = opacityFromPercent(e.currentTarget.valueAsNumber))}
    />
    <button class="icon ghost" title={t('pin.close')} aria-label={t('pin.close')} onclick={() => void api.close()}>
      <Icon name="close" size={16} />
    </button>
  </div>
</div>

<style>
  .pin {
    position: fixed;
    inset: 0;
    overflow: hidden;
    cursor: grab;
  }

  .host {
    position: absolute;
    inset: 0;
  }

  .host :global(canvas.image) {
    display: block;
    inline-size: 100%;
    block-size: 100%;
  }

  .failed {
    position: absolute;
    inset: 0;
    margin: 0;
    display: grid;
    place-items: center;
    background: var(--surface);
    color: var(--text-muted);
  }

  .bar {
    position: absolute;
    inset-inline: 6px;
    inset-block-end: 6px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding-block: 2px;
    padding-inline: 8px;
    border-radius: 8px;
    background: var(--surface);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.3);
    opacity: 0;
    transition: opacity 120ms;
    cursor: default;
  }

  .pin:hover .bar {
    opacity: 0.95;
  }

  .bar input {
    flex: 1;
    min-inline-size: 0;
  }

  /* Too small for the controls: Esc and double-click still work. */
  @media (max-width: 120px), (max-height: 60px) {
    .bar {
      display: none;
    }
  }
</style>
```

Create `ui/src/pin/main.ts`:
```ts
import { boot } from '../lib/page';
import Pin from './Pin.svelte';

void boot(Pin);
```

Create `ui/pin.html` (the inline style keeps the page transparent; `theme.css` would paint the body):
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>SnapJaw Pin</title>
    <style>
      html, body { margin: 0; padding: 0; overflow: hidden; background: transparent !important; }
    </style>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/pin/main.ts"></script>
  </body>
</html>
```

`vite.config.ts` — add the page:
```ts
const pages = ['overlay', 'editor', 'preview', 'settings', 'welcome', 'pin'];
```

- [ ] **Step 3: Editor Pin button and strings**

`ui/src/editor/api.ts`:
- `export type EditorAction = 'copy' | 'save' | 'saveAs' | 'pin' | 'reveal' | 'delete';`
- after `copyText`: `export const pin = (png: Uint8Array) => invoke<void>('editor_pin', png);`
- header comment: `// The editor's IPC (app/src/editor.rs, clip.rs, ocr.rs, pin.rs). The doc is always the`

`ui/src/editor/Editor.svelte` — in `act`, after the `'saveAs'` case add:
```ts
        case 'pin':
          await api.pin(await flattenPng(doc, base));
          message = t('editor.pinned');
          break;
```

`ui/src/editor/Toolbar.svelte` — the Pin button:
```svelte
    <button class="icon" title={t('editor.pin')} aria-label={t('editor.pin')} disabled={busy} onclick={() => onAction('pin')}>
```

`ui/src/lib/i18n/editor.en.ts` — replace `'editor.pin'` with:
```ts
  'editor.pin': 'Pin on screen',
  'editor.pinned': 'Pinned.',
```

`ui/src/lib/i18n/settings.en.ts` — `'after.pin': 'Pin on screen',`

- [ ] **Step 4: Checks and commit**

```bash
pnpm check && pnpm test && pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```
Expected: `pin/gesture.test.ts` passes (3 tests), the CSS guard passes with `pin/`, `ui/dist/pin.html` exists, no Svelte warnings.
```bash
git add vite.config.ts ui
git commit -m "feat(pin): Add the pin window and enable the editor's Pin button

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 5: OWNER RUN — pins on macOS**

Ask the owner to run `scripts/dev-bundle.sh --open`, then check and report pass/fail per item:
1. Settings → Output → After a capture: **Pin on screen**, Save. ⌥⇧1, drag a region: no editor; a borderless image with a shadow appears **exactly where the region was** (it looks as if the screen did not change), above other windows.
2. Drag the pin: it moves. Scroll up/down over it: it grows/shrinks around its centre, sharp at 100 % on Retina. It cannot shrink below a small size or grow beyond 8×.
3. Hover: a bar with an opacity slider and ✕ appears; at 20 % the desktop shows through. ✕ closes the pin.
4. Click another app, then click the pin and press **Esc**: it closes. Make two pins: both stay on top, each closes on its own.
5. **Double-click** a pin: the editor opens on that capture (the pin stays). Close the editor.
6. ⌥⇧2 (window capture) with Pin: the pin covers that window's spot. ⌥⇧4 (all screens) with Pin: the pin opens centred on the monitor under the pointer, at most ~80 % of it.
7. Set the action back to **Open the editor**. In the editor, annotate and crop, then click **Pin on screen**: a pin with the annotations and the crop appears centred; the status line says "Pinned."
8. Tray → **Pin Last Capture** (or bind *Pin last capture* in Settings → Hotkeys): the newest capture is pinned (the original image without annotations, see limitations).
9. Log: `pin opened` lines with sizes and `in_place`, no names or paths.

---

### Task 8: "Also pause media" and the settings rows

**Files:**
- Create: `app/src/pause_media.rs`
- Modify: `app/src/flow.rs`, `app/src/lib.rs`, `ui/src/lib/settings-types.ts`, `ui/src/settings/form.test.ts`, `ui/src/settings/hotkeys.ts`, `ui/src/settings/hotkeys.test.ts`, `ui/src/settings/Hotkeys.svelte`, `ui/src/settings/Capture.svelte` (full replacement), `ui/src/lib/i18n/settings.en.ts`

**Interfaces:**
- Consumes: Task 2 `media::{platform_media, MediaControl, Paused}`, `CaptureSettings.{pause_media, color_format}`.
- Produces:
  - Managed state `pause_media::MediaPause` (`Default` = platform control; `new(Box<dyn MediaControl>)` for tests), `MediaPause::pause(enabled) -> Option<&'static str>` (message to toast, once per run), `take()`, `resume(Paused)`.
  - `pause_media::pause(&AppHandle, &Settings)` — called by `flow::start` right before the overlays open (all overlay sessions: region, window, confirmed screen, OCR, colour picker, ruler). Direct captures (all screens, active screen without confirmation) take a few hundred ms and do not pause.
  - `pause_media::resume(&AppHandle)` — called by `flow::end` (every finish, cancel, failure, timeout); resumes at most once, on a new thread.
  - Settings UI: the Capture tab's "Also pause media" checkbox is enabled with a per-platform hint; a "Color picker copies" select (HEX/RGB); the Hotkeys tab hides the freeze and after-capture selects for tools (`isToolAction`); the colour picker and ruler rows show "—" as mode.

- [ ] **Step 1: Pause-media module (tests included)**

Create `app/src/pause_media.rs`:
```rust
//! "Also pause media" (spec §2): pause playback when a capture overlay opens,
//! resume it when the capture ends. See `snapjaw_core::media` for what each
//! platform does. Off by default.

use crate::flow;
use crate::state::lock;
use snapjaw_core::media::{self, MediaControl, Paused};
use snapjaw_core::settings::Settings;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

/// Managed by Tauri.
pub struct MediaPause {
    control: Box<dyn MediaControl>,
    /// What the running capture paused.
    paused: Mutex<Option<Paused>>,
    /// The "needs permission / needs playerctl" toast is shown once per run.
    warned: AtomicBool,
}

impl Default for MediaPause {
    fn default() -> Self {
        Self::new(media::platform_media())
    }
}

impl MediaPause {
    pub fn new(control: Box<dyn MediaControl>) -> Self {
        Self {
            control,
            paused: Mutex::new(None),
            warned: AtomicBool::new(false),
        }
    }

    /// Pause if the setting is on. Returns a message to show the user, if any.
    pub fn pause(&self, enabled: bool) -> Option<&'static str> {
        if !enabled {
            return None;
        }
        match self.control.pause() {
            Ok(paused) => {
                tracing::info!(?paused, "media paused for capture");
                *lock(&self.paused) = Some(paused);
                None
            }
            Err(snapjaw_core::Error::MediaUnavailable(hint)) => {
                (!self.warned.swap(true, Ordering::SeqCst)).then_some(hint)
            }
            Err(e) => {
                tracing::warn!(error = %e, "media could not be paused");
                None
            }
        }
    }

    /// What to resume, at most once per pause.
    pub fn take(&self) -> Option<Paused> {
        lock(&self.paused).take()
    }

    pub fn resume(&self, paused: Paused) {
        if let Err(e) = self.control.resume(paused) {
            tracing::warn!(error = %e, "media could not be resumed");
        }
    }
}

/// Called when a capture overlay is about to open (blocking; worker thread).
pub fn pause(app: &AppHandle, settings: &Settings) {
    if let Some(text) = app
        .state::<MediaPause>()
        .pause(settings.capture.pause_media)
    {
        flow::toast(app, text);
    }
}

/// Called whenever a capture ends; resumes on another thread.
pub fn resume(app: &AppHandle) {
    if let Some(paused) = app.state::<MediaPause>().take() {
        let app = app.clone();
        std::thread::spawn(move || app.state::<MediaPause>().resume(paused));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[derive(Default)]
    struct Fake {
        calls: Mutex<Vec<String>>,
        unavailable: bool,
    }

    struct Shared(Arc<Fake>);

    impl MediaControl for Shared {
        fn pause(&self) -> snapjaw_core::Result<Paused> {
            lock(&self.0.calls).push("pause".into());
            if self.0.unavailable {
                return Err(snapjaw_core::Error::MediaUnavailable("needs playerctl"));
            }
            Ok(Paused::Players(vec!["p".into()]))
        }

        fn resume(&self, paused: Paused) -> snapjaw_core::Result<()> {
            lock(&self.0.calls).push(format!("resume {paused:?}"));
            Ok(())
        }
    }

    #[test]
    fn pauses_only_when_enabled_and_resumes_once() {
        let fake = Arc::new(Fake::default());
        let m = MediaPause::new(Box::new(Shared(Arc::clone(&fake))));
        assert_eq!(m.pause(false), None);
        assert!(m.take().is_none());
        assert_eq!(m.pause(true), None);
        let paused = m.take().expect("paused");
        assert!(m.take().is_none(), "resume happens once");
        m.resume(paused);
        assert_eq!(*lock(&fake.calls), vec!["pause", "resume Players(1)"]);
    }

    #[test]
    fn unavailable_warns_once() {
        let fake = Arc::new(Fake {
            unavailable: true,
            ..Fake::default()
        });
        let m = MediaPause::new(Box::new(Shared(fake)));
        assert_eq!(m.pause(true), Some("needs playerctl"));
        assert_eq!(m.pause(true), None);
        assert!(m.take().is_none());
    }
}
```

`app/src/lib.rs`: add `pub mod pause_media;` before `pub mod paths;`, and in `setup` after `app.manage(pin::Pins::default());` add `app.manage(pause_media::MediaPause::default());`.

`app/src/flow.rs`:
- add `use crate::pause_media;` after `use crate::overlay;`
- in `start`, replace the final `show_overlays(app, session)` with:
```rust
    // Resumed by `end` (spec §2 "Also pause media").
    pause_media::pause(app, &settings);
    show_overlays(app, session)
```
- `end` becomes:
```rust
fn end(app: &AppHandle) {
    app.state::<AppState>().busy.store(false, Ordering::SeqCst);
    pause_media::resume(app);
}
```

```bash
pnpm build
cargo test -p snapjaw-app pause_media
```
Expected: `pauses_only_when_enabled_and_resumes_once` and `unavailable_warns_once` pass (they use a fake control; never the real one).

- [ ] **Step 2: Settings types and hotkey helpers (tests first)**

`ui/src/settings/hotkeys.test.ts` — import `isToolAction` too and add inside the describe block that tests `isCaptureAction`:
```ts
  it('knows the tool actions', () => {
    expect(isToolAction('ocr')).toBe(true);
    expect(isToolAction('color_picker')).toBe(true);
    expect(isToolAction('ruler')).toBe(true);
    expect(isToolAction('capture_region')).toBe(false);
    expect(isCaptureAction('ruler')).toBe(true);
  });
```

`ui/src/settings/hotkeys.ts` — replace the `isCaptureAction` doc comment and add `isToolAction` after it:
```ts
/** The delay applies to capture actions (capture modes and tools). */
export const isCaptureAction = (action: HotkeyAction): boolean => !NOT_CAPTURE.includes(action);

const TOOLS: HotkeyAction[] = ['ocr', 'color_picker', 'ruler'];

/** OCR, colour picker, ruler: always frozen, no after-capture step (mirrors `HotkeyAction::is_tool`). */
export const isToolAction = (action: HotkeyAction): boolean => TOOLS.includes(action);
```
and in `ACTION_MODE` set `color_picker: null,` and `ruler: null,` (OCR stays `'mode.region'`).

`ui/src/lib/settings-types.ts` — add `export type ColorFormat = 'hex' | 'rgb';` after `GapFill`, and `color_format: ColorFormat;` after `screen_confirm: boolean;` in `capture`.

`ui/src/settings/form.test.ts` — in the `base` fixture's `capture`, after `screen_confirm: false,` add `color_format: 'hex',`.

- [ ] **Step 3: Settings tabs and strings**

`ui/src/settings/Hotkeys.svelte`:
- import `isToolAction` from `./hotkeys` (next to `isCaptureAction`)
- after `{@const capture = isCaptureAction(binding.action)}` add `{@const tool = isToolAction(binding.action)}`
- in the freeze cell and in the after-capture cell, change `{#if capture}` to `{#if capture && !tool}` (the delay cell keeps `{#if capture}`).

Replace `ui/src/settings/Capture.svelte`:
```svelte
<script lang="ts">
  import { t, type StringKey } from '../lib/i18n';
  import type { ColorFormat, GapFill, MultiLayout, Settings } from '../lib/settings-types';
  import { LIMITS, clampInt } from './form';

  let { settings = $bindable() }: { settings: Settings } = $props();

  const GAPS: GapFill[] = ['black', 'transparent', 'white'];
  const LAYOUTS: MultiLayout[] = ['keep_positions', 'stack_vertical', 'stack_grid'];
  const FORMATS: ColorFormat[] = ['hex', 'rgb'];
  const ua = navigator.userAgent;
  const pauseHint: StringKey = ua.includes('Mac')
    ? 'settings.capture.pauseMediaMac'
    : ua.includes('Windows')
      ? 'settings.capture.pauseMediaWindows'
      : 'settings.capture.pauseMediaLinux';
</script>

<section class="tab">
  <label class="row"><input type="checkbox" bind:checked={settings.capture.freeze} /> {t('settings.capture.freeze')}</label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.pause_media} /> {t('settings.capture.pauseMedia')}</label>
  <p class="hint">{t(pauseHint)}</p>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.multi_capture} /> {t('settings.capture.multi')}</label>
  <label class="field">
    <span>{t('settings.capture.gapFill')}</span>
    <select bind:value={settings.capture.gap_fill}>
      {#each GAPS as g (g)}
        <option value={g}>{t(`settings.capture.gap.${g}` as StringKey)}</option>
      {/each}
    </select>
  </label>
  <label class="field">
    <span>{t('settings.capture.layout')}</span>
    <select bind:value={settings.capture.multi_layout}>
      {#each LAYOUTS as l (l)}
        <option value={l}>{t(`settings.capture.layout.${l}` as StringKey)}</option>
      {/each}
    </select>
  </label>
  <label class="field">
    <span>{t('settings.capture.padding')}</span>
    <input
      type="number"
      min={LIMITS.stackPadding[0]}
      max={LIMITS.stackPadding[1]}
      value={settings.capture.stack_padding}
      onchange={(e) => (settings.capture.stack_padding = clampInt(e.currentTarget.valueAsNumber, ...LIMITS.stackPadding))}
    />
  </label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.show_cursor} disabled /> {t('settings.capture.showCursor')}</label>
  <label class="field">
    <span>{t('settings.capture.magnifier', { n: settings.capture.magnifier_zoom })}</span>
    <input type="range" min={LIMITS.magnifierZoom[0]} max={LIMITS.magnifierZoom[1]} step="1" bind:value={settings.capture.magnifier_zoom} />
  </label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.screen_confirm} /> {t('settings.capture.screenConfirm')}</label>
  <label class="field">
    <span>{t('settings.capture.colorFormat')}</span>
    <select bind:value={settings.capture.color_format}>
      {#each FORMATS as f (f)}
        <option value={f}>{t(`settings.capture.colorFormat.${f}` as StringKey)}</option>
      {/each}
    </select>
  </label>
  <p class="hint">{t('settings.capture.colorFormatHint')}</p>
</section>
```

`ui/src/lib/i18n/settings.en.ts` — replace `'settings.capture.pauseMedia'` with:
```ts
  'settings.capture.pauseMedia': 'Also pause media while capturing',
  'settings.capture.pauseMediaMac':
    'Presses the play/pause key when the capture overlay opens and again when it closes. Needs Accessibility permission. If nothing is playing, it may start playback.',
  'settings.capture.pauseMediaWindows': 'Pauses apps that are playing when the capture overlay opens and resumes them when it closes.',
  'settings.capture.pauseMediaLinux':
    'Pauses players that are playing when the capture overlay opens and resumes them when it closes. Needs playerctl.',
  'settings.capture.colorFormat': 'Color picker copies',
  'settings.capture.colorFormat.hex': 'HEX (#1F6FEB)',
  'settings.capture.colorFormat.rgb': 'RGB (rgb(31, 111, 235))',
  'settings.capture.colorFormatHint': 'Shift+click in the color picker copies the other format.',
```
and `'settings.permissions.accessibilityHint': 'Needed for “Also pause media”, and later for scrolling capture.',`

(If `playerctl` was not approved in Task 2, use `'settings.capture.pauseMediaLinux': 'Not available on Linux yet.'` and render the checkbox `disabled` when `pauseHint === 'settings.capture.pauseMediaLinux'`.)

- [ ] **Step 4: Checks and commit**

```bash
pnpm check && pnpm test && pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add app ui/src
git commit -m "feat(capture): Pause media while capturing and enable the phase 2 settings

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 5: OWNER RUN — pause media and settings on macOS**

Ask the owner to run `scripts/dev-bundle.sh --open`, then:
1. Settings → Capture: "Also pause media while capturing" is enabled, with the macOS hint below it; "Color picker copies" offers HEX and RGB. Settings → Hotkeys: the OCR, Color picker and Ruler rows have a delay select but "—" for freeze and after-capture; no row except Scrolling capture says "Coming in a later version" (and Open history while the History window is deferred).
2. Turn "Also pause media" on and Save. Start music or a video (Music app, or YouTube in Safari). Press ⌥⇧1: if Accessibility is not granted, a toast says it needs Accessibility permission (once per run). Grant it in System Settings → Privacy & Security → Accessibility (Settings → Permissions has a button), quit and reopen SnapJaw.
3. With playback running, ⌥⇧1: playback pauses when the overlay appears; Esc: it resumes. Again with a drag to capture: pauses, resumes after the capture. Same for Recognize Text / Pick Color / Ruler.
4. **With nothing playing**, ⌥⇧1 then Esc: report what happens (expected and documented: macOS may start the last player briefly and stop it again).
5. ⌥⇧4 (all screens, no overlay): playback is not touched.
6. Set "Color picker copies" to RGB, Save, Pick Color, click: the clipboard gets `rgb(…)`; Shift+click gets `#…`.
7. Turn "Also pause media" off: captures no longer touch playback.

---

### Task 9: Follow-ups and final checks

**Files:**
- Create: `docs/superpowers/followups/2-tools-followups.md`
- Modify: `docs/superpowers/followups/1c-ui-followups.md` (mark the phase 2 items resolved)

- [ ] **Step 1: Write the follow-ups**

Create `docs/superpowers/followups/2-tools-followups.md`:
```markdown
# SnapJaw 2 (tools): follow-ups

## Owner runs
- macOS: OCR (overlay + editor), colour picker, ruler, pins, pause media — see plan 2 Tasks 5, 7, 8. Record results here.
- Windows: pending. Check OCR (needs a Windows language with the OCR feature), pause media (media sessions), pins at 125 %/150 % scaling, and that the Windows-only code compiles (`crates/snapjaw-core/src/ocr/winrt.rs`, `media/winrt.rs` were written without a Windows compiler).
- Linux: CI only. `tesseract` and `playerctl` are user-installed; without them the OCR panel and the pause-media toast explain what to install.

## Known limitations
- Windows OCR scales images above `OcrEngine::MaxImageDimension` (usually 2600 px) down, so very small text in very large captures can be missed.
- macOS "Also pause media" presses the play/pause key: there is no public API to know whether anything is playing, so with nothing playing it may start playback. Needs Accessibility permission.
- "Pin last capture" pins the original image (annotations are flattened only by the editor; open it in the editor and use Pin there for the annotated version).
- Pins are not restored after SnapJaw restarts. A pin's size uses the scale of the monitor it opened on; moving it to a monitor with another scale keeps its logical size.
- The ruler measures within one monitor's overlay; a drag cannot cross monitors.
- Editor OCR stores the recognised text (not later edits in the panel) in history; history search over it becomes visible once the History window ships.
- Tools have no default shortcuts (bind them in Settings → Hotkeys, or use the tray / CLI).

## Deferred
- History window Pin button (with the History window, see 1c-ui-followups.md).
- OCR language choice (all engines use the system/user languages; tesseract uses its default `eng`).
```

In `docs/superpowers/followups/1c-ui-followups.md`, under "## For phase 2", add a line at the end: `- Resolved in phase 2 (plan 2026-11-26-snapjaw-2-tools.md): OCR, pin window (editor button, PinLast, after-capture), colour picker, ruler, also pause media. The History window Pin button waits for the History window.`

- [ ] **Step 2: Final checks and commit**

```bash
pnpm check && pnpm test && pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add docs/superpowers/followups
git commit -m "docs: Add phase 2 follow-ups

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 3: OWNER RUN — Windows spot check (when at a Windows PC)**

On Windows 10/11 with Rust and pnpm installed: `pnpm install && pnpm build && cargo test --workspace && pnpm tauri build --debug --no-bundle`, then start `target\debug\snapjaw.exe` and check: tray → Recognize Text over a paragraph (or a clear "add a language" toast); Pick Color + Shift+click; Ruler shows px only; ⌥/Alt+Shift+1 with after-capture "Pin on screen" opens the pin over the region at 100 %, 125 % and 150 % display scaling; "Also pause media" pauses Spotify/YouTube in Edge and resumes it, and does nothing when nothing plays. Report compile errors from `winrt.rs` files verbatim.

---

## Suggested batching (owner wants speed over heavy reviews)

| Batch | Tasks | Why together | Ends with |
|---|---|---|---|
| A | T1, T2 | Core only (Rust, pure + tempdir tests, one ignored live OCR test that needs no screen) | commits |
| B | T3, T4, T5 | OCR in the editor and the three overlay tools, backend + UI | OWNER RUN (Task 5) |
| C | T6, T7 | Pin backend + UI + editor button | OWNER RUN (Task 7) |
| D | T8, T9 | Pause media, settings rows, follow-ups | OWNER RUN (Task 8), Windows spot check later |

Between tasks of one batch the app is never launched (e.g. after Task 4 the overlay UI does not know the new modes yet; Task 5 fixes that).

## Approval needed

- **`playerctl` (Linux, external program, user-installed, not bundled; LGPL-3.0; not on the spec §9 list).** Used for "Also pause media" on Linux through MPRIS. If not approved, Task 2 and Task 8 describe the alternative: the setting is shown disabled on Linux with "Not available on Linux yet."
- **Nothing else.** All crates are on the approved list (`objc2`, `objc2-foundation`, `objc2-vision`, `objc2-app-kit`, `objc2-core-graphics`, `objc2-core-foundation`, `windows`), and `tesseract` is approved as a user-installed CLI. `objc2-vision` 0.3.2 is new in `Cargo.lock` (MIT/Apache-2.0; same maintainers as the other `objc2-*` crates). `enigo` is not used: AppKit/Quartz events cover the macOS media key, and Windows uses media sessions instead of a synthetic key.

## Deliberately not in phase 2

- **History window** and its Pin/OCR entry points (deferred in 1c behind `HISTORY_WINDOW_READY = false`; not built here).
- **Default shortcuts for the tools** (they stay unbound to avoid clashes; tray and CLI entries exist).
- **OCR language settings, automatic OCR of every capture for search** (OCR runs when the user asks; spec §4 only asks for the panel and the mode).
- **Copy/save from a pin, pin persistence across restarts, ruler across monitors.**
- **Scrolling capture** (phase 3).
