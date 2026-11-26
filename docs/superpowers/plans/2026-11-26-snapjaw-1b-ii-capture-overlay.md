# SnapJaw 1b-ii — Capture Shell and Overlay Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn the 1b-i scaffold into a working tray app: single instance + CLI forwarding, global hotkeys, settings load/save wiring, history open + purge, first-run save-folder prompt, macOS permission check, per-monitor freeze overlays with region / window / screen / all-screens selection and multi-capture, and clipboard + file + history output with toasts.

**Architecture:** Pure, unit-tested modules in `app/src` decide *what* happens (`registration`, `dispatch`, `deliver`, `coords`, `session`); thin Tauri glue does it (`state`, `startup`, `permissions`, `overlay`, `frames`, `flow`, `shortcuts`, `tray`, `commands`). Frozen frames stay in Rust memory and reach the overlay as raw RGBA over the `snapjaw://` scheme. The overlay sends selections back in desktop units; Rust crops from the full-resolution frames. After-capture routing falls back to "Instant" until plan 1c registers the editor and preview windows in `AfterCaptureHandlers`.

**Tech Stack:** as 1b-i (Tauri 2.12 + approved plugins, Svelte 5, TypeScript, vitest).

**Spec:** `docs/superpowers/specs/2026-11-26-snapjaw-design.md` · **Before this:** `2026-11-26-snapjaw-1b-i-app-shell-foundation.md` (all 11 tasks done) · **Index:** `2026-11-26-snapjaw-1b-app-shell.md`

## Global Constraints

All Global Constraints of plan 1b-i apply unchanged (toolchain ≥ 1.90, approved dependencies only, privacy and logging rules, folder permissions, OWNER RUN rule, desktop units, pre-commit checks, commit format, never push). In addition:

- `pnpm build` must have run before any workspace cargo command (the Tauri crate embeds `ui/dist`).
- No window titles or app names cross IPC: the overlay only receives rectangles and ids.
- Error strings returned to the UI or shown in toasts carry no paths or file names.
- UI text is English; keep wording as written here (plan 1c externalises strings).
- Overlay window labels are `overlay-<index>`; index `i` shows frame `i` of the current session.

## File structure

```
app/src/lib.rs            # module list, run(), setup()                         (T7)
app/src/registration.rs   # which hotkeys to register; HotkeyStatus             (T1)
app/src/dispatch.rs       # after-capture route, output steps, toast text       (T2)
app/src/deliver.rs        # file stem, save file, history insert                (T3)
app/src/coords.rs         # desktop units, cursor mapping                       (T4)
app/src/session.rs        # Session, Selection, compose, OverlayInit, frame URL (T5)
app/src/state.rs          # AppState, AfterCaptureHandlers                      (T6)
app/src/startup.rs        # settings/history/autostart/first run; apply changes (T6, T7)
app/src/permissions.rs    # macOS Screen Recording check + guided dialog        (T7)
app/src/overlay.rs        # overlay windows: create, place, hide, macOS level   (T7)
app/src/frames.rs         # snapjaw:// frame protocol                           (T7)
app/src/flow.rs           # trigger → freeze → overlay/direct → deliver         (T7)
app/src/shortcuts.rs      # global-shortcut plugin + registration               (T7)
app/src/tray.rs           # tray menu                                           (T7)
app/src/commands.rs       # IPC commands                                        (T7)
app/capabilities/overlay.json                                                   (T9)
ui/src/overlay/types.ts, coords.ts, selection.ts, loupe.ts (+ tests)            (T8)
ui/src/overlay/api.ts, Overlay.svelte                                           (T9)
docs/superpowers/followups/1a-core-followups.md, 1b-app-shell-followups.md      (T10)
```

---

### Task 1: Hotkey registration plan

**Files:**
- Create: `app/src/registration.rs`
- Modify: `app/src/lib.rs` (`pub mod registration;`)

**Interfaces:**
- Consumes: `snapjaw_core::hotkeys::{Accelerator, ConflictKind, HotkeyAction, Platform, find_conflicts}` (1b-i Task 6)
- Produces:
  - `registration::implemented(HotkeyAction) -> bool` (the four capture modes in 1b)
  - `registration::HotkeyStatus { Registered, Unbound, NotAvailable, Conflict { with: HotkeyAction }, InUse }` (serde: `{"status":"conflict","with":"capture_region"}`)
  - `registration::plan(&Settings, Platform) -> (Vec<(HotkeyAction, String)>, BTreeMap<HotkeyAction, HotkeyStatus>)`: canonical accelerators to register, plus statuses known up front. On a shared key the first binding wins.

- [ ] **Step 1: Write the failing tests**

Create `app/src/registration.rs` with only:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use snapjaw_core::hotkeys::HotkeyBinding;

    #[test]
    fn defaults_register_the_four_capture_modes() {
        let (reg, status) = plan(&Settings::default(), Platform::Other);
        assert_eq!(
            reg,
            vec![
                (HotkeyAction::CaptureRegion, "Alt+Shift+1".to_string()),
                (HotkeyAction::CaptureWindow, "Alt+Shift+2".to_string()),
                (HotkeyAction::CaptureScreen, "Alt+Shift+3".to_string()),
                (HotkeyAction::CaptureAllScreens, "Alt+Shift+4".to_string()),
            ]
        );
        assert_eq!(
            status[&HotkeyAction::OpenHistory],
            HotkeyStatus::NotAvailable
        );
        assert_eq!(status[&HotkeyAction::Ocr], HotkeyStatus::Unbound);
    }

    #[test]
    fn second_action_on_the_same_key_is_a_conflict() {
        let s = Settings {
            hotkeys: vec![
                HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("Alt+Shift+1")),
                HotkeyBinding::new(HotkeyAction::CaptureWindow, Some("shift+alt+1")),
            ],
            ..Settings::default()
        };
        let (reg, status) = plan(&s, Platform::Other);
        assert_eq!(reg.len(), 1);
        assert_eq!(
            status[&HotkeyAction::CaptureWindow],
            HotkeyStatus::Conflict {
                with: HotkeyAction::CaptureRegion
            }
        );
    }

    #[test]
    fn status_serializes_for_the_ui() {
        let json = serde_json::to_string(&HotkeyStatus::Conflict {
            with: HotkeyAction::CaptureRegion,
        })
        .unwrap();
        assert_eq!(json, r#"{"status":"conflict","with":"capture_region"}"#);
    }
}
```
Add `pub mod registration;` to `app/src/lib.rs`.

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-app registration`
Expected: compile errors (`plan`, `HotkeyStatus` not found).

- [ ] **Step 3: Implement**

Above the tests:
```rust
//! Which hotkeys the shell registers, and how each one fared.

use serde::Serialize;
use snapjaw_core::hotkeys::{Accelerator, ConflictKind, HotkeyAction, Platform, find_conflicts};
use snapjaw_core::settings::Settings;
use std::collections::BTreeMap;

/// Actions this build can run. Plan 1c (history, open last) and phase 2 (OCR, pin,
/// colour picker, ruler) add theirs here when their windows exist.
pub fn implemented(action: HotkeyAction) -> bool {
    matches!(
        action,
        HotkeyAction::CaptureRegion
            | HotkeyAction::CaptureWindow
            | HotkeyAction::CaptureScreen
            | HotkeyAction::CaptureAllScreens
    )
}

/// Per-action result shown by the settings UI (plan 1c).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum HotkeyStatus {
    Registered,
    Unbound,
    /// The action exists in settings but this build cannot run it yet.
    NotAvailable,
    /// Another SnapJaw action uses the same shortcut and was registered first.
    Conflict {
        with: HotkeyAction,
    },
    /// The OS refused the shortcut, usually because another app owns it.
    InUse,
}

/// Bindings to register (canonical accelerator text) plus the statuses already
/// known without touching the OS. Of two actions on one key, the first wins.
pub fn plan(
    settings: &Settings,
    platform: Platform,
) -> (
    Vec<(HotkeyAction, String)>,
    BTreeMap<HotkeyAction, HotkeyStatus>,
) {
    let mut status = BTreeMap::new();
    let mut losers = BTreeMap::new();
    for c in find_conflicts(&settings.hotkeys, platform) {
        if c.kind == ConflictKind::SameKey {
            losers.entry(c.second).or_insert(c.first);
        }
    }
    let mut register = Vec::new();
    for b in &settings.hotkeys {
        let Some(raw) = b.accelerator.as_deref() else {
            status.insert(b.action, HotkeyStatus::Unbound);
            continue;
        };
        if !implemented(b.action) {
            status.insert(b.action, HotkeyStatus::NotAvailable);
            continue;
        }
        if let Some(first) = losers.get(&b.action) {
            status.insert(b.action, HotkeyStatus::Conflict { with: *first });
            continue;
        }
        match Accelerator::parse(raw) {
            Ok(acc) => register.push((b.action, acc.to_canonical())),
            // `normalize` already unbinds invalid text; treat leftovers as unbound.
            Err(_) => {
                status.insert(b.action, HotkeyStatus::Unbound);
            }
        }
    }
    (register, status)
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-app registration`
Expected: 3 passed.

- [ ] **Step 5: Lint and commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add app/src
git commit -m "feat(app): Plan hotkey registration with per-action status

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: After-capture routing

**Files:**
- Create: `app/src/dispatch.rs`
- Modify: `app/src/lib.rs` (`pub mod dispatch;`)

**Interfaces:**
- Produces:
  - `dispatch::Capabilities { editor: bool, preview: bool, pin: bool }`
  - `dispatch::route(AfterCapture, Capabilities) -> AfterCapture` (unavailable → `Instant`)
  - `dispatch::Steps { copy, save, history, toast }`, `dispatch::steps(AfterCapture, &OutputSettings, history_enabled: bool) -> Steps`
  - `dispatch::SaveOutcome { NotRequested, Saved, NoFolder, Failed }`, `dispatch::Outcome { copied, copy_failed, save, history_failed }`, `dispatch::toast_text(&Outcome) -> Option<String>`
- Plan 1c relies on: setting `AfterCaptureHandlers.editor`/`.preview` (Task 6) flips `Capabilities`, so `route` returns `OpenEditor`/`CopyWithPreview`, and `steps` then leaves copy/save to that window.

- [ ] **Step 1: Write the failing tests**

Create `app/src/dispatch.rs` with only:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_windows_fall_back_to_instant() {
        let none = Capabilities::default();
        for a in [
            AfterCapture::OpenEditor,
            AfterCapture::CopyWithPreview,
            AfterCapture::Pin,
        ] {
            assert_eq!(route(a, none), AfterCapture::Instant);
        }
        let editor = Capabilities {
            editor: true,
            ..Capabilities::default()
        };
        assert_eq!(
            route(AfterCapture::OpenEditor, editor),
            AfterCapture::OpenEditor
        );
        assert_eq!(route(AfterCapture::Pin, editor), AfterCapture::Instant);
    }

    #[test]
    fn instant_follows_output_settings() {
        let mut out = OutputSettings::default();
        let s = steps(AfterCapture::Instant, &out, true);
        assert_eq!(
            s,
            Steps {
                copy: true,
                save: true,
                history: true,
                toast: true
            }
        );
        out.copy_to_clipboard = false;
        out.save_to_file = false;
        let s = steps(AfterCapture::Instant, &out, false);
        assert!(!s.copy && !s.save && !s.history && s.toast);
        let e = steps(AfterCapture::OpenEditor, &OutputSettings::default(), true);
        assert!(!e.copy && !e.save && e.history && !e.toast);
    }

    #[test]
    fn toast_texts() {
        let t = |o: Outcome| toast_text(&o);
        assert_eq!(t(Outcome::default()), None);
        assert_eq!(
            t(Outcome {
                copied: true,
                save: SaveOutcome::Saved,
                ..Outcome::default()
            })
            .as_deref(),
            Some("Copied to clipboard and saved.")
        );
        assert_eq!(
            t(Outcome {
                copied: true,
                save: SaveOutcome::NoFolder,
                ..Outcome::default()
            })
            .as_deref(),
            Some("Copied to clipboard. Not saved: no folder chosen.")
        );
        assert_eq!(
            t(Outcome {
                save: SaveOutcome::Saved,
                history_failed: true,
                ..Outcome::default()
            })
            .as_deref(),
            Some("Saved. History could not be updated.")
        );
        assert_eq!(
            t(Outcome {
                copy_failed: true,
                save: SaveOutcome::Failed,
                ..Outcome::default()
            })
            .as_deref(),
            Some("Could not copy to the clipboard. Could not save the file.")
        );
    }
}
```
Add `pub mod dispatch;` to `lib.rs`.

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-app dispatch`
Expected: compile errors.

- [ ] **Step 3: Implement**

```rust
//! What happens after a capture. 1b only has the Instant route; plan 1c plugs in
//! the editor and preview windows by registering handlers (see
//! `state::AfterCaptureHandlers`), which flips the matching capability on.

use snapjaw_core::hotkeys::AfterCapture;
use snapjaw_core::settings::OutputSettings;

/// Windows available to receive a capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub editor: bool,
    pub preview: bool,
    pub pin: bool,
}

/// The after-capture action that will actually run. A requested window that is not
/// available yet falls back to `Instant`.
pub fn route(requested: AfterCapture, caps: Capabilities) -> AfterCapture {
    let available = match requested {
        AfterCapture::OpenEditor => caps.editor,
        AfterCapture::CopyWithPreview => caps.preview,
        AfterCapture::Pin => caps.pin,
        AfterCapture::Instant => true,
    };
    if available {
        requested
    } else {
        AfterCapture::Instant
    }
}

/// Output steps the shell runs itself before handing over to a route's window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Steps {
    pub copy: bool,
    pub save: bool,
    pub history: bool,
    pub toast: bool,
}

pub fn steps(route: AfterCapture, output: &OutputSettings, history_enabled: bool) -> Steps {
    match route {
        AfterCapture::Instant => Steps {
            copy: output.copy_to_clipboard,
            save: output.save_to_file,
            history: history_enabled,
            toast: true,
        },
        AfterCapture::CopyWithPreview => Steps {
            copy: true,
            save: false,
            history: history_enabled,
            toast: false,
        },
        AfterCapture::OpenEditor | AfterCapture::Pin => Steps {
            copy: false,
            save: false,
            history: history_enabled,
            toast: false,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SaveOutcome {
    #[default]
    NotRequested,
    Saved,
    /// No save folder is set and the user cancelled the folder picker.
    NoFolder,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Outcome {
    pub copied: bool,
    pub copy_failed: bool,
    pub save: SaveOutcome,
    pub history_failed: bool,
}

/// Toast text for an outcome; `None` when nothing happened worth reporting.
/// Never includes file names or paths.
pub fn toast_text(o: &Outcome) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    match (o.copied, o.save) {
        (true, SaveOutcome::Saved) => parts.push("Copied to clipboard and saved."),
        (true, _) => parts.push("Copied to clipboard."),
        (false, SaveOutcome::Saved) => parts.push("Saved."),
        _ => {}
    }
    if o.copy_failed {
        parts.push("Could not copy to the clipboard.");
    }
    match o.save {
        SaveOutcome::NoFolder => parts.push("Not saved: no folder chosen."),
        SaveOutcome::Failed => parts.push("Could not save the file."),
        _ => {}
    }
    if o.history_failed {
        parts.push("History could not be updated.");
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-app dispatch`
Expected: 3 passed.

- [ ] **Step 5: Lint and commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add app/src
git commit -m "feat(app): Route after-capture actions with an Instant fallback

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: Saving and history insert

**Files:**
- Create: `app/src/deliver.rs`
- Modify: `app/src/lib.rs` (`pub mod deliver;`)

**Interfaces:**
- Consumes: `snapjaw_core::filename::{NameContext, expand_pattern}`, `output::{encode, thumbnail, write_new_file, EncodeOptions, ImageFormat}`, `history::{HistoryStore, NewCapture}`
- Produces:
  - `deliver::Captured { image: RgbaImage, mode: CaptureMode, app: Option<String>, at: DateTime<Local> }`
  - `deliver::file_stem(pattern: &str, &Captured, n: u32, rand: &str) -> String`
  - `deliver::save_file(dir: &Path, stem: &str, &RgbaImage, &EncodeOptions) -> Result<PathBuf>`
  - `deliver::add_to_history(&mut HistoryStore, &Captured, stem: &str, png_level: u8) -> Result<CaptureRecord>` (history stores PNG + a 320 px thumbnail)
  - `deliver::THUMB_SIDE = 320`

- [ ] **Step 1: Write the failing tests**

Create `app/src/deliver.rs` with only:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use image::Rgba;

    fn captured() -> Captured {
        Captured {
            image: RgbaImage::from_pixel(640, 320, Rgba([10, 20, 30, 255])),
            mode: CaptureMode::Region,
            app: Some("Google Chrome".into()),
            at: Local.with_ymd_and_hms(2026, 11, 26, 14, 30, 5).unwrap(),
        }
    }

    #[test]
    fn stem_uses_pattern_app_time_and_rand() {
        let stem = file_stem("{app}_{stamp}_{rand}", &captured(), 1, "482913");
        assert_eq!(stem, "google-chrome_261126143005_482913");
    }

    #[test]
    fn saved_file_and_history_share_the_name() {
        let dir = tempfile::tempdir().unwrap();
        let cap = captured();
        let saved = save_file(dir.path(), "shot", &cap.image, &EncodeOptions::default()).unwrap();
        assert_eq!(saved, dir.path().join("shot.png"));
        let again = save_file(dir.path(), "shot", &cap.image, &EncodeOptions::default()).unwrap();
        assert_eq!(again, dir.path().join("shot (2).png"));
        let back = image::open(&saved).unwrap().to_rgba8();
        assert_eq!(back.dimensions(), (640, 320));

        let mut store = HistoryStore::open(&dir.path().join("history")).unwrap();
        let rec = add_to_history(&mut store, &cap, "shot", 6).unwrap();
        assert_eq!(rec.image_path.file_name().unwrap(), "shot.png");
        assert_eq!(rec.app.as_deref(), Some("Google Chrome"));
        let thumb = image::open(&rec.thumb_path).unwrap();
        assert_eq!((thumb.width(), thumb.height()), (320, 160));
    }

    #[test]
    fn jpeg_gets_jpg_extension() {
        let dir = tempfile::tempdir().unwrap();
        let opts = EncodeOptions {
            format: ImageFormat::Jpeg,
            ..EncodeOptions::default()
        };
        let p = save_file(dir.path(), "shot", &captured().image, &opts).unwrap();
        assert_eq!(p, dir.path().join("shot.jpg"));
    }
}
```
Add `pub mod deliver;` to `lib.rs`.

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-app deliver`
Expected: compile errors.

- [ ] **Step 3: Implement**

```rust
//! Turning a composed image into files: the saved file and the history entry share
//! one expanded name. No Tauri types, so it is tested with temp folders.

use chrono::{DateTime, Local};
use image::RgbaImage;
use snapjaw_core::error::Result;
use snapjaw_core::filename::{NameContext, expand_pattern};
use snapjaw_core::history::{CaptureRecord, HistoryStore, NewCapture};
use snapjaw_core::mode::CaptureMode;
use snapjaw_core::output::{EncodeOptions, ImageFormat, encode, thumbnail, write_new_file};
use std::path::{Path, PathBuf};

/// Longest side of history thumbnails, in pixels.
pub const THUMB_SIDE: u32 = 320;

pub struct Captured {
    pub image: RgbaImage,
    pub mode: CaptureMode,
    /// Raw app name for `{app}` and the history entry.
    pub app: Option<String>,
    pub at: DateTime<Local>,
}

/// File name (no extension) for this capture; `n` is the session counter and
/// `rand` the `{rand}` digits.
pub fn file_stem(pattern: &str, cap: &Captured, n: u32, rand: &str) -> String {
    expand_pattern(
        pattern,
        &NameContext {
            at: cap.at.naive_local(),
            mode: cap.mode,
            n,
            app: cap.app.as_deref(),
            rand,
        },
    )
}

/// Encode with the output settings and write `dir/<stem>.<ext>` without
/// overwriting anything.
pub fn save_file(
    dir: &Path,
    stem: &str,
    image: &RgbaImage,
    opts: &EncodeOptions,
) -> Result<PathBuf> {
    let bytes = encode(image, opts)?;
    write_new_file(dir, stem, opts.format.extension(), &bytes)
}

/// History always stores PNG (lossless) at the user's PNG level, plus a thumbnail.
pub fn add_to_history(
    store: &mut HistoryStore,
    cap: &Captured,
    stem: &str,
    png_level: u8,
) -> Result<CaptureRecord> {
    let png = EncodeOptions {
        format: ImageFormat::Png,
        png_level,
        ..EncodeOptions::default()
    };
    let image_png = encode(&cap.image, &png)?;
    let thumb_png = encode(&thumbnail(&cap.image, THUMB_SIDE), &png)?;
    store.insert(NewCapture {
        created_at: cap.at.timestamp_millis(),
        mode: cap.mode,
        width: cap.image.width(),
        height: cap.image.height(),
        image_png: &image_png,
        thumb_png: &thumb_png,
        file_stem: stem,
        app: cap.app.as_deref(),
    })
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-app deliver`
Expected: 3 passed.

- [ ] **Step 5: Lint and commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add app/src
git commit -m "feat(app): Save captures and add them to history under one name

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Desktop units

The 1a follow-up "xcap units differ by OS" is resolved like this: overlay windows are placed with the frame bounds as given by xcap, interpreted as Tauri **logical** coordinates on macOS (Tauri's logical unit is the point) and **physical** coordinates on Windows/X11. Inside an overlay, a CSS pixel is 1 desktop unit on macOS and `devicePixelRatio` units elsewhere; the overlay converts pointer positions to desktop units itself (Task 8) and Rust crops in desktop units. Tauri's cursor position on macOS is points × the primary monitor's scale (tao `util::cursor_position`).

**Files:**
- Create: `app/src/coords.rs`
- Modify: `app/src/lib.rs` (`pub mod coords;`)

**Interfaces:**
- Produces:
  - `coords::Units { Points, Physical }` (serde `"points"`/`"physical"`), `Units::current()`, `Units::per_css(dpr) -> f64`
  - `coords::cursor_to_desktop(x: f64, y: f64, Units, primary_scale: f64) -> (i32, i32)`

- [ ] **Step 1: Write the failing tests**

Create `app/src/coords.rs` with only:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_css() {
        assert_eq!(Units::Points.per_css(2.0), 1.0);
        assert_eq!(Units::Physical.per_css(1.5), 1.5);
    }

    #[test]
    fn cursor_mapping_per_platform() {
        assert_eq!(
            cursor_to_desktop(2000.0, 1000.0, Units::Points, 2.0),
            (1000, 500)
        );
        assert_eq!(
            cursor_to_desktop(-200.0, 20.0, Units::Points, 2.0),
            (-100, 10)
        );
        assert_eq!(
            cursor_to_desktop(150.4, 20.6, Units::Physical, 2.0),
            (150, 21)
        );
        assert_eq!(cursor_to_desktop(10.0, 10.0, Units::Points, 0.0), (10, 10));
    }
}
```
Add `pub mod coords;` to `lib.rs`.

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-app coords`
Expected: compile errors.

- [ ] **Step 3: Implement**

```rust
//! Desktop units: what `xcap` (and so `snapjaw-core`) reports. Logical points on
//! macOS; physical pixels on Windows (per-monitor DPI aware) and X11.
//!
//! Overlay windows are placed with the frame bounds in these units: as Tauri
//! *logical* coordinates on macOS (Tauri's logical unit is the point there) and
//! *physical* coordinates elsewhere. Inside an overlay one CSS pixel is one point on
//! macOS and `devicePixelRatio` physical pixels elsewhere; the overlay UI converts
//! with `units_per_css` (see `ui/src/overlay/coords.ts`).

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Units {
    Points,
    Physical,
}

impl Units {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Units::Points
        } else {
            Units::Physical
        }
    }

    /// Desktop units per CSS pixel in a webview whose `devicePixelRatio` is `dpr`.
    pub fn per_css(self, dpr: f64) -> f64 {
        match self {
            Units::Points => 1.0,
            Units::Physical => dpr,
        }
    }
}

/// Tauri's cursor position (`AppHandle::cursor_position`) → desktop units. On
/// macOS Tauri reports points × the *primary* monitor's scale (tao
/// `util::cursor_position`); elsewhere it is already physical pixels.
pub fn cursor_to_desktop(x: f64, y: f64, units: Units, primary_scale: f64) -> (i32, i32) {
    let k = match units {
        Units::Points if primary_scale > 0.0 => primary_scale,
        _ => 1.0,
    };
    ((x / k).round() as i32, (y / k).round() as i32)
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-app coords`
Expected: 2 passed.

- [ ] **Step 5: Lint and commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add app/src
git commit -m "feat(app): Map overlay and cursor coordinates to desktop units

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Capture session

**Files:**
- Create: `app/src/session.rs`
- Modify: `app/src/lib.rs` (`pub mod session;`)

**Interfaces:**
- Consumes: `coords::Units` (Task 4); core `crop`, `compose_areas`, `window_at`, `FrozenFrames`, `WindowInfo`, `CaptureSettings`, `OutputResolution`
- Produces:
  - `session::OverlayMode { Region, Window, Screen }`
  - `session::Session { id: u64, action, overlay: OverlayMode, frozen: bool, frames: FrozenFrames, windows: Vec<WindowInfo>, frontmost_app: Option<String>, started_at: DateTime<Local>, focus_monitor: Option<u32>, shown: bool }`
  - `session::Selection` (serde, tag `kind`): `Areas { rects: Vec<Rect> }`, `Window { id: u32 }`, `Screen { monitor_id: u32 }`, `AllScreens`
  - `session::Composed { image, mode: CaptureMode, app: Option<String> }`
  - `session::compose(&FrozenFrames, &[WindowInfo], frontmost_app: Option<&str>, &Selection, &CaptureSettings, OutputResolution) -> Result<Composed>`: one area = `Region`, several = `Multi` (layout, gap fill, padding from settings), window = its bounds and its app name, screen = that monitor, all screens = desktop bounds.
  - `session::monitor_under(&FrozenFrames, Option<(i32, i32)>) -> Option<u32>`, `session::window_under(&[WindowInfo], x, y) -> Option<u32>`
  - `session::IdRect { id, x, y, width, height }`, `session::OverlayInit { session_id, mode, monitor_id, bounds, image_width, image_height, units, frame_url: Option<String>, windows, monitors, multi, magnifier_zoom }` (camelCase JSON)
  - `Session::overlay_init(&self, frame_index, &CaptureSettings, Units, windows_os: bool) -> Option<OverlayInit>`
  - `session::FRAME_SCHEME = "snapjaw"`, `session::frame_url(windows_os, session_id, monitor_id) -> String`, `session::parse_frame_path(&str) -> Option<(u64, u32)>`

- [ ] **Step 1: Write the failing tests**

Create `app/src/session.rs` with only:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use snapjaw_core::frames::MonitorFrame;

    const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);

    fn frames() -> FrozenFrames {
        FrozenFrames {
            frames: vec![
                MonitorFrame {
                    monitor_id: 1,
                    bounds: Rect::new(0, 0, 100, 50),
                    image: RgbaImage::from_pixel(200, 100, RED),
                },
                MonitorFrame {
                    monitor_id: 2,
                    bounds: Rect::new(100, 0, 100, 50),
                    image: RgbaImage::from_pixel(100, 50, RED),
                },
            ],
        }
    }

    fn window(id: u32, app: &str, bounds: Rect) -> WindowInfo {
        WindowInfo {
            id,
            pid: 7,
            app_name: app.into(),
            title: "private".into(),
            bounds,
            z: 1,
            minimized: false,
        }
    }

    fn run(sel: Selection) -> Result<Composed> {
        let windows = vec![window(9, "Safari", Rect::new(10, 10, 20, 10))];
        compose(
            &frames(),
            &windows,
            Some("Terminal"),
            &sel,
            &CaptureSettings::default(),
            OutputResolution::Native,
        )
    }

    #[test]
    fn single_area_is_region_and_several_are_multi() {
        let c = run(Selection::Areas {
            rects: vec![Rect::new(0, 0, 10, 10)],
        })
        .unwrap();
        assert_eq!(
            (c.mode, c.image.dimensions()),
            (CaptureMode::Region, (20, 20))
        );
        assert_eq!(c.app.as_deref(), Some("Terminal"));
        let c = run(Selection::Areas {
            rects: vec![Rect::new(0, 0, 10, 10), Rect::new(20, 0, 10, 10)],
        })
        .unwrap();
        assert_eq!(c.mode, CaptureMode::Multi);
        assert!(matches!(
            run(Selection::Areas { rects: vec![] }),
            Err(Error::EmptySelection)
        ));
    }

    #[test]
    fn window_uses_its_bounds_and_app() {
        let c = run(Selection::Window { id: 9 }).unwrap();
        assert_eq!(c.mode, CaptureMode::Window);
        assert_eq!(c.image.dimensions(), (40, 20));
        assert_eq!(c.app.as_deref(), Some("Safari"));
        assert!(run(Selection::Window { id: 1 }).is_err());
    }

    #[test]
    fn screen_and_all_screens() {
        let c = run(Selection::Screen { monitor_id: 2 }).unwrap();
        assert_eq!(
            (c.mode, c.image.dimensions()),
            (CaptureMode::Screen, (100, 50))
        );
        let c = run(Selection::AllScreens).unwrap();
        assert_eq!(
            (c.mode, c.image.dimensions()),
            (CaptureMode::AllScreens, (400, 100))
        );
        assert_eq!(c.image.get_pixel(399, 99).0[3], 255);
    }

    #[test]
    fn selection_json_from_the_overlay() {
        let s: Selection = serde_json::from_str(
            r#"{"kind":"areas","rects":[{"x":1,"y":2,"width":3,"height":4}]}"#,
        )
        .unwrap();
        assert_eq!(
            s,
            Selection::Areas {
                rects: vec![Rect::new(1, 2, 3, 4)]
            }
        );
        let s: Selection = serde_json::from_str(r#"{"kind":"window","id":5}"#).unwrap();
        assert_eq!(s, Selection::Window { id: 5 });
        let s: Selection = serde_json::from_str(r#"{"kind":"screen","monitor_id":2}"#).unwrap();
        assert_eq!(s, Selection::Screen { monitor_id: 2 });
    }

    fn session(overlay: OverlayMode, frozen: bool) -> Session {
        Session {
            id: 42,
            action: HotkeyAction::CaptureRegion,
            overlay,
            frozen,
            frames: frames(),
            windows: vec![window(9, "Safari", Rect::new(10, 10, 20, 10))],
            frontmost_app: None,
            started_at: Local::now(),
            focus_monitor: Some(1),
            shown: false,
        }
    }

    #[test]
    fn overlay_init_carries_geometry_but_no_names() {
        let cap = CaptureSettings {
            multi_capture: true,
            ..CaptureSettings::default()
        };
        let init = session(OverlayMode::Window, true)
            .overlay_init(0, &cap, Units::Points, false)
            .unwrap();
        assert_eq!(init.monitor_id, 1);
        assert_eq!((init.image_width, init.image_height), (200, 100));
        assert_eq!(
            init.frame_url.as_deref(),
            Some("snapjaw://localhost/frame/42/1")
        );
        assert_eq!(init.windows.len(), 1);
        assert_eq!(init.monitors.len(), 2);
        assert!(!init.multi, "multi-capture applies to region mode only");
        let json = serde_json::to_string(&init).unwrap();
        assert!(!json.contains("Safari") && !json.contains("private"));
        assert!(json.contains("\"sessionId\":42"));

        let region = session(OverlayMode::Region, false)
            .overlay_init(1, &cap, Units::Physical, true)
            .unwrap();
        assert!(region.multi);
        assert!(region.windows.is_empty());
        assert_eq!(region.frame_url, None);
        assert!(
            session(OverlayMode::Region, true)
                .overlay_init(5, &cap, Units::Points, false)
                .is_none()
        );
    }

    #[test]
    fn frame_urls_round_trip() {
        assert_eq!(frame_url(true, 3, 7), "http://snapjaw.localhost/frame/3/7");
        assert_eq!(parse_frame_path("/frame/3/7"), Some((3, 7)));
        assert_eq!(parse_frame_path("frame/3/7"), Some((3, 7)));
        assert_eq!(parse_frame_path("/frame/x/7"), None);
        assert_eq!(parse_frame_path("/frame/3/7/8"), None);
        assert_eq!(parse_frame_path("/other/3/7"), None);
    }

    #[test]
    fn monitor_and_window_lookup() {
        assert_eq!(monitor_under(&frames(), Some((150, 10))), Some(2));
        assert_eq!(monitor_under(&frames(), None), None);
        let w = vec![window(9, "Safari", Rect::new(10, 10, 20, 10))];
        assert_eq!(window_under(&w, 15, 15), Some(9));
        assert_eq!(window_under(&w, 0, 0), None);
    }
}
```
Add `pub mod session;` to `lib.rs`.

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-app session`
Expected: compile errors.

- [ ] **Step 3: Implement**

```rust
//! One capture from freeze to result: the frozen frames, the window list taken at
//! the same moment, what each overlay needs to draw, and turning the user's
//! selection into an image.

use crate::coords::Units;
use chrono::{DateTime, Local};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use snapjaw_core::capture::{WindowInfo, window_at};
use snapjaw_core::compose::{OutputResolution, compose_areas, crop};
use snapjaw_core::error::{Error, Result};
use snapjaw_core::frames::FrozenFrames;
use snapjaw_core::geometry::Rect;
use snapjaw_core::hotkeys::HotkeyAction;
use snapjaw_core::mode::CaptureMode;
use snapjaw_core::settings::CaptureSettings;

/// What the overlay lets the user pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayMode {
    Region,
    Window,
    Screen,
}

pub struct Session {
    pub id: u64,
    pub action: HotkeyAction,
    pub overlay: OverlayMode,
    /// `false` = freeze off: the overlay is see-through and pixels are grabbed after
    /// the selection.
    pub frozen: bool,
    pub frames: FrozenFrames,
    /// Pickable windows, front to back, without SnapJaw's own.
    pub windows: Vec<WindowInfo>,
    /// For `{app}` when the capture is not a window capture.
    pub frontmost_app: Option<String>,
    pub started_at: DateTime<Local>,
    /// Monitor under the cursor when the capture started; its overlay takes focus.
    pub focus_monitor: Option<u32>,
    /// Set when the first overlay reports it has drawn its frame.
    pub shown: bool,
}

/// The user's choice, in desktop units.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Selection {
    Areas { rects: Vec<Rect> },
    Window { id: u32 },
    Screen { monitor_id: u32 },
    AllScreens,
}

/// Composed result plus the name inputs.
pub struct Composed {
    pub image: RgbaImage,
    pub mode: CaptureMode,
    pub app: Option<String>,
}

/// Build the output image for `selection` from `frames` (the frozen frames, or a
/// fresh grab when freeze is off).
pub fn compose(
    frames: &FrozenFrames,
    windows: &[WindowInfo],
    frontmost_app: Option<&str>,
    selection: &Selection,
    capture: &CaptureSettings,
    resolution: OutputResolution,
) -> Result<Composed> {
    let front = frontmost_app.map(str::to_string);
    match selection {
        Selection::Areas { rects } => {
            let rects: Vec<Rect> = rects.iter().copied().filter(|r| !r.is_empty()).collect();
            match rects.as_slice() {
                [] => Err(Error::EmptySelection),
                [one] => Ok(Composed {
                    image: crop(frames, *one, capture.gap_fill, resolution)?,
                    mode: CaptureMode::Region,
                    app: front,
                }),
                many => Ok(Composed {
                    image: compose_areas(
                        frames,
                        many,
                        capture.multi_layout,
                        capture.gap_fill,
                        capture.stack_padding,
                        resolution,
                    )?,
                    mode: CaptureMode::Multi,
                    app: front,
                }),
            }
        }
        Selection::Window { id } => {
            let w = windows
                .iter()
                .find(|w| w.id == *id)
                .ok_or(Error::EmptySelection)?;
            Ok(Composed {
                image: crop(frames, w.bounds, capture.gap_fill, resolution)?,
                mode: CaptureMode::Window,
                app: Some(w.app_name.clone()).filter(|a| !a.is_empty()),
            })
        }
        Selection::Screen { monitor_id } => {
            let f = frames
                .frames
                .iter()
                .find(|f| f.monitor_id == *monitor_id)
                .ok_or(Error::OutsideScreens)?;
            Ok(Composed {
                image: crop(frames, f.bounds, capture.gap_fill, resolution)?,
                mode: CaptureMode::Screen,
                app: front,
            })
        }
        Selection::AllScreens => {
            let all = frames.desktop_bounds().ok_or(Error::OutsideScreens)?;
            Ok(Composed {
                image: crop(frames, all, capture.gap_fill, resolution)?,
                mode: CaptureMode::AllScreens,
                app: front,
            })
        }
    }
}

/// Monitor under a desktop point, for "active screen" without confirmation.
pub fn monitor_under(frames: &FrozenFrames, point: Option<(i32, i32)>) -> Option<u32> {
    let (x, y) = point?;
    frames.monitor_at(x, y).map(|f| f.monitor_id)
}

/// Window under a desktop point (front to back list).
pub fn window_under(windows: &[WindowInfo], x: i32, y: i32) -> Option<u32> {
    window_at(windows, x, y).map(|w| w.id)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdRect {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl IdRect {
    fn new(id: u32, r: Rect) -> Self {
        Self {
            id,
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }
}

/// Everything one overlay window needs. Coordinates are desktop units.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayInit {
    pub session_id: u64,
    pub mode: OverlayMode,
    pub monitor_id: u32,
    pub bounds: IdRect,
    pub image_width: u32,
    pub image_height: u32,
    pub units: Units,
    /// `None` when freeze is off (nothing to draw).
    pub frame_url: Option<String>,
    /// Window rectangles only: no titles or app names reach the UI.
    pub windows: Vec<IdRect>,
    pub monitors: Vec<IdRect>,
    pub multi: bool,
    pub magnifier_zoom: u8,
}

impl Session {
    pub fn overlay_init(
        &self,
        frame_index: usize,
        capture: &CaptureSettings,
        units: Units,
        windows_os: bool,
    ) -> Option<OverlayInit> {
        let f = self.frames.frames.get(frame_index)?;
        Some(OverlayInit {
            session_id: self.id,
            mode: self.overlay,
            monitor_id: f.monitor_id,
            bounds: IdRect::new(f.monitor_id, f.bounds),
            image_width: f.image.width(),
            image_height: f.image.height(),
            units,
            frame_url: self
                .frozen
                .then(|| frame_url(windows_os, self.id, f.monitor_id)),
            windows: if self.overlay == OverlayMode::Window {
                self.windows
                    .iter()
                    .map(|w| IdRect::new(w.id, w.bounds))
                    .collect()
            } else {
                Vec::new()
            },
            monitors: self
                .frames
                .frames
                .iter()
                .map(|m| IdRect::new(m.monitor_id, m.bounds))
                .collect(),
            multi: capture.multi_capture && self.overlay == OverlayMode::Region,
            magnifier_zoom: capture.magnifier_zoom,
        })
    }
}

/// URI scheme serving frozen frames as raw RGBA, so frames never pass through
/// JSON IPC or temp files (spec §3 "Fast freeze").
pub const FRAME_SCHEME: &str = "snapjaw";

/// Windows' WebView2 serves custom schemes as `http://<scheme>.localhost/`.
pub fn frame_url(windows_os: bool, session_id: u64, monitor_id: u32) -> String {
    if windows_os {
        format!("http://{FRAME_SCHEME}.localhost/frame/{session_id}/{monitor_id}")
    } else {
        format!("{FRAME_SCHEME}://localhost/frame/{session_id}/{monitor_id}")
    }
}

/// `/frame/<session>/<monitor>` → ids.
pub fn parse_frame_path(path: &str) -> Option<(u64, u32)> {
    let mut parts = path.trim_start_matches('/').split('/');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("frame"), Some(s), Some(m), None) => Some((s.parse().ok()?, m.parse().ok()?)),
        _ => None,
    }
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-app session`
Expected: 7 passed. `overlay_init_carries_geometry_but_no_names` proves no app name or title reaches the overlay JSON.

- [ ] **Step 5: Lint and commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add app/src
git commit -m "feat(app): Add capture session, selection composing and overlay init data

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: App state and startup helpers

**Files:**
- Create: `app/src/state.rs`, `app/src/startup.rs`
- Modify: `app/src/lib.rs` (`pub mod state;`, `pub mod startup;`)

**Interfaces:**
- Produces:
  - `state::Delivered { image: RgbaImage, history_id: Option<i64>, file_stem: String }`
  - `state::CaptureHandler = Box<dyn Fn(&AppHandle, &Delivered) + Send + Sync>`
  - `state::AfterCaptureHandlers { editor, preview, pin: Option<CaptureHandler> }` with `capabilities()` and `get(AfterCapture)`. **Plan 1c plugs the editor in here** (set `editor` before `app.manage(...)`).
  - `state::AppState { paths, store, settings: Mutex<Settings>, history: Mutex<Option<HistoryStore>>, session: Mutex<Option<Session>>, busy: AtomicBool, next_session: AtomicU64, capture_count: AtomicU32, shortcuts: Mutex<HashMap<u32, HotkeyAction>>, hotkey_status: Mutex<BTreeMap<HotkeyAction, HotkeyStatus>>, handlers: AfterCaptureHandlers }`, `AppState::new(paths, store, settings, history)`, `AppState::settings() -> Settings`
  - `state::lock(&Mutex<T>) -> MutexGuard<T>` (recovers from poisoning)
  - `startup::load_settings(&SettingsStore) -> (Settings, Vec<&'static str>)` (notices for corrupt/newer/unreadable)
  - `startup::open_history(&AppPaths, &Settings) -> (Option<HistoryStore>, Option<&'static str>)` (opens at `history.location` or the default, then purges by age/size; starred kept)
  - `startup::apply_autostart(&AppHandle, bool)`, `startup::first_run(&AppHandle)` (blocking dialogs; call off the main thread)

- [ ] **Step 1: Write the state module**

`app/src/state.rs`:
```rust
//! Shared app state, managed by Tauri.

use crate::dispatch::Capabilities;
use crate::paths::AppPaths;
use crate::registration::HotkeyStatus;
use crate::session::Session;
use image::RgbaImage;
use snapjaw_core::history::HistoryStore;
use snapjaw_core::hotkeys::{AfterCapture, HotkeyAction};
use snapjaw_core::settings::{Settings, SettingsStore};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};
use std::sync::{Mutex, MutexGuard};
use tauri::AppHandle;

/// What an after-capture window receives (plan 1c: editor, preview; phase 2: pin).
pub struct Delivered {
    pub image: RgbaImage,
    pub history_id: Option<i64>,
    pub file_stem: String,
}

pub type CaptureHandler = Box<dyn Fn(&AppHandle, &Delivered) + Send + Sync>;

/// Windows that take over after a capture. Each one left `None` falls back to the
/// Instant route (`dispatch::route`). Plan 1c sets `editor` and `preview`.
#[derive(Default)]
pub struct AfterCaptureHandlers {
    pub editor: Option<CaptureHandler>,
    pub preview: Option<CaptureHandler>,
    pub pin: Option<CaptureHandler>,
}

impl AfterCaptureHandlers {
    pub fn capabilities(&self) -> Capabilities {
        Capabilities {
            editor: self.editor.is_some(),
            preview: self.preview.is_some(),
            pin: self.pin.is_some(),
        }
    }

    pub fn get(&self, route: AfterCapture) -> Option<&CaptureHandler> {
        match route {
            AfterCapture::OpenEditor => self.editor.as_ref(),
            AfterCapture::CopyWithPreview => self.preview.as_ref(),
            AfterCapture::Pin => self.pin.as_ref(),
            AfterCapture::Instant => None,
        }
    }
}

pub struct AppState {
    pub paths: AppPaths,
    pub store: SettingsStore,
    pub settings: Mutex<Settings>,
    /// `None` when history is disabled or could not be opened.
    pub history: Mutex<Option<HistoryStore>>,
    /// The capture whose overlay is open, if any.
    pub session: Mutex<Option<Session>>,
    /// Set from trigger until the capture is delivered or cancelled.
    pub busy: AtomicBool,
    pub next_session: AtomicU64,
    /// `{n}` in file names: captures since launch.
    pub capture_count: AtomicU32,
    /// Registered shortcut id → action.
    pub shortcuts: Mutex<HashMap<u32, HotkeyAction>>,
    pub hotkey_status: Mutex<BTreeMap<HotkeyAction, HotkeyStatus>>,
    pub handlers: AfterCaptureHandlers,
}

impl AppState {
    pub fn new(
        paths: AppPaths,
        store: SettingsStore,
        settings: Settings,
        history: Option<HistoryStore>,
    ) -> Self {
        Self {
            paths,
            store,
            settings: Mutex::new(settings),
            history: Mutex::new(history),
            session: Mutex::new(None),
            busy: AtomicBool::new(false),
            next_session: AtomicU64::new(1),
            capture_count: AtomicU32::new(0),
            shortcuts: Mutex::new(HashMap::new()),
            hotkey_status: Mutex::new(BTreeMap::new()),
            handlers: AfterCaptureHandlers::default(),
        }
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }
}

/// Lock, recovering from a poisoned mutex (a panicked capture thread must not
/// disable the app).
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
```

- [ ] **Step 2: Write the failing startup tests**

Create `app/src/startup.rs` with only:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_settings_give_a_notice() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ nope").unwrap();
        let (settings, notices) = load_settings(&SettingsStore::new(path));
        assert_eq!(settings, Settings::default());
        assert_eq!(notices.len(), 1);
    }

    #[test]
    fn history_opens_at_the_chosen_location_and_can_be_disabled() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_dirs(dir.path(), dir.path(), dir.path());
        let mut s = Settings::default();
        s.history.location = Some(dir.path().join("picked"));
        let (store, notice) = open_history(&paths, &s);
        assert_eq!(store.unwrap().root(), dir.path().join("picked"));
        assert_eq!(notice, None);
        s.history.enabled = false;
        assert!(open_history(&paths, &s).0.is_none());
    }
}
```
Add `pub mod state;` and `pub mod startup;` to `lib.rs`.

- [ ] **Step 3: Run and confirm they fail**

Run: `cargo test -p snapjaw-app startup`
Expected: compile errors (`load_settings`, `open_history`).

- [ ] **Step 4: Implement**

Above the tests in `startup.rs`:
```rust
//! App start: settings, history (with purge), autostart, first-run folder prompt,
//! and applying settings changes.

use crate::paths::AppPaths;
use crate::state::{AppState, lock};
use chrono::Local;
use snapjaw_core::history::{HistoryStore, PurgePolicy};
use snapjaw_core::settings::{Settings, SettingsStore};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

/// Load settings; user-facing notices for anything unusual.
pub fn load_settings(store: &SettingsStore) -> (Settings, Vec<&'static str>) {
    match store.load() {
        Ok(loaded) => {
            let mut notices = Vec::new();
            if loaded.recovered_from_corrupt {
                notices.push("Settings were damaged and have been reset. A backup copy was kept.");
            }
            if loaded.newer_version.is_some() {
                notices.push("Settings come from a newer SnapJaw; unknown options were ignored.");
            }
            (loaded.settings, notices)
        }
        Err(e) => {
            tracing::warn!(error = %e, "settings could not be read; using defaults");
            (
                Settings::default(),
                vec!["Settings could not be read; using defaults."],
            )
        }
    }
}

/// Open history at its root and apply the purge rules; `None` if disabled or broken.
pub fn open_history(
    paths: &AppPaths,
    settings: &Settings,
) -> (Option<HistoryStore>, Option<&'static str>) {
    if !settings.history.enabled {
        return (None, None);
    }
    let store = match HistoryStore::open(&paths.history_root(&settings.history)) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(error = %e, "history could not be opened");
            return (
                None,
                Some("History is unavailable; captures are not being kept."),
            );
        }
    };
    match store.purge(
        &PurgePolicy::from(&settings.history),
        Local::now().timestamp_millis(),
    ) {
        Ok(r) => tracing::info!(
            deleted = r.deleted,
            freed_bytes = r.freed_bytes,
            "history purged"
        ),
        Err(e) => tracing::warn!(error = %e, "history purge failed"),
    }
    (Some(store), None)
}

pub fn apply_autostart(app: &AppHandle, enabled: bool) {
    let launcher = app.autolaunch();
    let result = match launcher.is_enabled() {
        Ok(current) if current == enabled => Ok(()),
        _ if enabled => launcher.enable(),
        _ => launcher.disable(),
    };
    if let Err(e) = result {
        tracing::warn!(error = %e, "launch-at-login could not be changed");
    }
}

/// First run: ask for the save folder. Skipping leaves `save_folder = None`, so each
/// save asks (spec §3). Either way settings are written, so this runs once.
pub fn first_run(app: &AppHandle) {
    let choose = app
        .dialog()
        .message(
            "Where should SnapJaw save your screenshots?\n\n\
             You can skip this. SnapJaw will then ask each time it saves, and you can \
             pick a folder later in Settings.",
        )
        .title("Welcome to SnapJaw")
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Choose Folder…".into(),
            "Skip".into(),
        ))
        .blocking_show();
    let folder = if choose {
        app.dialog()
            .file()
            .set_title("Folder for saved screenshots")
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok())
    } else {
        None
    };
    let state = app.state::<AppState>();
    let mut settings = lock(&state.settings);
    if folder.is_some() {
        settings.output.save_folder = folder;
    }
    if let Err(e) = state.store.save(&settings) {
        tracing::warn!(error = %e, "settings could not be saved");
    }
}
```

- [ ] **Step 5: Run and confirm they pass**

Run: `cargo test -p snapjaw-app startup`
Expected: 2 passed.

- [ ] **Step 6: Lint and commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add app/src
git commit -m "feat(app): Add app state and startup helpers for settings, history and first run

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: The running shell

Glue with no new unit-testable logic beyond two small tests; verified by build and an owner run of the paths that need no overlay UI (tray, all-screens, active screen, CLI, dialogs). Region and window capture are verified after Task 9.

**Files:**
- Create: `app/src/permissions.rs`, `app/src/overlay.rs`, `app/src/frames.rs`, `app/src/flow.rs`, `app/src/shortcuts.rs`, `app/src/tray.rs`, `app/src/commands.rs`
- Modify: `app/src/startup.rs` (add `apply_changes`), `app/src/lib.rs` (final)

**Interfaces:**
- Produces:
  - `flow::trigger(&AppHandle, HotkeyAction)` (hotkeys, tray, CLI; ignored while busy), `flow::finish(&AppHandle, session_id: u64, Selection)`, `flow::cancel(&AppHandle)`, `flow::toast(&AppHandle, &str)`
  - IPC commands: `overlay_init() -> Option<OverlayInit>`, `overlay_ready(session_id)`, `overlay_finish(session_id, selection)`, `overlay_cancel()`, `get_settings() -> Settings`, `save_settings(settings) -> Result<(), String>`, `hotkey_status() -> BTreeMap<HotkeyAction, HotkeyStatus>` (the last three are for plan 1c's settings window)
  - Events: Rust → overlay `overlay:start` (no payload, targeted by label)
  - URI: `snapjaw://localhost/frame/<session>/<monitor>` (Windows: `http://snapjaw.localhost/…`), raw RGBA, `Access-Control-Allow-Origin: *`
  - `overlay::label(i)`, `overlay::index_of(&str)`, `overlay::ensure(&AppHandle, count)`, `overlay::place(&WebviewWindow, Rect, Units)`, `overlay::hide_all(&AppHandle)`
  - `tray::TRAY_ID = "main"`, `tray::action_for(id) -> Option<HotkeyAction>`, `tray::create`, `tray::set_visible`
  - `startup::apply_changes(&AppHandle, old: &Settings, new: &Settings)`
- Behaviour:
  - Start: parse CLI (`help`/`version` print and exit; bad args exit 2), single-instance (must be the first plugin) forwards `capture <mode>` to the running app, logging to the app log dir, macOS accessory app (no Dock icon), settings load with toasts on recovery, history open + purge, hotkeys registered, autostart synced, tray (if enabled), one hidden overlay per monitor, then first-run folder prompt and any CLI capture.
  - Capture: permission check (macOS) → per-hotkey delay → window list once → parallel grab (time logged) → all screens / active screen without confirm go straight to output; region, window and confirmed screen open the overlays. Freeze off: transparent overlays, pixels grabbed after the selection. An overlay that has not drawn within 5 s cancels the capture with a toast.
  - Output (route `Instant` in 1b): clipboard (if enabled) → save (folder from settings, else a folder picker for this capture; cancel = not saved) → history insert → toast; failures give a warning toast and never block the other outputs.

- [ ] **Step 1: Modules**

`app/src/permissions.rs`:
```rust
//! macOS Screen Recording permission. Other platforms need none.

use tauri::AppHandle;

/// `true` when capture may proceed. On macOS without permission this shows a
/// guided dialog (blocking; call off the main thread) and returns `false`.
pub fn ensure_screen_capture(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        if objc2_core_graphics::CGPreflightScreenCaptureAccess() {
            return true;
        }
        explain_missing(app);
        false
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        true
    }
}

#[cfg(target_os = "macos")]
fn explain_missing(app: &AppHandle) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    tracing::info!("screen recording permission missing");
    let open = app
        .dialog()
        .message(
            "SnapJaw needs Screen Recording permission to take screenshots.\n\n\
             Open System Settings → Privacy & Security → Screen Recording, turn SnapJaw on, \
             then try again. macOS may ask you to reopen SnapJaw.",
        )
        .title("Screen Recording permission")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Open System Settings".into(),
            "Cancel".into(),
        ))
        .blocking_show();
    if open {
        // Lists SnapJaw in the pane (the first time macOS also shows its own prompt).
        let _ = objc2_core_graphics::CGRequestScreenCaptureAccess();
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
            .spawn();
    }
}
```

`app/src/overlay.rs`:
```rust
//! One borderless, always-on-top overlay window per monitor. Created hidden at
//! startup; on each capture they are re-created or closed to match the monitor
//! count and moved onto their monitor, then shown once their frame is drawn.

use crate::coords::Units;
use snapjaw_core::geometry::Rect;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};

pub const LABEL_PREFIX: &str = "overlay-";

pub fn label(index: usize) -> String {
    format!("{LABEL_PREFIX}{index}")
}

pub fn index_of(label: &str) -> Option<usize> {
    label.strip_prefix(LABEL_PREFIX)?.parse().ok()
}

/// Exactly `count` overlay windows exist afterwards.
pub fn ensure(app: &AppHandle, count: usize) -> tauri::Result<()> {
    for i in 0..count {
        if app.get_webview_window(&label(i)).is_none() {
            build(app, &label(i))?;
        }
    }
    let mut i = count;
    while let Some(extra) = app.get_webview_window(&label(i)) {
        extra.destroy()?;
        i += 1;
    }
    Ok(())
}

fn build(app: &AppHandle, label: &str) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App("overlay.html".into()))
        .title("SnapJaw")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .accept_first_mouse(true)
        .focused(false)
        .visible(false)
        .build()?;
    #[cfg(target_os = "macos")]
    raise_above_menu_bar(&window)?;
    Ok(window)
}

/// Cover exactly `bounds` (desktop units, see `coords`).
pub fn place(window: &WebviewWindow, bounds: Rect, units: Units) -> tauri::Result<()> {
    match units {
        Units::Points => {
            window.set_position(LogicalPosition::new(
                f64::from(bounds.x),
                f64::from(bounds.y),
            ))?;
            window.set_size(LogicalSize::new(
                f64::from(bounds.width),
                f64::from(bounds.height),
            ))?;
        }
        Units::Physical => {
            // Position first: moving onto a monitor with another DPI may resize the
            // window, so the size is set afterwards.
            window.set_position(PhysicalPosition::new(bounds.x, bounds.y))?;
            window.set_size(PhysicalSize::new(bounds.width, bounds.height))?;
        }
    }
    Ok(())
}

pub fn hide_all(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if index_of(&label).is_some()
            && let Err(e) = window.hide()
        {
            tracing::warn!(error = %e, "could not hide an overlay");
        }
    }
}

/// macOS keeps "always on top" windows below the menu bar and Dock; the overlay
/// must cover them to look like a paused desktop.
#[cfg(target_os = "macos")]
fn raise_above_menu_bar(window: &WebviewWindow) -> tauri::Result<()> {
    let ptr = window.ns_window()? as usize;
    window.run_on_main_thread(move || {
        use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};
        // SAFETY: `ptr` is this window's NSWindow, alive while the window exists,
        // and this closure runs on the main thread.
        let ns: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
        ns.setLevel(1000); // kCGScreenSaverWindowLevel
        ns.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );
        ns.setHasShadow(false);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip() {
        assert_eq!(label(2), "overlay-2");
        assert_eq!(index_of("overlay-2"), Some(2));
        assert_eq!(index_of("editor"), None);
        assert_eq!(index_of("overlay-x"), None);
    }
}
```

`app/src/frames.rs`:
```rust
//! `snapjaw://localhost/frame/<session>/<monitor>`: the frozen frame as raw RGBA.
//! The overlay already knows the size from `OverlayInit`.

use crate::session::parse_frame_path;
use crate::state::{AppState, lock};
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{AppHandle, Manager, UriSchemeContext, UriSchemeResponder, Wry};

pub fn handle(
    ctx: UriSchemeContext<'_, Wry>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = ctx.app_handle().clone();
    let path = request.uri().path().to_string();
    // Copying a 5K frame takes a few ms; keep it off the webview's thread.
    std::thread::spawn(move || responder.respond(response(&app, &path)));
}

fn response(app: &AppHandle, path: &str) -> Response<Vec<u8>> {
    let body = parse_frame_path(path).and_then(|(session_id, monitor_id)| {
        let state = app.state::<AppState>();
        let guard = lock(&state.session);
        let session = guard.as_ref().filter(|s| s.id == session_id)?;
        let frame = session
            .frames
            .frames
            .iter()
            .find(|f| f.monitor_id == monitor_id)?;
        Some(frame.image.as_raw().clone())
    });
    let builder = Response::builder()
        // The overlay page's origin differs from this scheme's.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CACHE_CONTROL, "no-store");
    let built = match body {
        Some(bytes) => builder
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .body(bytes),
        None => builder.status(StatusCode::NOT_FOUND).body(Vec::new()),
    };
    built.unwrap_or_else(|_| Response::new(Vec::new()))
}
```

`app/src/flow.rs`:
```rust
//! The capture flow: trigger → (delay) → freeze → overlay or direct → compose →
//! deliver. Runs on worker threads; the overlay talks back through `commands`.

use crate::coords::{self, Units};
use crate::deliver::{self, Captured};
use crate::dispatch::{self, Outcome, SaveOutcome};
use crate::overlay;
use crate::permissions;
use crate::registration;
use crate::session::{self, Composed, OverlayMode, Selection, Session};
use crate::state::{AppState, Delivered, lock};
use chrono::{DateTime, Local};
use snapjaw_core::capture::{ScreenSource, XcapSource, frontmost_app, pickable_windows};
use snapjaw_core::filename::random_digits;
use snapjaw_core::hotkeys::HotkeyAction;
use snapjaw_core::settings::Settings;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;

/// With freeze off, wait for the hidden overlays to leave the screen before grabbing.
const FREEZE_OFF_SETTLE: Duration = Duration::from_millis(120);
/// An overlay that has not drawn its frame by then is treated as failed.
const OVERLAY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum FlowError {
    #[error(transparent)]
    Core(#[from] snapjaw_core::Error),
    #[error("window error: {0}")]
    Tauri(#[from] tauri::Error),
}

/// Start a capture for `action` (hotkey, tray or CLI). Ignored while another
/// capture is running.
pub fn trigger(app: &AppHandle, action: HotkeyAction) {
    if !registration::implemented(action) {
        tracing::info!(?action, "action is not available in this build");
        return;
    }
    let state = app.state::<AppState>();
    if state.busy.swap(true, Ordering::SeqCst) {
        tracing::info!("capture already in progress; trigger ignored");
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = start(&app, action) {
            fail(&app, &e);
        }
    });
}

fn start(app: &AppHandle, action: HotkeyAction) -> Result<(), FlowError> {
    let state = app.state::<AppState>();
    let settings = state.settings();
    if !permissions::ensure_screen_capture(app) {
        end(app);
        return Ok(());
    }
    let delay = settings.binding(action).map_or(0, |b| b.delay_secs);
    if delay > 0 {
        std::thread::sleep(Duration::from_secs(u64::from(delay)));
    }

    // Window list once per capture (it is slow), before any overlay is visible.
    let own = Some(std::process::id());
    let windows = match XcapSource.list_windows() {
        Ok(list) => pickable_windows(list, own),
        Err(e) => {
            tracing::warn!(error = %e, "window list unavailable");
            Vec::new()
        }
    };
    let front = frontmost_app(&windows, own).map(str::to_string);
    let at = Local::now();
    let started = Instant::now();
    let frames = XcapSource.grab_all()?;
    tracing::info!(
        ms = started.elapsed().as_millis() as u64,
        monitors = frames.frames.len(),
        "screens grabbed"
    );
    let focus_monitor = session::monitor_under(&frames, cursor_desktop(app));

    let overlay_mode = match action {
        HotkeyAction::CaptureAllScreens => {
            return direct(
                app,
                &settings,
                action,
                &frames,
                front,
                Selection::AllScreens,
                at,
            );
        }
        HotkeyAction::CaptureScreen if !settings.capture.screen_confirm => {
            let monitor_id = focus_monitor
                .or_else(|| frames.frames.first().map(|f| f.monitor_id))
                .ok_or(snapjaw_core::Error::OutsideScreens)?;
            return direct(
                app,
                &settings,
                action,
                &frames,
                front,
                Selection::Screen { monitor_id },
                at,
            );
        }
        HotkeyAction::CaptureScreen => OverlayMode::Screen,
        HotkeyAction::CaptureWindow => OverlayMode::Window,
        _ => OverlayMode::Region,
    };
    let session = Session {
        id: state.next_session.fetch_add(1, Ordering::SeqCst),
        action,
        overlay: overlay_mode,
        frozen: settings.effective_freeze(action),
        frames,
        windows,
        frontmost_app: front,
        started_at: at,
        focus_monitor,
        shown: false,
    };
    show_overlays(app, session)
}

fn show_overlays(app: &AppHandle, session: Session) -> Result<(), FlowError> {
    let units = Units::current();
    let count = session.frames.frames.len();
    overlay::ensure(app, count)?;
    for (i, frame) in session.frames.frames.iter().enumerate() {
        if let Some(window) = app.get_webview_window(&overlay::label(i)) {
            overlay::place(&window, frame.bounds, units)?;
        }
    }
    let id = session.id;
    *lock(&app.state::<AppState>().session) = Some(session);
    for i in 0..count {
        // Each overlay pulls its `OverlayInit`, draws, then calls `overlay_ready`.
        app.emit_to(overlay::label(i).as_str(), "overlay:start", ())?;
    }
    // Never leave SnapJaw stuck "busy" behind an overlay that failed to load.
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(OVERLAY_TIMEOUT);
        let stuck = lock(&app.state::<AppState>().session)
            .as_ref()
            .is_some_and(|s| s.id == id && !s.shown);
        if stuck {
            tracing::warn!("overlay did not open in time; capture cancelled");
            cancel(&app);
            toast(&app, "The capture overlay did not open. Please try again.");
        }
    });
    Ok(())
}

/// Modes that need no overlay (all screens, active screen without confirmation).
fn direct(
    app: &AppHandle,
    settings: &Settings,
    action: HotkeyAction,
    frames: &snapjaw_core::frames::FrozenFrames,
    front: Option<String>,
    selection: Selection,
    at: DateTime<Local>,
) -> Result<(), FlowError> {
    let composed = session::compose(
        frames,
        &[],
        front.as_deref(),
        &selection,
        &settings.capture,
        settings.output.resolution,
    );
    end(app);
    deliver_capture(app, settings, action, composed?, at)
}

/// Overlay finished with `selection` for session `session_id`.
pub fn finish(app: &AppHandle, session_id: u64, selection: Selection) {
    let state = app.state::<AppState>();
    let session = {
        let mut guard = lock(&state.session);
        match guard.take() {
            Some(s) if s.id == session_id => s,
            other => {
                *guard = other;
                return;
            }
        }
    };
    overlay::hide_all(app);
    let settings = state.settings();
    let Session {
        action,
        frozen,
        frames,
        windows,
        frontmost_app,
        started_at,
        ..
    } = session;
    let result = (|| {
        let frames = if frozen {
            frames
        } else {
            std::thread::sleep(FREEZE_OFF_SETTLE);
            XcapSource.grab_all()?
        };
        let composed = session::compose(
            &frames,
            &windows,
            frontmost_app.as_deref(),
            &selection,
            &settings.capture,
            settings.output.resolution,
        )?;
        end(app);
        deliver_capture(app, &settings, action, composed, started_at)
    })();
    if let Err(e) = result {
        fail(app, &e);
    }
}

/// Esc in the overlay, or the overlay failed.
pub fn cancel(app: &AppHandle) {
    lock(&app.state::<AppState>().session).take();
    overlay::hide_all(app);
    end(app);
}

fn end(app: &AppHandle) {
    app.state::<AppState>().busy.store(false, Ordering::SeqCst);
}

fn fail(app: &AppHandle, e: &FlowError) {
    tracing::warn!(error = %e, "capture failed");
    lock(&app.state::<AppState>().session).take();
    overlay::hide_all(app);
    end(app);
    toast(app, &format!("Capture failed: {e}"));
}

fn deliver_capture(
    app: &AppHandle,
    settings: &Settings,
    action: HotkeyAction,
    composed: Composed,
    at: DateTime<Local>,
) -> Result<(), FlowError> {
    let state = app.state::<AppState>();
    let route = dispatch::route(
        settings.effective_after_capture(action),
        state.handlers.capabilities(),
    );
    let steps = dispatch::steps(route, &settings.output, settings.history.enabled);
    let cap = Captured {
        image: composed.image,
        mode: composed.mode,
        app: composed.app,
        at,
    };
    let n = state.capture_count.fetch_add(1, Ordering::SeqCst) + 1;
    let stem = deliver::file_stem(
        &settings.output.filename_pattern,
        &cap,
        n,
        &random_digits(6),
    );
    let mut outcome = Outcome::default();

    if steps.copy {
        let image =
            tauri::image::Image::new(cap.image.as_raw(), cap.image.width(), cap.image.height());
        match app.clipboard().write_image(&image) {
            Ok(()) => outcome.copied = true,
            Err(e) => {
                tracing::warn!(error = %e, "clipboard write failed");
                outcome.copy_failed = true;
            }
        }
    }
    if steps.save {
        let folder = settings
            .output
            .save_folder
            .clone()
            .or_else(|| ask_folder(app));
        outcome.save = match folder {
            None => SaveOutcome::NoFolder,
            Some(dir) => {
                match deliver::save_file(&dir, &stem, &cap.image, &settings.output.encode_options())
                {
                    Ok(_) => SaveOutcome::Saved,
                    Err(e) => {
                        tracing::warn!(error = %e, "saving the capture failed");
                        SaveOutcome::Failed
                    }
                }
            }
        };
    }
    let mut history_id = None;
    if steps.history {
        let mut guard = lock(&state.history);
        let added = guard
            .as_mut()
            .map(|store| deliver::add_to_history(store, &cap, &stem, settings.output.png_level));
        match added {
            Some(Ok(record)) => history_id = Some(record.id),
            Some(Err(e)) => {
                tracing::warn!(error = %e, "history insert failed");
                outcome.history_failed = true;
            }
            None => outcome.history_failed = true,
        }
    }
    tracing::info!(
        mode = cap.mode.as_str(),
        width = cap.image.width(),
        height = cap.image.height(),
        copied = outcome.copied,
        save = ?outcome.save,
        history = history_id.is_some(),
        "capture delivered"
    );
    let problem = outcome.copy_failed
        || outcome.history_failed
        || matches!(outcome.save, SaveOutcome::Failed | SaveOutcome::NoFolder);
    if (steps.toast || problem)
        && let Some(text) = dispatch::toast_text(&outcome)
    {
        toast(app, &text);
    }
    if let Some(handler) = state.handlers.get(route) {
        handler(
            app,
            &Delivered {
                image: cap.image,
                history_id,
                file_stem: stem,
            },
        );
    }
    Ok(())
}

/// No save folder chosen yet: ask for this capture only (spec §3, owner decision).
fn ask_folder(app: &AppHandle) -> Option<PathBuf> {
    app.dialog()
        .file()
        .set_title("Choose a folder for this screenshot")
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
}

pub fn toast(app: &AppHandle, text: &str) {
    if let Err(e) = app
        .notification()
        .builder()
        .title("SnapJaw")
        .body(text)
        .show()
    {
        tracing::warn!(error = %e, "notification failed");
    }
}

fn cursor_desktop(app: &AppHandle) -> Option<(i32, i32)> {
    let pos = app.cursor_position().ok()?;
    let primary_scale = app
        .primary_monitor()
        .ok()
        .flatten()
        .map_or(1.0, |m| m.scale_factor());
    Some(coords::cursor_to_desktop(
        pos.x,
        pos.y,
        Units::current(),
        primary_scale,
    ))
}
```

`app/src/shortcuts.rs`:
```rust
//! Global hotkeys: registered from settings; pressing one triggers its capture.

use crate::flow;
use crate::registration::{self, HotkeyStatus};
use crate::state::{AppState, lock};
use snapjaw_core::hotkeys::Platform;
use snapjaw_core::settings::Settings;
use std::collections::HashMap;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let action = lock(&app.state::<AppState>().shortcuts)
                .get(&shortcut.id())
                .copied();
            if let Some(action) = action {
                flow::trigger(app, action);
            }
        })
        .build()
}

/// Replace all registrations with the ones in `settings`. A shortcut the OS
/// refuses is marked `InUse`; the others still work.
pub fn apply(app: &AppHandle, settings: &Settings) {
    let gs = app.global_shortcut();
    if let Err(e) = gs.unregister_all() {
        tracing::warn!(error = %e, "could not clear hotkeys");
    }
    let (register, mut status) = registration::plan(settings, Platform::current());
    let mut map = HashMap::new();
    for (action, accelerator) in register {
        let registered = accelerator
            .parse::<Shortcut>()
            .map_err(|e| e.to_string())
            .and_then(|s| gs.register(s).map(|()| s).map_err(|e| e.to_string()));
        match registered {
            Ok(shortcut) => {
                map.insert(shortcut.id(), action);
                status.insert(action, HotkeyStatus::Registered);
            }
            Err(_) => {
                tracing::warn!(?action, "hotkey could not be registered");
                status.insert(action, HotkeyStatus::InUse);
            }
        }
    }
    let state = app.state::<AppState>();
    *lock(&state.shortcuts) = map;
    *lock(&state.hotkey_status) = status;
}
```

`app/src/tray.rs`:
```rust
//! Tray icon and menu.

use crate::flow;
use snapjaw_core::hotkeys::HotkeyAction;
use tauri::AppHandle;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;

pub const TRAY_ID: &str = "main";

const ITEMS: [(&str, &str, HotkeyAction); 4] = [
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
];

/// Menu item id → capture action.
pub fn action_for(id: &str) -> Option<HotkeyAction> {
    ITEMS.iter().find(|(i, _, _)| *i == id).map(|(_, _, a)| *a)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    for (id, text, _) in ITEMS {
        menu.append(&MenuItem::with_id(app, id, text, true, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        "quit",
        "Quit SnapJaw",
        true,
        None::<&str>,
    )?)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("SnapJaw")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "quit" => app.exit(0),
            id => {
                if let Some(action) = action_for(id) {
                    flow::trigger(app, action);
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Show or hide the tray icon to match the setting, creating it if needed.
pub fn set_visible(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    match app.tray_by_id(TRAY_ID) {
        Some(tray) => tray.set_visible(visible),
        None if visible => create(app),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_map_to_actions() {
        assert_eq!(
            action_for("capture_region"),
            Some(HotkeyAction::CaptureRegion)
        );
        assert_eq!(
            action_for("capture_all"),
            Some(HotkeyAction::CaptureAllScreens)
        );
        assert_eq!(action_for("quit"), None);
    }
}
```

`app/src/commands.rs`:
```rust
//! IPC commands for the overlay (1b) and the settings window (plan 1c).

use crate::coords::Units;
use crate::flow;
use crate::overlay;
use crate::registration::HotkeyStatus;
use crate::session::{OverlayInit, Selection};
use crate::startup;
use crate::state::{AppState, lock};
use snapjaw_core::hotkeys::HotkeyAction;
use snapjaw_core::settings::Settings;
use std::collections::BTreeMap;
use tauri::{AppHandle, State, WebviewWindow};

/// What the calling overlay window should show, or `None` if no capture is open.
#[tauri::command]
pub fn overlay_init(window: WebviewWindow, state: State<'_, AppState>) -> Option<OverlayInit> {
    let index = overlay::index_of(window.label())?;
    let capture = state.settings().capture;
    lock(&state.session)
        .as_ref()?
        .overlay_init(index, &capture, Units::current(), cfg!(windows))
}

/// The overlay has drawn its frame: show it. The one under the cursor takes focus.
#[tauri::command]
pub fn overlay_ready(
    window: WebviewWindow,
    state: State<'_, AppState>,
    session_id: u64,
) -> Result<(), String> {
    let focus = {
        let mut guard = lock(&state.session);
        let Some(session) = guard.as_mut().filter(|s| s.id == session_id) else {
            return Ok(());
        };
        session.shown = true;
        let index = overlay::index_of(window.label());
        let monitor = index
            .and_then(|i| session.frames.frames.get(i))
            .map(|f| f.monitor_id);
        monitor.is_some() && monitor == session.focus_monitor
    };
    window.show().map_err(|e| e.to_string())?;
    if focus {
        window.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn overlay_finish(app: AppHandle, session_id: u64, selection: Selection) {
    std::thread::spawn(move || flow::finish(&app, session_id, selection));
}

#[tauri::command]
pub fn overlay_cancel(app: AppHandle) {
    flow::cancel(&app);
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

/// Normalise, write and apply. Errors carry no paths.
#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<(), String> {
    let mut new = settings;
    new.normalize();
    state.store.save(&new).map_err(|e| e.to_string())?;
    let old = std::mem::replace(&mut *lock(&state.settings), new.clone());
    startup::apply_changes(&app, &old, &new);
    Ok(())
}

#[tauri::command]
pub fn hotkey_status(state: State<'_, AppState>) -> BTreeMap<HotkeyAction, HotkeyStatus> {
    lock(&state.hotkey_status).clone()
}
```

In `app/src/startup.rs`, add `use crate::shortcuts;` and `use crate::tray;` to the imports, and insert before `#[cfg(test)]`:
```rust
/// Apply what changed between `old` and `new` (called after `save_settings`).
pub fn apply_changes(app: &AppHandle, old: &Settings, new: &Settings) {
    if old.hotkeys != new.hotkeys {
        shortcuts::apply(app, new);
    }
    if old.general.launch_at_login != new.general.launch_at_login {
        apply_autostart(app, new.general.launch_at_login);
    }
    if old.general.show_tray_icon != new.general.show_tray_icon
        && let Err(e) = tray::set_visible(app, new.general.show_tray_icon)
    {
        tracing::warn!(error = %e, "tray icon could not be changed");
    }
    if old.history.enabled != new.history.enabled || old.history.location != new.history.location {
        // Moving existing history to a new location is plan 1c's settings flow.
        let state = app.state::<AppState>();
        let (store, notice) = open_history(&state.paths, new);
        *lock(&state.history) = store;
        if let Some(text) = notice {
            crate::flow::toast(app, text);
        }
    }
}
```

Replace `app/src/lib.rs` with:
```rust
//! SnapJaw desktop shell (Tauri 2) on top of `snapjaw-core`.

pub mod cli;
pub mod commands;
pub mod coords;
pub mod deliver;
pub mod dispatch;
pub mod flow;
pub mod frames;
pub mod logging;
pub mod overlay;
pub mod paths;
pub mod permissions;
pub mod registration;
pub mod session;
pub mod shortcuts;
pub mod startup;
pub mod state;
pub mod tray;

use crate::cli::Cli;
use crate::paths::AppPaths;
use crate::state::AppState;
use snapjaw_core::settings::SettingsStore;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let initial = match cli::parse(&args) {
        Cli::Print(text) => {
            println!("{text}");
            return;
        }
        Cli::Fail(message) => {
            eprintln!("snapjaw: {message}\n\n{}", cli::USAGE);
            std::process::exit(2);
        }
        other => other,
    };

    tauri::Builder::default()
        // Must be first: a second launch forwards its arguments here and exits.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Cli::Capture(action) = cli::parse(argv.get(1..).unwrap_or_default()) {
                flow::trigger(app, action);
            }
        }))
        .plugin(shortcuts::plugin())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .register_asynchronous_uri_scheme_protocol(session::FRAME_SCHEME, frames::handle)
        .invoke_handler(tauri::generate_handler![
            commands::overlay_init,
            commands::overlay_ready,
            commands::overlay_finish,
            commands::overlay_cancel,
            commands::get_settings,
            commands::save_settings,
            commands::hotkey_status,
        ])
        .setup(move |app| {
            setup(app.handle(), initial)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the SnapJaw app")
        .run(|_app, event| {
            // SnapJaw lives in the tray: closing the last window must not quit.
            if let tauri::RunEvent::ExitRequested {
                api, code: None, ..
            } = event
            {
                api.prevent_exit();
            }
        });
}

fn setup(app: &tauri::AppHandle, initial: Cli) -> Result<(), Box<dyn std::error::Error>> {
    let resolver = app.path();
    let paths = AppPaths::from_dirs(
        &resolver.app_config_dir()?,
        &resolver.app_data_dir()?,
        &resolver.app_log_dir()?,
    );
    if let Err(e) = logging::init(&paths.log_dir) {
        eprintln!("SnapJaw: file logging is off: {e}");
    }
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "SnapJaw starting");
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory)?;

    let first_run = !paths.settings_file.exists();
    let store = SettingsStore::new(paths.settings_file.clone());
    let (settings, mut notices) = startup::load_settings(&store);
    let (history, history_notice) = startup::open_history(&paths, &settings);
    notices.extend(history_notice);
    app.manage(AppState::new(paths, store, settings.clone(), history));

    shortcuts::apply(app, &settings);
    startup::apply_autostart(app, settings.general.launch_at_login);
    if settings.general.show_tray_icon {
        tray::create(app)?;
    }
    let monitors = app.available_monitors().map_or(1, |m| m.len()).max(1);
    overlay::ensure(app, monitors)?;

    // Dialogs block, so they run off the main thread.
    let app = app.clone();
    std::thread::spawn(move || {
        for text in notices {
            flow::toast(&app, text);
        }
        if first_run {
            startup::first_run(&app);
        }
        if let Cli::Capture(action) = initial {
            flow::trigger(&app, action);
        }
    });
    Ok(())
}
```

- [ ] **Step 2: Build and test**

```bash
pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
pnpm tauri build --debug --no-bundle
./target/debug/snapjaw --help
./target/debug/snapjaw capture nope; echo "exit=$?"
```
Expected: clean lint; all tests pass (`overlay::tests::labels_round_trip`, `tray::tests::menu_ids_map_to_actions` among them); `--help` prints the usage and exits without starting the app; the bad command prints `snapjaw: unknown capture mode: nope`, the usage, and `exit=2`. Do not run the app without arguments.

- [ ] **Step 3: Commit**

```bash
git add app/src
git commit -m "feat(app): Wire tray, hotkeys, single instance, capture flow and output

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 4: OWNER RUN — shell smoke test on macOS (no overlay UI yet)**

Ask the owner to start from a clean state and run `pnpm tauri dev` from the repo root (first run: settings file absent; to repeat the first-run check later, quit SnapJaw and delete `~/Library/Application Support/org.snapjaw.desktop/settings.json`). Check:
1. A "Welcome to SnapJaw" dialog asks for a save folder. Click **Skip**.
2. A SnapJaw icon appears in the menu bar, and no Dock icon.
3. Tray → **Capture All Screens**: if Screen Recording is not yet granted, the "Screen Recording permission" dialog appears and **Open System Settings** opens the Screen Recording pane. Under `pnpm tauri dev`, macOS attributes the permission to the terminal app that started it, so grant that entry if it is off, then quit SnapJaw and re-run `pnpm tauri dev`. (A bundled SnapJaw.app gets its own entry; that is checked with the release build in plan 1c.)
4. Tray → **Capture All Screens** again: a folder picker asks where to save (no folder set). Pick `/tmp`. Expect a toast "Copied to clipboard and saved.", the image in the clipboard (paste into Preview → New from Clipboard), a file `/tmp/<app>_<ddmmyyhhmmss>_<6 digits>.png`, and the same name under `~/Library/Application Support/org.snapjaw.desktop/history/<MM-YYYY>/`.
5. Tray → **Capture All Screens**, cancel the folder picker: toast "Copied to clipboard. Not saved: no folder chosen."
6. Press **Alt+Shift+3** with the pointer on a secondary screen: that screen alone is captured.
7. In another terminal: `./target/debug/snapjaw capture all-screens` while the app runs: the running app captures; the second process exits immediately.
8. `~/Library/Logs/org.snapjaw.desktop/snapjaw.log` contains `screens grabbed` with `ms=…` and `capture delivered` lines, and no file names, folder names, app names or window titles.
Do not test Alt+Shift+1/2 yet (the overlay page is still a placeholder; such a capture is cancelled after 5 s with a toast). Report the results and the logged `ms` values to the controller.

---

### Task 8: Overlay logic in TypeScript

**Files:**
- Create: `ui/src/overlay/types.ts`, `coords.ts`, `coords.test.ts`, `selection.ts`, `selection.test.ts`, `loupe.ts`, `loupe.test.ts`
- Delete: `ui/src/overlay/smoke.test.ts`

**Interfaces:**
- Produces (TS):
  - `types.ts`: `Rect`, `IdRect`, `OverlayMode`, `Units`, `OverlayInit`, `Selection` (mirror `session.rs`)
  - `coords.ts`: `Frame { originX, originY, unitsPerCss }`, `Point`, `unitsPerCss(units, dpr)`, `cssToDesktop(frame, x, y)`, `desktopRectToCss(frame, rect)`, `rectFromPoints(a, b)`, `contains(rect, p)`, `hit(rects, p)` (front to back)
  - `selection.ts`: `RegionState`, `initial(multi)`, `press(s, p, shift)`, `move(s, p)`, `release(s) -> { state, done: Rect[] | null }`, `confirm(s)`, `visible(s)`, `CLICK_SLOP = 3`. Rules: plain drag selects and finishes on release; with multi-capture, Shift+drag adds and continues, a click on an area removes it, a plain drag adds and finishes, Enter finishes.
  - `loupe.ts`: `loupeSource(cursorX, cursorY, imagePerCss, zoom, loupeCss, dpr) -> { sx, sy, sw, sh }`, `sizeLabel(w, h, scale)`

- [ ] **Step 1: Write the failing tests**

`ui/src/overlay/coords.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { contains, cssToDesktop, desktopRectToCss, hit, rectFromPoints, unitsPerCss } from './coords';

describe('coords', () => {
  it('uses points on macOS and physical pixels elsewhere', () => {
    expect(unitsPerCss('points', 2)).toBe(1);
    expect(unitsPerCss('physical', 1.5)).toBe(1.5);
  });

  it('maps CSS pixels to desktop units and back', () => {
    const f = { originX: -1920, originY: 0, unitsPerCss: 1.5 };
    expect(cssToDesktop(f, 100, 10)).toEqual({ x: -1770, y: 15 });
    expect(desktopRectToCss(f, { x: -1770, y: 15, width: 300, height: 150 })).toEqual({
      x: 100,
      y: 10,
      width: 200,
      height: 100,
    });
  });

  it('normalises drags in any direction', () => {
    expect(rectFromPoints({ x: 30, y: 40 }, { x: 10, y: 5 })).toEqual({ x: 10, y: 5, width: 20, height: 35 });
  });

  it('hit-tests front to back, half-open', () => {
    const rects = [
      { id: 2, x: 50, y: 50, width: 100, height: 100 },
      { id: 1, x: 0, y: 0, width: 100, height: 100 },
    ];
    expect(hit(rects, { x: 60, y: 60 })?.id).toBe(2);
    expect(hit(rects, { x: 10, y: 10 })?.id).toBe(1);
    expect(hit(rects, { x: 500, y: 500 })).toBeUndefined();
    expect(contains(rects[1], { x: 100, y: 5 })).toBe(false);
  });
});
```

`ui/src/overlay/selection.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { confirm, initial, move, press, release, visible } from './selection';

const p = (x: number, y: number) => ({ x, y });

describe('single selection', () => {
  it('finishes on release', () => {
    let s = press(initial(false), p(10, 10), false);
    s = move(s, p(50, 40));
    expect(visible(s)).toEqual([{ x: 10, y: 10, width: 40, height: 30 }]);
    const step = release(s);
    expect(step.done).toEqual([{ x: 10, y: 10, width: 40, height: 30 }]);
  });

  it('ignores clicks and shift without multi-capture', () => {
    const click = release(press(initial(false), p(5, 5), false));
    expect(click.done).toBeNull();
    const shifted = release(move(press(initial(false), p(0, 0), true), p(20, 20)));
    expect(shifted.done).toHaveLength(1);
  });
});

describe('multi-capture', () => {
  it('shift adds, plain drag adds and finishes', () => {
    let s = initial(true);
    let step = release(move(press(s, p(0, 0), true), p(10, 10)));
    expect(step.done).toBeNull();
    s = step.state;
    step = release(move(press(s, p(20, 0), true), p(30, 10)));
    s = step.state;
    expect(s.areas).toHaveLength(2);
    step = release(move(press(s, p(40, 0), false), p(50, 10)));
    expect(step.done).toHaveLength(3);
  });

  it('click removes an area and Enter finishes', () => {
    let s = initial(true);
    s = release(move(press(s, p(0, 0), true), p(10, 10))).state;
    s = release(move(press(s, p(20, 0), true), p(30, 10))).state;
    s = release(press(s, p(5, 5), false)).state;
    expect(s.areas).toEqual([{ x: 20, y: 0, width: 10, height: 10 }]);
    expect(confirm(s)).toEqual([{ x: 20, y: 0, width: 10, height: 10 }]);
    expect(confirm(initial(true))).toBeNull();
  });
});
```

`ui/src/overlay/loupe.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { loupeSource, sizeLabel } from './loupe';

describe('loupe', () => {
  it('centres an odd-sized source square on the cursor pixel', () => {
    // Retina: 2 frame px per CSS px; 120 CSS px loupe at dpr 2 and zoom 8 → 30 px.
    expect(loupeSource(100, 50, 2, 8, 120, 2)).toEqual({ sx: 185, sy: 85, sw: 30, sh: 30 });
  });

  it('never asks for an empty source', () => {
    expect(loupeSource(0, 0, 1, 1000, 10, 1).sw).toBe(1);
  });

  it('labels selection size in output pixels', () => {
    expect(sizeLabel(640, 360, 2)).toBe('1280 × 720');
  });
});
```
Delete `ui/src/overlay/smoke.test.ts`.

- [ ] **Step 2: Run and confirm they fail**

Run: `pnpm test`
Expected: 3 failed suites (`./coords`, `./selection`, `./loupe` cannot be resolved).

- [ ] **Step 3: Implement**

`ui/src/overlay/types.ts`:
```ts
// Mirrors `app/src/session.rs` (`OverlayInit`, `Selection`). Desktop units throughout.

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface IdRect extends Rect {
  id: number;
}

export type OverlayMode = 'region' | 'window' | 'screen';
export type Units = 'points' | 'physical';

export interface OverlayInit {
  sessionId: number;
  mode: OverlayMode;
  monitorId: number;
  bounds: IdRect;
  imageWidth: number;
  imageHeight: number;
  units: Units;
  frameUrl: string | null;
  windows: IdRect[];
  monitors: IdRect[];
  multi: boolean;
  magnifierZoom: number;
}

export type Selection =
  | { kind: 'areas'; rects: Rect[] }
  | { kind: 'window'; id: number }
  | { kind: 'screen'; monitor_id: number };
```

`ui/src/overlay/coords.ts`:
```ts
// Overlay CSS pixels <-> desktop units (see app/src/coords.rs). On macOS one CSS
// pixel is one point; elsewhere it is devicePixelRatio physical pixels.

import type { Rect, Units } from './types';

export interface Frame {
  originX: number;
  originY: number;
  unitsPerCss: number;
}

export interface Point {
  x: number;
  y: number;
}

export function unitsPerCss(units: Units, devicePixelRatio: number): number {
  return units === 'points' ? 1 : devicePixelRatio;
}

export function cssToDesktop(f: Frame, cssX: number, cssY: number): Point {
  return {
    x: Math.round(f.originX + cssX * f.unitsPerCss),
    y: Math.round(f.originY + cssY * f.unitsPerCss),
  };
}

export function desktopRectToCss(f: Frame, r: Rect): Rect {
  return {
    x: (r.x - f.originX) / f.unitsPerCss,
    y: (r.y - f.originY) / f.unitsPerCss,
    width: r.width / f.unitsPerCss,
    height: r.height / f.unitsPerCss,
  };
}

export function rectFromPoints(a: Point, b: Point): Rect {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(a.x - b.x),
    height: Math.abs(a.y - b.y),
  };
}

export function contains(r: Rect, p: Point): boolean {
  return p.x >= r.x && p.x < r.x + r.width && p.y >= r.y && p.y < r.y + r.height;
}

/** Front-to-back list: the first hit is the frontmost. */
export function hit<T extends Rect>(rects: T[], p: Point): T | undefined {
  return rects.find((r) => contains(r, p));
}
```

`ui/src/overlay/selection.ts`:
```ts
// Region selection state. Plain drag: select one area and finish on release.
// With multi-capture on: Shift+drag adds an area and keeps going, a click on an
// area removes it, a plain drag adds its area and finishes, Enter finishes.

import { contains, rectFromPoints, type Point } from './coords';
import type { Rect } from './types';

/** Drags shorter than this (desktop units) count as clicks. */
export const CLICK_SLOP = 3;

export interface RegionState {
  multi: boolean;
  areas: Rect[];
  drag: { from: Point; to: Point; additive: boolean } | null;
}

export type Step = { state: RegionState; done: Rect[] | null };

export function initial(multi: boolean): RegionState {
  return { multi, areas: [], drag: null };
}

export function press(s: RegionState, p: Point, shift: boolean): RegionState {
  return { ...s, drag: { from: p, to: p, additive: s.multi && shift } };
}

export function move(s: RegionState, p: Point): RegionState {
  return s.drag ? { ...s, drag: { ...s.drag, to: p } } : s;
}

export function release(s: RegionState): Step {
  const drag = s.drag;
  if (!drag) return { state: s, done: null };
  const rect = rectFromPoints(drag.from, drag.to);
  const base = { ...s, drag: null };
  if (rect.width < CLICK_SLOP && rect.height < CLICK_SLOP) {
    // A click: in multi mode it removes the area under it.
    const areas = s.multi ? s.areas.filter((a) => !contains(a, drag.from)) : s.areas;
    return { state: { ...base, areas }, done: null };
  }
  const areas = [...s.areas, rect];
  if (drag.additive) return { state: { ...base, areas }, done: null };
  return { state: { ...base, areas }, done: areas };
}

/** Enter: finish with the areas so far (nothing if there are none). */
export function confirm(s: RegionState): Rect[] | null {
  return s.areas.length > 0 ? s.areas : null;
}

/** Areas to draw, including the one being dragged. */
export function visible(s: RegionState): Rect[] {
  if (!s.drag) return s.areas;
  return [...s.areas, rectFromPoints(s.drag.from, s.drag.to)];
}
```

`ui/src/overlay/loupe.ts`:
```ts
// Magnifier loupe: which frame pixels to enlarge around the cursor.

export interface SourceRect {
  sx: number;
  sy: number;
  sw: number;
  sh: number;
}

/**
 * Frame-image rectangle shown in a square loupe of `loupeCss` CSS pixels at
 * `zoom` screen pixels per frame pixel, centred on the cursor. `imagePerCss` is
 * frame pixels per CSS pixel (imageWidth / window.innerWidth).
 */
export function loupeSource(
  cursorCssX: number,
  cursorCssY: number,
  imagePerCss: number,
  zoom: number,
  loupeCss: number,
  devicePixelRatio: number,
): SourceRect {
  const size = Math.max(1, Math.round((loupeCss * devicePixelRatio) / zoom));
  const cx = Math.floor(cursorCssX * imagePerCss);
  const cy = Math.floor(cursorCssY * imagePerCss);
  const half = Math.floor(size / 2);
  return { sx: cx - half, sy: cy - half, sw: size, sh: size };
}

/** "1280 × 720" label for a selection, in output pixels at Native resolution. */
export function sizeLabel(widthUnits: number, heightUnits: number, outputScale: number): string {
  return `${Math.round(widthUnits * outputScale)} × ${Math.round(heightUnits * outputScale)}`;
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `pnpm check && pnpm test`
Expected: `Test Files 3 passed (3)`, `Tests 11 passed (11)`.

- [ ] **Step 5: Commit**

```bash
git add ui
git commit -m "feat(ui): Add overlay coordinate, selection and loupe logic

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 9: Overlay UI

**Files:**
- Create: `ui/src/overlay/api.ts`
- Modify: `ui/src/overlay/Overlay.svelte`, `app/capabilities/overlay.json`

**Interfaces:**
- Consumes: commands and events from Task 7; TS modules from Task 8.
- Produces: `api.ts` wrappers `overlayInit`, `overlayReady`, `overlayFinish`, `overlayCancel`, `onStart`, `shareAreas`/`onAreas` (event `overlay:areas` mirrors areas across monitors), `focusSelf`.
- Behaviour: on load and on `overlay:start` the overlay pulls `overlay_init`; fetches and draws its frame (freeze on) or stays clear (freeze off); calls `overlay_ready`. It dims everything but the highlighted rectangles; region mode shows the selection size in output pixels and a magnifier loupe with desktop coordinates; window mode highlights the window under the pointer (click or Enter takes it); screen mode (with "confirm") highlights the screen under the pointer. Esc cancels. The overlay under the pointer takes keyboard focus.

- [ ] **Step 1: Capability**

Replace `app/capabilities/overlay.json` with:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "overlay",
  "description": "Capture overlays: events, and focusing the overlay under the pointer. SnapJaw's own commands need no permission.",
  "windows": ["overlay-*"],
  "permissions": ["core:event:default", "core:window:allow-set-focus"]
}
```

- [ ] **Step 2: API wrappers**

`ui/src/overlay/api.ts`:
```ts
// Thin wrappers around the overlay's IPC (see app/src/commands.rs).

import { invoke } from '@tauri-apps/api/core';
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import type { OverlayInit, Rect, Selection } from './types';

export const overlayInit = () => invoke<OverlayInit | null>('overlay_init');
export const overlayReady = (sessionId: number) => invoke<void>('overlay_ready', { sessionId });
export const overlayFinish = (sessionId: number, selection: Selection) =>
  invoke<void>('overlay_finish', { sessionId, selection });
export const overlayCancel = () => invoke<void>('overlay_cancel');

/** Rust asks this overlay to start a new capture. */
export function onStart(handler: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen('overlay:start', () => handler());
}

export interface SharedAreas {
  sessionId: number;
  monitorId: number;
  areas: Rect[];
  drag: Rect | null;
}

/** Mirror this overlay's areas to the other monitors' overlays. */
export const shareAreas = (payload: SharedAreas) => emit('overlay:areas', payload);

export function onAreas(handler: (p: SharedAreas) => void): Promise<UnlistenFn> {
  return listen<SharedAreas>('overlay:areas', (e) => handler(e.payload));
}

export const focusSelf = () => getCurrentWebviewWindow().setFocus();
```

- [ ] **Step 3: Component**

Replace `ui/src/overlay/Overlay.svelte` with:
```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { cssToDesktop, desktopRectToCss, hit, unitsPerCss, type Frame, type Point } from './coords';
  import { confirm, initial, move, press, release, visible, type RegionState } from './selection';
  import { loupeSource, sizeLabel } from './loupe';
  import {
    focusSelf,
    onAreas,
    onStart,
    overlayCancel,
    overlayFinish,
    overlayInit,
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

  async function start() {
    const next = await overlayInit();
    if (!next) return;
    init = next;
    finishing = false;
    region = initial(next.multi);
    others = new Map();
    cursor = null;
    cursorCss = null;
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
    const ctx = canvas.getContext('2d')!;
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
      case 'region': {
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
    }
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

    ctx.fillStyle = 'rgba(0, 0, 0, 0.35)';
    ctx.fillRect(0, 0, w, h);
    const rects = highlights(init);
    for (const r of rects) {
      const c = desktopRectToCss(frame, r);
      ctx.clearRect(c.x, c.y, c.width, c.height);
      ctx.strokeStyle = ACCENT;
      ctx.lineWidth = 2;
      ctx.strokeRect(c.x + 1, c.y + 1, Math.max(0, c.width - 2), Math.max(0, c.height - 2));
    }
    const last = rects.at(-1);
    if (init.mode === 'region' && last) {
      const c = desktopRectToCss(frame, last);
      const scale = init.imageWidth / init.bounds.width;
      drawLabel(ctx, sizeLabel(last.width, last.height, scale), c.x, Math.max(0, c.y - 26));
    }
    if (init.mode === 'region' && cursorCss && cursor && init.frameUrl) {
      drawLoupe(ctx, init, cursorCss.x, cursorCss.y, `${cursor.x}, ${cursor.y}`);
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

  function drawLoupe(ctx: CanvasRenderingContext2D, i: OverlayInit, x: number, y: number, coords: string) {
    const imagePerCss = i.imageWidth / window.innerWidth;
    const src = loupeSource(x, y, imagePerCss, i.magnifierZoom, LOUPE_CSS, window.devicePixelRatio);
    // Keep the loupe on screen: flip to the other side near the right/bottom edges.
    const lx = x + 20 + LOUPE_CSS > window.innerWidth ? x - 20 - LOUPE_CSS : x + 20;
    const ly = y + 20 + LOUPE_CSS + 26 > window.innerHeight ? y - 20 - LOUPE_CSS - 26 : y + 20;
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
    drawLabel(ctx, coords, lx, ly + LOUPE_CSS + 4);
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
    if (init.mode === 'region') region = press(region, at(e), e.shiftKey);
    draw();
  }

  function onMove(e: PointerEvent) {
    if (!init) return;
    cursor = at(e);
    cursorCss = { x: e.clientX, y: e.clientY };
    if (init.mode === 'region' && region.drag) {
      region = move(region, cursor);
      share();
    }
    draw();
  }

  function onUp(e: PointerEvent) {
    if (!init || e.button !== 0) return;
    const p = at(e);
    if (init.mode === 'region') {
      const step = release(move(region, p));
      region = step.state;
      share();
      if (step.done) finish({ kind: 'areas', rects: [...othersAreas(), ...step.done] });
    } else if (init.mode === 'window') {
      const w = hit(init.windows, p);
      if (w) finish({ kind: 'window', id: w.id });
    } else {
      const m = hit(init.monitors, p);
      if (m) finish({ kind: 'screen', monitor_id: m.id });
    }
    draw();
  }

  function onKey(e: KeyboardEvent) {
    if (!init) return;
    if (e.key === 'Escape') {
      cancel();
    } else if (e.key === 'Enter') {
      if (init.mode === 'region') {
        const own = confirm(region) ?? [];
        const all = [...othersAreas(), ...own];
        if (all.length > 0) finish({ kind: 'areas', rects: all });
      } else if (init.mode === 'window') {
        const w = cursor ? hit(init.windows, cursor) : undefined;
        if (w) finish({ kind: 'window', id: w.id });
      } else {
        const m = cursor ? hit(init.monitors, cursor) : undefined;
        if (m) finish({ kind: 'screen', monitor_id: m.id });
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

- [ ] **Step 4: Build and check**

```bash
pnpm check && pnpm test && pnpm build
cargo build -p snapjaw-app
pnpm tauri build --debug --no-bundle
```
Expected: no TypeScript or Svelte warnings; Vite build succeeds; the app builds (Tauri validates the capability at build time).

- [ ] **Step 5: Commit**

```bash
git add ui app/capabilities
git commit -m "feat(ui): Add the freeze overlay with region, window and screen selection

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 6: OWNER RUN — end-to-end on macOS (owner's 3 monitors)**

Ask the owner to run `pnpm tauri dev` and check each item; report pass/fail per item plus the `screens grabbed ms=` values from `~/Library/Logs/org.snapjaw.desktop/snapjaw.log`:
1. **Alt+Shift+1** (region): every screen freezes edge to edge, covering the menu bar and Dock, with no shadow or flicker; moving apps keep running underneath (a playing video jumps ahead after the capture).
2. Drag on the Retina screen: the box, the size label (Retina pixels, e.g. 2× the points) and the loupe with coordinates follow the pointer. Release: toast, clipboard and file as in Task 7; the saved image matches the box exactly.
3. Drag across two screens (Retina + 1080p): the selection shows on both, the result covers both parts, the 1080p part is crisp (pixel-doubled), no seam.
4. Esc during a selection: overlays disappear, nothing is saved, the next hotkey works.
5. **Alt+Shift+2** (window): hovering highlights app windows only (not the menu bar); click one: the image is exactly that window, and the file name starts with that app's name (e.g. `safari_…`).
6. Quit SnapJaw, edit `~/Library/Application Support/org.snapjaw.desktop/settings.json` and set `capture.multi_capture` to `true`; restart, **Alt+Shift+1**: Shift+drag three areas, click one to remove it, press Enter: one image with the two areas in their real positions, gaps black. Then set `capture.multi_layout` to `"stack_vertical"`, restart, repeat: areas stacked top to bottom with 8 px padding.
7. Set `capture.freeze` to `false` (and `multi_capture` back to `false`), restart, **Alt+Shift+1**: the live desktop shows through a dim layer; the result is taken after the selection.
8. Set `capture.freeze` back to `true` and `capture.screen_confirm` to `true`, restart, **Alt+Shift+3**: screens highlight under the pointer; click one to capture it.
9. Hotkey-to-overlay feel: the freeze appears within roughly 150 ms (target). Report the `ms` values; anything above 150 ms is recorded in Task 10, not fixed here.

---

### Task 10: Windows check and follow-ups

**Files:**
- Modify: `docs/superpowers/followups/1a-core-followups.md`
- Create: `docs/superpowers/followups/1b-app-shell-followups.md`

- [ ] **Step 1: OWNER RUN — Windows at 125 % and 150 %**

On the owner's Windows PC (Rust ≥ 1.90, Node 22, pnpm 11, WebView2), from a clone of this branch:
```powershell
pnpm install
pnpm tauri dev
```
With display scaling at 125 %, then at 150 % (Settings → Display → Scale; with two monitors, ideally one at each):
1. **Alt+Shift+1**: overlays cover each monitor exactly (no gap, no overhang, taskbar covered).
2. Drag a box around a known UI element: the saved PNG matches the box exactly at physical-pixel size (e.g. a 200 × 100 CSS box at 150 % → 300 × 150 px).
3. **Alt+Shift+2**: window highlights line up with the real windows.
4. A drag that crosses from a 150 % monitor to a 100 % monitor (if available): note any offset (known limitation: the pointer is converted with the starting monitor's scale).
5. **Alt+Shift+4**: one image, all monitors in their real layout.
Report pass/fail and any offsets in pixels.

- [ ] **Step 2: Record results**

In `docs/superpowers/followups/1a-core-followups.md`, append a section `## Resolved in 1b (2026-11-26)` listing: macOS window list (Task 1 of 1b-i, with the owner's pickable-window count), parallel grab (with the measured ms), seam fix and pixel-repeat upscale, xcap unit mapping (with the Windows results from Step 1), `create_new` writer, 199-byte stem cap, settings fsync and non-fatal backups, `HistorySettings.location`, history `user_version` check and `busy_timeout`, local-time month folders, redacted `Debug`, hotkey conflict rules, MSRV job (now 1.90).

Create `docs/superpowers/followups/1b-app-shell-followups.md` with the measured hotkey-to-overlay times from Task 9 and anything the owner runs reported as failing, plus these known items for 1c or later:
```markdown
# SnapJaw 1b (app shell): follow-ups

## For plan 1c
- Register the editor and preview windows in `AfterCaptureHandlers` (app/src/state.rs); `dispatch::route` then stops falling back to Instant.
- Settings window: hotkey rows from `hotkey_status`, conflicts from `snapjaw_core::hotkeys::find_conflicts`, save via `save_settings`.
- History location change: "Move existing history" / "Start fresh here" flow (1b only reopens the store at the new location).
- Tray: add "Open History…" and "Settings…" once those windows exist; register `OpenHistory`/`OpenLast` hotkeys (`registration::implemented`).

## Known limitations
- A drag that leaves its starting monitor converts the pointer with that monitor's scale; on Windows with mixed DPI the far end can be off.
- Multi-capture: an area can only be removed (click) on the monitor where it was drawn.
- `snapjaw --help` prints nothing in Windows release builds (GUI subsystem has no console).
- Overlay frames are copied once per monitor per capture (raw RGBA over `snapjaw://`); revisit if the 150 ms target is missed.
```
(Add the measured numbers and owner-reported failures above the "For plan 1c" heading.)

- [ ] **Step 3: Commit**

```bash
git add docs/superpowers/followups
git commit -m "docs: Record 1b results and follow-ups for plan 1c

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```
Pushing (and with it the first CI run on all three OSes) needs the owner's approval; do not push.
