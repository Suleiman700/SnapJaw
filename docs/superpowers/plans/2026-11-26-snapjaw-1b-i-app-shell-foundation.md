# SnapJaw 1b-i — App Shell Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix the 1a follow-ups that the shell builds on (macOS window list, capture speed, crop quality, safe file writing, settings/history/hotkey hardening), then scaffold the Tauri 2 + Svelte app with logging, paths and CLI parsing, and extend CI. Plan **1b-ii** (`2026-11-26-snapjaw-1b-ii-capture-overlay.md`) builds the running shell and the overlay on top of this.

**Architecture:** `crates/snapjaw-core` stays UI-free and gets the fixes. A new workspace member `app/` (crate `snapjaw-app`, binary `snapjaw`) is the Tauri shell; its pure modules (`logging`, `paths`, `cli`) are unit-tested without Tauri. The UI is a Vite + Svelte 5 + TypeScript project rooted at `ui/` (only the overlay page, filled in by 1b-ii), with vitest.

**Tech Stack:** Rust ≥ 1.90 (edition 2024), Tauri 2.12, `xcap` 0.9.10, `objc2-core-graphics`/`objc2-core-foundation`/`objc2-app-kit` 0.3.2 (macOS), `tracing-subscriber` 0.3, pnpm 11, Vite, Svelte 5, TypeScript, vitest.

**Spec:** `docs/superpowers/specs/2026-11-26-snapjaw-design.md` · **Follow-ups:** `docs/superpowers/followups/1a-core-followups.md` · **Index:** `docs/superpowers/plans/2026-11-26-snapjaw-1b-app-shell.md`

## Global Constraints

- **Toolchain:** Tauri 2.12 needs rustc ≥ 1.90. The owner's `PATH` currently resolves Homebrew rustc 1.89 (`/usr/local/bin/rustc`); a rustup 1.99 toolchain exists in `~/.rustup` but is not on `PATH`. Task 7 raises the workspace `rust-version` to `1.90`. Before Task 7, run `rustc --version`; if it is below 1.90, **stop and ask the controller** to get the owner's choice (e.g. `brew upgrade rust`, or putting the rustup toolchain first on `PATH`). Do not change the owner's toolchain yourself. Tasks 1–6 work with 1.89.
- **Dependencies:** only those approved on 2026-11-26 (spec §9): Rust `tauri` 2.12 + `tauri-build`, `tauri-plugin-global-shortcut` 2.4, `-clipboard-manager` 2.5, `-autostart` 2.7, `-notification` 2.8, `-single-instance` 2.5, `-dialog` 2.8, `xcap`, `image` (png/jpeg/webp), `rusqlite` (bundled), `serde`/`serde_json`, `thiserror`, `tracing`, `tracing-subscriber` 0.3, `chrono`, `objc2` + `objc2-*` 0.3.x, `windows`, `tempfile` (dev). JS: `svelte` 5, `vite`, `typescript`, `@sveltejs/vite-plugin-svelte`, `@tauri-apps/api` 2, `@tauri-apps/cli` 2, JS bindings of the approved plugins, `vitest`. Anything else: stop and ask. GitHub Actions: only `actions/*`.
- **Privacy:** no network access and no telemetry. Logs never contain screenshot pixels, OCR text, notes, app names, window titles, file names or paths. Never `{:?}`-format a `WindowInfo` or `CaptureRecord` (Task 4 and Task 1 make their `Debug` redacting as a backstop). Log counts, durations, error kinds, enum names.
- **Permissions:** never change permissions on a folder the user picked. `history.db` is 0600 and self-created dirs are 0700 (already in core; keep it).
- **OWNER RUN:** steps marked **OWNER RUN** need a live desktop, permission prompts or eyes on the UI. The implementer must not run them (no `cargo run --example grab`, no `--ignored` live tests, no launching the app). Stop at that step, report the exact command and what to look for to the controller, and continue only with the owner's result.
- **Units:** `Rect`/desktop coordinates are what xcap reports: logical points on macOS, physical pixels on Windows (per-monitor DPI aware) and X11.
- **Before every commit:** `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`; once `ui/` exists also `pnpm check && pnpm test && pnpm build`. From Task 8 on, `ui/dist` must exist before any workspace cargo command (the Tauri crate embeds it at compile time): run `pnpm build` first in a fresh checkout.
- **Commits:** conventional commits ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never push. Never skip hooks.

## File structure

```
Cargo.toml                              # + member "app", rust-version 1.90 (Task 7)
.gitignore                              # + node_modules, ui/dist, app/gen, !app/icons/*.png
README.md                               # dev instructions (Task 8)
.github/workflows/ci.yml                # + pnpm, vitest, Tauri deps, app build, MSRV job (Task 11)
package.json, pnpm-lock.yaml            # JS toolchain (Task 7)
vite.config.ts, svelte.config.js, tsconfig.json
ui/overlay.html                         # overlay page (filled by 1b-ii)
ui/src/vite-env.d.ts
ui/src/overlay/main.ts, Overlay.svelte  # placeholder component (1b-ii replaces)
ui/src/overlay/smoke.test.ts            # vitest smoke test (1b-ii removes)
crates/snapjaw-core/
  Cargo.toml                            # + macOS objc2 deps (Task 1)
  src/capture.rs                        # RawWindow, normal_windows, frontmost_app, redacted Debug (T1); MonitorMeta, grab_parallel (T2)
  src/capture/macos.rs                  # one-call CGWindowList reader (T1)
  src/compose.rs                        # span(), seam-free crop, nearest for whole ratios (T3)
  src/output.rs                         # write_new_file with create_new (T4)
  src/filename.rs                       # 199-byte cap before `_`; unique_path removed (T4)
  src/history/mod.rs                    # create_new pair, local month folder, user_version, busy_timeout, redacted Debug (T4)
  src/error.rs                          # + HistoryTooNew (T4)
  src/settings.rs                       # fsync, retry rename, non-fatal backups, normalize, HistorySettings.location (T5)
  src/hotkeys.rs                        # all-pairs conflicts, ConflictKind, CmdOrCtrl rule (T6)
  examples/grab.rs                      # window regression check + compare mode (T1)
app/
  Cargo.toml, build.rs, tauri.conf.json
  capabilities/overlay.json
  icons/snapjaw.svg + generated icons
  src/main.rs, src/lib.rs
  src/logging.rs                        # rotating 5 × 1 MB log file (T9)
  src/paths.rs, src/cli.rs              # (T10)
```

---

### Task 1: Fix the macOS window list

The 1a smoke test found 2 pickable windows with "Window Server" frontmost. Cause, from xcap 0.9.10 `src/macos/impl_window.rs`: `get_window_id` requires `kCGWindowName` (absent for untitled windows) and drops every window with `kCGWindowSharingState == 0`, and each getter re-reads the whole window list (O(n²)). Nothing filters by window layer, so menu-bar and status surfaces owned by "Window Server" survive. Fix: read `CGWindowListCopyWindowInfo` once ourselves, keep untitled windows, and keep only layer-0, visible, non-system windows. Windows/Linux keep the xcap path.

**Files:**
- Create: `crates/snapjaw-core/src/capture/macos.rs`
- Modify: `crates/snapjaw-core/Cargo.toml`, `crates/snapjaw-core/src/capture.rs`, `crates/snapjaw-core/examples/grab.rs`

**Interfaces:**
- Produces:
  - `capture::RawWindow { id: u32, pid: u32, owner: String, title: String, layer: i32, alpha: f64, bounds: Rect }`
  - `capture::normal_windows(Vec<RawWindow>) -> Vec<WindowInfo>` (front-to-back input; `z` counts down from the front)
  - `capture::frontmost_app(&[WindowInfo], exclude_pid: Option<u32>) -> Option<&str>`
  - `capture::macos::raw_windows() -> Result<Vec<RawWindow>>` (macOS only)
  - `WindowInfo` `Debug` no longer prints `app_name`/`title`.

- [ ] **Step 1: Add the macOS dependencies**

Append to `crates/snapjaw-core/Cargo.toml`:
```toml

[target.'cfg(target_os = "macos")'.dependencies]
objc2-core-foundation = { version = "0.3.2", default-features = false, features = ["std", "CFArray", "CFDictionary", "CFNumber", "CFString"] }
objc2-core-graphics = { version = "0.3.2", default-features = false, features = ["std", "CGWindow", "CGGeometry"] }
```

- [ ] **Step 2: Write the failing tests**

In `crates/snapjaw-core/src/capture.rs`, add inside `mod tests` after `window_at_returns_frontmost_hit`:
```rust
    fn raw(id: u32, owner: &str, layer: i32, alpha: f64) -> RawWindow {
        RawWindow {
            id,
            pid: id * 10,
            owner: owner.into(),
            title: String::new(),
            layer,
            alpha,
            bounds: Rect::new(0, 0, 100, 100),
        }
    }

    #[test]
    fn normal_windows_drop_system_surfaces_and_keep_untitled_app_windows() {
        let list = vec![
            raw(1, "Window Server", 25, 1.0), // menu bar
            raw(2, "Window Server", 0, 1.0),  // layer-0 system surface
            raw(3, "Terminal", 0, 1.0),       // untitled app window: kept
            raw(4, "Dock", 0, 1.0),
            raw(5, "Notes", 0, 0.0), // fully transparent
            raw(6, "Safari", 0, 1.0),
            raw(7, "Control Center", 25, 1.0),
        ];
        let picked = pickable_windows(normal_windows(list), None);
        let ids: Vec<u32> = picked.iter().map(|w| w.id).collect();
        assert_eq!(ids, vec![3, 6], "front to back, system surfaces dropped");
        assert_eq!(frontmost_app(&picked, None), Some("Terminal"));
        assert_eq!(frontmost_app(&picked, Some(30)), Some("Safari"));
    }

    #[test]
    fn debug_output_redacts_names() {
        let mut w = win(1, 1, Rect::new(0, 0, 10, 10), 1, false);
        w.app_name = "SecretApp".into();
        w.title = "Bank statement".into();
        let text = format!("{w:?}");
        assert!(
            !text.contains("SecretApp") && !text.contains("Bank"),
            "{text}"
        );
        assert!(text.contains("<redacted>"));
    }
```

- [ ] **Step 3: Run the tests and confirm they fail**

Run: `cargo test -p snapjaw-core capture`
Expected: compile errors: `RawWindow`, `normal_windows`, `frontmost_app` not found.

- [ ] **Step 4: Implement**

In `capture.rs`, replace
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
```
with
```rust
#[cfg(target_os = "macos")]
pub mod macos;

#[derive(Clone, PartialEq, Eq)]
pub struct WindowInfo {
```

Directly after the `WindowInfo` struct, insert:
```rust
/// Never prints the app name or title: they are private and must not reach logs.
impl std::fmt::Debug for WindowInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowInfo")
            .field("id", &self.id)
            .field("pid", &self.pid)
            .field("app_name", &"<redacted>")
            .field("title", &"<redacted>")
            .field("bounds", &self.bounds)
            .field("z", &self.z)
            .field("minimized", &self.minimized)
            .finish()
    }
}

/// One entry of the OS window list before filtering, front to back.
#[derive(Clone, PartialEq)]
pub struct RawWindow {
    pub id: u32,
    pub pid: u32,
    /// Owning app's name; may be empty.
    pub owner: String,
    /// Window title; empty when the OS does not share it.
    pub title: String,
    /// Window level: 0 is a normal app window; menu bar, Dock and overlays are higher.
    pub layer: i32,
    pub alpha: f64,
    /// Desktop coordinates (points on macOS).
    pub bounds: Rect,
}

/// Owners whose layer-0 windows are system surfaces rather than app windows.
const SYSTEM_OWNERS: [&str; 2] = ["Window Server", "Dock"];

/// Keep normal app windows (layer 0, visible, not a system surface) from a
/// front-to-back raw list. `z` counts down from the front, so `pickable_windows`
/// keeps this order.
pub fn normal_windows(raw: Vec<RawWindow>) -> Vec<WindowInfo> {
    let count = raw.len() as i32;
    raw.into_iter()
        .enumerate()
        .filter(|(_, w)| {
            w.layer == 0 && w.alpha > 0.0 && !SYSTEM_OWNERS.contains(&w.owner.as_str())
        })
        .map(|(i, w)| WindowInfo {
            id: w.id,
            pid: w.pid,
            app_name: w.owner,
            title: w.title,
            bounds: w.bounds,
            z: count - i as i32,
            minimized: false,
        })
        .collect()
}

/// App name of the frontmost window, skipping `exclude_pid` (SnapJaw itself).
/// `windows` must be front to back (as returned by `pickable_windows`).
pub fn frontmost_app(windows: &[WindowInfo], exclude_pid: Option<u32>) -> Option<&str> {
    windows
        .iter()
        .find(|w| Some(w.pid) != exclude_pid && !w.app_name.is_empty())
        .map(|w| w.app_name.as_str())
}
```

Replace the whole `fn list_windows(&self) -> Result<Vec<WindowInfo>> { … }` inside `impl ScreenSource for XcapSource` (the body that calls `xcap::Window::all()`) and the closing `}` of the impl with:
```rust
    fn list_windows(&self) -> Result<Vec<WindowInfo>> {
        os_windows()
    }
}

#[cfg(target_os = "macos")]
fn os_windows() -> Result<Vec<WindowInfo>> {
    macos::raw_windows().map(normal_windows)
}

#[cfg(not(target_os = "macos"))]
fn os_windows() -> Result<Vec<WindowInfo>> {
    let windows = xcap::Window::all().map_err(cap_err)?;
    Ok(windows
        .iter()
        .filter_map(|w| {
            Some(WindowInfo {
                id: w.id().ok()?,
                pid: w.pid().ok()?,
                app_name: w.app_name().unwrap_or_default(),
                title: w.title().unwrap_or_default(),
                bounds: Rect::new(w.x().ok()?, w.y().ok()?, w.width().ok()?, w.height().ok()?),
                z: w.z().ok()?,
                minimized: w.is_minimized().unwrap_or(false),
            })
        })
        .collect())
}
```

Create `crates/snapjaw-core/src/capture/macos.rs`:
```rust
//! macOS window list read straight from `CGWindowListCopyWindowInfo`, in one call.
//!
//! `xcap::Window` drops every window without a `kCGWindowName` or with
//! `kCGWindowSharingState == 0`, and re-reads the whole list for every getter.
//! Here a missing title or owner is just empty, and system surfaces are filtered
//! by layer in `normal_windows` instead.

use super::RawWindow;
use crate::error::{Error, Result};
use crate::geometry::Rect;
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFNumberType, CFString, CGRect};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowName, kCGWindowNumber,
    kCGWindowOwnerName, kCGWindowOwnerPID,
};
use std::ffi::c_void;

/// On-screen windows, front to back, in points (the same units as monitor bounds).
pub fn raw_windows() -> Result<Vec<RawWindow>> {
    let list = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
        0,
    )
    .ok_or_else(|| Error::Capture("window list unavailable".into()))?;
    let list: &CFArray = &list;
    let mut out = Vec::new();
    for i in 0..list.count() {
        // SAFETY: every element of the window list is a CFDictionary.
        let dict = unsafe { list.value_at_index(i) } as *const CFDictionary;
        if dict.is_null() {
            continue;
        }
        // SAFETY: non-null and kept alive by `list` for this iteration.
        let dict = unsafe { &*dict };
        // SAFETY (all key statics below): constant CFStrings exported by CoreGraphics.
        let (Some(id), Some(pid), Some(rect)) = (
            number_i64(dict, unsafe { kCGWindowNumber }),
            number_i64(dict, unsafe { kCGWindowOwnerPID }),
            bounds(dict),
        ) else {
            continue;
        };
        out.push(RawWindow {
            id: id as u32,
            pid: pid as u32,
            owner: string(dict, unsafe { kCGWindowOwnerName }).unwrap_or_default(),
            title: string(dict, unsafe { kCGWindowName }).unwrap_or_default(),
            layer: number_i64(dict, unsafe { kCGWindowLayer }).unwrap_or(0) as i32,
            alpha: number_f64(dict, unsafe { kCGWindowAlpha }).unwrap_or(1.0),
            bounds: Rect::new(
                rect.origin.x.round() as i32,
                rect.origin.y.round() as i32,
                rect.size.width.max(0.0).round() as u32,
                rect.size.height.max(0.0).round() as u32,
            ),
        });
    }
    Ok(out)
}

fn value(dict: &CFDictionary, key: &CFString) -> Option<*const c_void> {
    // SAFETY: `key` is a valid CFString; a missing key returns null.
    let v = unsafe { dict.value((key as *const CFString).cast()) };
    (!v.is_null()).then_some(v)
}

fn number_i64(dict: &CFDictionary, key: &CFString) -> Option<i64> {
    let n = value(dict, key)? as *const CFNumber;
    let mut out: i64 = 0;
    // SAFETY: the window-info keys used with this helper hold CFNumbers.
    unsafe { (*n).value(CFNumberType::SInt64Type, (&mut out as *mut i64).cast()) }.then_some(out)
}

fn number_f64(dict: &CFDictionary, key: &CFString) -> Option<f64> {
    let n = value(dict, key)? as *const CFNumber;
    let mut out: f64 = 0.0;
    // SAFETY: as above.
    unsafe { (*n).value(CFNumberType::Float64Type, (&mut out as *mut f64).cast()) }.then_some(out)
}

fn string(dict: &CFDictionary, key: &CFString) -> Option<String> {
    let s = value(dict, key)? as *const CFString;
    // SAFETY: owner and name keys hold CFStrings.
    Some(unsafe { (*s).to_string() })
}

fn bounds(dict: &CFDictionary) -> Option<CGRect> {
    // SAFETY: kCGWindowBounds is a constant CFString and holds a CFDictionary.
    let d = value(dict, unsafe { kCGWindowBounds })? as *const CFDictionary;
    let mut rect = CGRect::default();
    // SAFETY: `d` is a valid bounds dictionary; `rect` is a valid out pointer.
    unsafe { CGRectMakeWithDictionaryRepresentation(Some(&*d), &mut rect) }.then_some(rect)
}
```

- [ ] **Step 5: Run the tests and confirm they pass**

Run: `cargo test -p snapjaw-core capture`
Expected: `normal_windows_drop_system_surfaces_and_keep_untitled_app_windows`, `debug_output_redacts_names` and the two existing capture tests pass.

- [ ] **Step 6: Rewrite the grab example with a window regression check and a compare mode**

Replace `crates/snapjaw-core/examples/grab.rs` with:
```rust
//! Manual smoke test on a real desktop (needs Screen Recording permission on macOS):
//!
//! `cargo run --release -p snapjaw-core --example grab -- /tmp/desktop.png [png|jpeg|webp] [native|standard]`
//! `cargo run --release -p snapjaw-core --example grab -- compare /tmp/snapjaw-compare`
//!
//! Exits with an error when the window list looks broken (see `check_windows`).

use snapjaw_core::capture::{ScreenSource, XcapSource, frontmost_app, pickable_windows};
use snapjaw_core::compose::{GapFill, OutputResolution, crop};
use snapjaw_core::frames::FrozenFrames;
use snapjaw_core::output::{EncodeOptions, ImageFormat, encode};
use std::time::Instant;

type AnyResult<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> AnyResult<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let frames = grab()?;
    if args.first().map(String::as_str) == Some("compare") {
        let dir = args.get(1).map_or("snapjaw-compare", String::as_str);
        compare(&frames, dir)?;
    } else {
        let out = args.first().map_or("snapjaw-grab.png", String::as_str);
        let format = parse_format(args.get(1).map(String::as_str))?;
        let resolution = parse_resolution(args.get(2).map(String::as_str))?;
        write_one(&frames, out, format, resolution)?;
    }
    check_windows()
}

fn grab() -> AnyResult<FrozenFrames> {
    let started = Instant::now();
    let frames = XcapSource.grab_all()?;
    println!(
        "grabbed {} monitor(s) in {:?}",
        frames.frames.len(),
        started.elapsed()
    );
    for f in &frames.frames {
        println!(
            "  monitor {} bounds {:?} scale {:.2}",
            f.monitor_id,
            f.bounds,
            f.scale()
        );
    }
    Ok(frames)
}

fn parse_format(arg: Option<&str>) -> AnyResult<ImageFormat> {
    Ok(match arg {
        None | Some("png") => ImageFormat::Png,
        Some("jpeg") => ImageFormat::Jpeg,
        Some("webp") => ImageFormat::Webp,
        Some(other) => return Err(format!("unknown format {other:?}").into()),
    })
}

fn parse_resolution(arg: Option<&str>) -> AnyResult<OutputResolution> {
    Ok(match arg {
        None | Some("native") => OutputResolution::Native,
        Some("standard") => OutputResolution::Standard,
        Some(other) => return Err(format!("unknown resolution {other:?}").into()),
    })
}

fn write_one(
    frames: &FrozenFrames,
    out: &str,
    format: ImageFormat,
    resolution: OutputResolution,
) -> AnyResult<()> {
    let desktop = frames.desktop_bounds().ok_or("no monitors")?;
    let image = crop(frames, desktop, GapFill::Black, resolution)?;
    let opts = EncodeOptions {
        format,
        ..EncodeOptions::default()
    };
    let bytes = encode(&image, &opts)?;
    std::fs::write(out, &bytes)?;
    println!(
        "wrote {out} ({}x{}, {:.2} MB)",
        image.width(),
        image.height(),
        bytes.len() as f64 / 1_048_576.0
    );
    Ok(())
}

/// One capture, written as PNG/JPEG/WebP at Native and Standard, with sizes and timings.
fn compare(frames: &FrozenFrames, dir: &str) -> AnyResult<()> {
    std::fs::create_dir_all(dir)?;
    let desktop = frames.desktop_bounds().ok_or("no monitors")?;
    for (res_name, resolution) in [
        ("native", OutputResolution::Native),
        ("standard", OutputResolution::Standard),
    ] {
        let started = Instant::now();
        let image = crop(frames, desktop, GapFill::Black, resolution)?;
        let crop_time = started.elapsed();
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Webp] {
            let started = Instant::now();
            let opts = EncodeOptions {
                format,
                ..EncodeOptions::default()
            };
            let bytes = encode(&image, &opts)?;
            let path = format!("{dir}/desktop-{res_name}.{}", format.extension());
            std::fs::write(&path, &bytes)?;
            println!(
                "{path}: {}x{}, {:.2} MB, crop {crop_time:?}, encode {:?}",
                image.width(),
                image.height(),
                bytes.len() as f64 / 1_048_576.0,
                started.elapsed()
            );
        }
    }
    Ok(())
}

/// Regression check for the 1a bug: on macOS only 2 windows were pickable and the
/// frontmost app was "Window Server". Prints counts and the frontmost app only.
fn check_windows() -> AnyResult<()> {
    let started = Instant::now();
    let all = XcapSource.list_windows()?;
    let own = Some(std::process::id());
    let windows = pickable_windows(all, own);
    let front = frontmost_app(&windows, own);
    println!(
        "{} pickable windows (listed in {:?}); frontmost app: {:?}",
        windows.len(),
        started.elapsed(),
        front
    );
    #[cfg(target_os = "macos")]
    {
        let raw = snapjaw_core::capture::macos::raw_windows()?;
        let layer0 = raw.iter().filter(|w| w.layer == 0).count();
        let untitled = raw
            .iter()
            .filter(|w| w.layer == 0 && w.title.is_empty())
            .count();
        println!(
            "  raw: {} on-screen, {layer0} at layer 0, {untitled} of those untitled",
            raw.len()
        );
    }
    if matches!(front, Some("Window Server" | "Dock")) {
        return Err(format!("frontmost app is a system surface: {front:?}").into());
    }
    if windows.is_empty() {
        return Err("no pickable windows; open an app window and re-run".into());
    }
    Ok(())
}
```
(The `compare` mode is used by Task 3's owner run.)

Run: `cargo build -p snapjaw-core --example grab`
Expected: builds with no warnings. Do not run it.

- [ ] **Step 7: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/snapjaw-core
git commit -m "fix(core): List macOS windows from one CGWindowList call and drop system surfaces

xcap required a window title and a non-zero sharing state and never filtered
by layer, so most app windows were dropped and Window Server surfaces were
picked. Read the list once, keep untitled windows, keep layer 0 only.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 8: OWNER RUN — confirm on the owner's Mac**

Ask the controller to have the owner run, with several app windows open (e.g. Terminal, Safari, Finder):
```bash
cargo run --release -p snapjaw-core --example grab -- /tmp/x.png
```
Look for:
- `N pickable windows` with N about the number of visible app windows (not 2).
- `frontmost app: Some("<the terminal app>")`, never `"Window Server"` or `"Dock"`.
- The `raw:` line shows how many layer-0 windows were untitled (these were the ones xcap dropped).
- Exit status 0. A non-zero exit with "frontmost app is a system surface" means the fix did not work: report the printed lines back and stop.

---

### Task 2: Capture monitors in parallel

**Files:**
- Modify: `crates/snapjaw-core/src/capture.rs`

**Interfaces:**
- Produces:
  - `capture::MonitorMeta { monitor_id: u32, bounds: Rect }`
  - `capture::grab_parallel<F: Fn(&MonitorMeta) -> Result<RgbaImage> + Sync>(&[MonitorMeta], F) -> Result<FrozenFrames>`: one scoped thread per monitor, order kept, first error wins, empty input is `Error::Capture`.
  - `XcapSource::grab_all` reads all monitor metadata first, then grabs in parallel.

- [ ] **Step 1: Write the failing tests**

Add at the end of `mod tests` in `capture.rs`:
```rust
    #[test]
    fn grab_parallel_overlaps_captures_and_keeps_order() {
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
        let metas: Vec<MonitorMeta> = (0..3)
            .map(|i| MonitorMeta {
                monitor_id: i,
                bounds: Rect::new(i as i32 * 10, 0, 10 + i, 10),
            })
            .collect();
        let running = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let frames = grab_parallel(&metas, |m| {
            let now = running.fetch_add(1, SeqCst) + 1;
            peak.fetch_max(now, SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(100));
            running.fetch_sub(1, SeqCst);
            Ok(RgbaImage::new(m.bounds.width, m.bounds.height))
        })
        .unwrap();
        let ids: Vec<u32> = frames.frames.iter().map(|f| f.monitor_id).collect();
        assert_eq!(ids, vec![0, 1, 2]);
        assert_eq!(frames.frames[2].image.width(), 12);
        assert_eq!(
            peak.load(SeqCst),
            3,
            "all monitors captured at the same time"
        );
    }

    #[test]
    fn grab_parallel_reports_errors_and_empty_input() {
        let metas = [MonitorMeta {
            monitor_id: 1,
            bounds: Rect::new(0, 0, 1, 1),
        }];
        let err = grab_parallel(&metas, |_| Err(Error::Capture("denied".into())));
        assert!(matches!(err, Err(Error::Capture(m)) if m == "denied"));
        assert!(grab_parallel(&[], |_| Ok(RgbaImage::new(1, 1))).is_err());
    }
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-core grab_parallel`
Expected: compile errors: `MonitorMeta` / `grab_parallel` not found.

- [ ] **Step 3: Implement**

Add `use image::RgbaImage;` below `use crate::geometry::Rect;`.

After `frontmost_app` insert:
```rust
/// Monitor geometry, read before any pixels are grabbed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorMeta {
    pub monitor_id: u32,
    /// Desktop coordinates (see `XcapSource`).
    pub bounds: Rect,
}

/// Capture every monitor on its own thread, so the freeze costs about one monitor's
/// capture time instead of the sum. Frames keep the order of `metas`; the first
/// error wins.
pub fn grab_parallel<F>(metas: &[MonitorMeta], capture: F) -> Result<FrozenFrames>
where
    F: Fn(&MonitorMeta) -> Result<RgbaImage> + Sync,
{
    if metas.is_empty() {
        return Err(Error::Capture("no monitors found".into()));
    }
    let capture = &capture;
    let images: Vec<Result<RgbaImage>> = std::thread::scope(|scope| {
        let handles: Vec<_> = metas
            .iter()
            .map(|meta| scope.spawn(move || capture(meta)))
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err(Error::Capture("capture thread panicked".into())))
            })
            .collect()
    });
    let frames = metas
        .iter()
        .zip(images)
        .map(|(meta, image)| {
            Ok(MonitorFrame {
                monitor_id: meta.monitor_id,
                bounds: meta.bounds,
                image: image?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(FrozenFrames { frames })
}
```

Replace the existing `fn grab_all(&self) -> Result<FrozenFrames> { … }` in `impl ScreenSource for XcapSource` with:
```rust
    fn grab_all(&self) -> Result<FrozenFrames> {
        // Metadata first (cheap), then all pixel grabs at once.
        let metas = xcap::Monitor::all()
            .map_err(cap_err)?
            .iter()
            .map(|m| {
                Ok(MonitorMeta {
                    monitor_id: m.id().map_err(cap_err)?,
                    bounds: Rect::new(
                        m.x().map_err(cap_err)?,
                        m.y().map_err(cap_err)?,
                        m.width().map_err(cap_err)?,
                        m.height().map_err(cap_err)?,
                    ),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        grab_parallel(&metas, |meta| {
            // `xcap::Monitor` is not `Send` on every OS, so each thread looks its
            // monitor up again by its centre point (same units as the bounds).
            let b = meta.bounds;
            let monitor =
                xcap::Monitor::from_point(b.x + (b.width / 2) as i32, b.y + (b.height / 2) as i32)
                    .map_err(cap_err)?;
            monitor.capture_image().map_err(cap_err)
        })
    }
```

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-core capture`
Expected: all capture tests pass; `grab_parallel_overlaps_captures_and_keeps_order` sees a peak of 3 concurrent captures.

- [ ] **Step 5: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/snapjaw-core
git commit -m "perf(core): Grab all monitors in parallel after reading their metadata

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 6: OWNER RUN — measure**

Ask the owner to run three times:
```bash
cargo run --release -p snapjaw-core --example grab -- /tmp/x.png
```
Record the `grabbed 3 monitor(s) in …` times (1a sequential baseline: 182–306 ms). Target: under 150 ms. Report the numbers to the controller; they are written into the follow-ups file in 1b-ii Task 10. If still above 150 ms, do not optimise further here: 1b-ii measures the full hotkey-to-overlay time, and a ScreenCaptureKit path would be a separate, owner-approved follow-up.

---

### Task 3: Seam-free crop and pixel-repeat upscaling

At fractional scales `crop_at` rounded each piece's offset and width separately, which can leave a 1 px gap between monitors. Whole-number upscales (a 1× monitor inside a 2× Native capture) used Lanczos3, which blurs text; owner-approved change: repeat pixels instead.

**Files:**
- Modify: `crates/snapjaw-core/src/compose.rs`

**Interfaces:**
- Produces: `compose::span(offset: i32, len: u32, scale: f64) -> (u32, u32)` (crate-private): both edges rounded, so `start(a) + len(a) == start(next)`. `crop`/`compose_areas` signatures are unchanged.

- [ ] **Step 1: Write the failing tests**

In `compose.rs` `mod tests`, insert before `fn single_red_screen()`:
```rust
    #[test]
    fn integer_upscale_repeats_pixels_exactly() {
        // 1x monitor with a checkerboard; a 2x monitor next to it makes Native 2.0.
        let mut m1 = mon(1, Rect::new(0, 0, 4, 4), 1, RED);
        for (x, y, p) in m1.image.enumerate_pixels_mut() {
            if (x + y) % 2 == 0 {
                *p = BLUE;
            }
        }
        let frames = FrozenFrames {
            frames: vec![m1, mon(2, Rect::new(4, 0, 4, 4), 2, GREEN)],
        };
        let out = crop(
            &frames,
            Rect::new(0, 0, 8, 4),
            GapFill::Black,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (16, 8));
        for y in 0..8 {
            for x in 0..8 {
                let want = if (x / 2 + y / 2) % 2 == 0 { BLUE } else { RED };
                assert_eq!(*out.get_pixel(x, y), want, "pixel ({x}, {y})");
            }
        }
    }

    #[test]
    fn resize_filter_choice() {
        assert_eq!(resize_filter(2.0), FilterType::Nearest);
        assert_eq!(resize_filter(3.0), FilterType::Nearest);
        assert_eq!(resize_filter(1.5), FilterType::Lanczos3);
        assert_eq!(resize_filter(0.5), FilterType::Lanczos3);
    }

    #[test]
    fn spans_share_edges_at_fractional_scales() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5] {
            for offset in 0..40 {
                for len in 1..40 {
                    let (a_start, a_len) = span(offset, len, scale);
                    let (b_start, _) = span(offset + len as i32, 1, scale);
                    assert_eq!(
                        a_start + a_len,
                        b_start,
                        "scale {scale} offset {offset} len {len}"
                    );
                }
            }
        }
    }

    #[test]
    fn no_seam_between_monitors_at_fractional_scale() {
        // Three 1x monitors side by side; a 1.25x monitor below makes Native 1.25.
        // Old per-piece rounding left output column 2 unfilled.
        let frames = FrozenFrames {
            frames: vec![
                mon(1, Rect::new(0, 0, 1, 8), 1, RED),
                mon(2, Rect::new(1, 0, 1, 8), 1, RED),
                mon(3, Rect::new(2, 0, 6, 8), 1, RED),
                MonitorFrame {
                    monitor_id: 4,
                    bounds: Rect::new(0, 8, 8, 8),
                    image: RgbaImage::from_pixel(10, 10, RED),
                },
            ],
        };
        let out = crop(
            &frames,
            Rect::new(0, 0, 8, 16),
            GapFill::Transparent,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (10, 20));
        for (x, y, p) in out.enumerate_pixels() {
            assert_eq!(p.0[3], 255, "gap pixel at ({x}, {y})");
        }
    }
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-core compose`
Expected: compile errors for `span` and `resize_filter`. (After Step 3 lands, `integer_upscale_repeats_pixels_exactly` and `no_seam_between_monitors_at_fractional_scale` would also fail against the old `crop_at`: Lanczos blurs the checkerboard, and output column 2 stays transparent.)

- [ ] **Step 3: Implement**

Replace the whole `crop_at` function (from its doc comment `/// Crop \`area\` at an explicit output \`scale\`.` through its closing `}`) with:
```rust
/// Crop `area` at an explicit output `scale`. `area` must be non-empty.
///
/// Every edge is rounded on its own (`span`), so pieces from adjacent monitors
/// share an edge at fractional scales instead of leaving a 1 px seam.
pub(crate) fn crop_at(frames: &FrozenFrames, area: Rect, fill: GapFill, scale: f64) -> RgbaImage {
    let mut out = RgbaImage::from_pixel(
        to_px(area.width, scale),
        to_px(area.height, scale),
        fill.rgba(),
    );
    for frame in &frames.frames {
        let Some(part) = frame.bounds.intersect(&area) else {
            continue;
        };
        let (iw, ih) = frame.image.dimensions();
        if iw == 0 || ih == 0 {
            continue;
        }
        let fs = frame.scale();
        let (sx, sw) = span(part.x - frame.bounds.x, part.width, fs);
        let (sy, sh) = span(part.y - frame.bounds.y, part.height, fs);
        let (sx, sy) = (sx.min(iw - 1), sy.min(ih - 1));
        let (sw, sh) = (sw.min(iw - sx), sh.min(ih - sy));
        let src = imageops::crop_imm(&frame.image, sx, sy, sw, sh).to_image();
        let (dx, dw) = span(part.x - area.x, part.width, scale);
        let (dy, dh) = span(part.y - area.y, part.height, scale);
        let piece = if (sw, sh) == (dw, dh) {
            src
        } else {
            imageops::resize(&src, dw, dh, resize_filter(scale / fs))
        };
        imageops::replace(&mut out, &piece, i64::from(dx), i64::from(dy));
    }
    out
}

/// Pixel span `(start, len)` of the desktop span `[offset, offset + len)` at `scale`.
/// Both edges are rounded, so adjacent spans meet exactly. `len` is at least 1.
pub(crate) fn span(offset: i32, len: u32, scale: f64) -> (u32, u32) {
    let start = (f64::from(offset) * scale).round().max(0.0) as u32;
    let end = ((f64::from(offset) + f64::from(len)) * scale)
        .round()
        .max(0.0) as u32;
    (start, end.saturating_sub(start).max(1))
}

/// Whole-number upscales (1x → 2x) repeat pixels, which keeps text and UI edges
/// crisp; any other ratio (including downscales) uses Lanczos3.
fn resize_filter(ratio: f64) -> FilterType {
    let whole = ratio.round();
    if whole >= 1.0 && (ratio - whole).abs() < 1e-9 {
        FilterType::Nearest
    } else {
        FilterType::Lanczos3
    }
}
```
Keep `to_px` and `offset_px`; `keep_positions` still uses them.

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-core compose`
Expected: all compose tests pass, including the existing marker-offset tests.

- [ ] **Step 5: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/snapjaw-core
git commit -m "fix(core): Round crop edges to avoid seams and repeat pixels on whole-number upscales

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 6: OWNER RUN — compare outputs**

Ask the owner to run:
```bash
cargo run --release -p snapjaw-core --example grab -- compare /tmp/snapjaw-compare
```
It writes `desktop-native.{png,jpg,webp}` and `desktop-standard.{png,jpg,webp}` and prints size, crop and encode time for each. Look for: text from the 1080p screens is crisp (blocky at 200%, not blurry) in `desktop-native.png`, and no 1 px line between screens. Report the printed sizes and times to the controller.

---

### Task 4: Safe file writing, stem cap, history hardening

**Files:**
- Modify: `crates/snapjaw-core/src/output.rs`, `src/filename.rs`, `src/history/mod.rs`, `src/error.rs`

**Interfaces:**
- Produces:
  - `output::write_new_file(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf>`: `create_new`, first free `stem (N).ext`, fsync, removes a partial file on error.
  - `filename::unique_path` is **removed** (it checked `exists()` then wrote; use `write_new_file`).
  - `expand_pattern` keeps prefixed stems (`_` for leading dot / reserved names) within 200 bytes.
  - `Error::HistoryTooNew(i32)`.
  - `HistoryStore::open` sets a 5 s busy timeout and refuses a database whose `user_version` is newer than 1 (it does not modify it).
  - Month folders use **local time** (decision: they then match the local-time `{stamp}` in file names; a capture at 23:30 local on 30 Nov lands in `11-YYYY` even east or west of UTC).
  - History files are created with `create_new`. `CaptureRecord`'s `Debug` prints only id, time, mode, size and starred.

- [ ] **Step 1: Write the failing tests**

`output.rs` `mod tests`, before `fn extensions()`:
```rust
    #[test]
    fn write_new_file_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let a = write_new_file(dir.path(), "shot", "png", b"one").unwrap();
        let b = write_new_file(dir.path(), "shot", "png", b"two").unwrap();
        assert_eq!(a, dir.path().join("shot.png"));
        assert_eq!(b, dir.path().join("shot (2).png"));
        assert_eq!(std::fs::read(&a).unwrap(), b"one");
        assert_eq!(std::fs::read(&b).unwrap(), b"two");
    }

    #[test]
    fn write_new_file_reports_missing_folder() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("gone");
        assert!(matches!(
            write_new_file(&missing, "shot", "png", b"x"),
            Err(Error::Io(_))
        ));
    }
```

`filename.rs` `mod tests`, before `fn leading_dot_gets_prefix()`:
```rust
    #[test]
    fn prefixed_long_stem_stays_within_limit() {
        let out = expand(&format!(".{}", "a".repeat(300)));
        assert_eq!(out.len(), MAX_STEM_BYTES);
        assert!(out.starts_with("_.a"));
        let out = expand(&format!("nul.{}", "b".repeat(300)));
        assert_eq!(out.len(), MAX_STEM_BYTES);
        assert!(out.starts_with("_nul.b"));
    }
```
and delete the test `unique_path_adds_counter`.

`history/mod.rs` `mod tests`, before `fn same_stem_gets_numbered_suffix_on_both_files()`:
```rust
    #[test]
    fn month_folder_uses_local_time() {
        // 2026-11-30 23:30 UTC: November in UTC, December east of UTC+0:30.
        let at = T + 4 * DAY + 11 * 3_600_000 + 30 * 60_000;
        let local = DateTime::from_timestamp_millis(at)
            .unwrap()
            .with_timezone(&Local)
            .format("%m-%Y")
            .to_string();
        assert_eq!(month_folder(at).unwrap(), local);
        assert!(matches!(
            month_folder(i64::MAX),
            Err(Error::InvalidTimestamp(_))
        ));
    }

    #[test]
    fn newer_schema_is_refused_and_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("history");
        drop(HistoryStore::open(&root).unwrap());
        let conn = rusqlite::Connection::open(root.join("history.db")).unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
        drop(conn);
        assert!(matches!(
            HistoryStore::open(&root),
            Err(Error::HistoryTooNew(99))
        ));
        let conn = rusqlite::Connection::open(root.join("history.db")).unwrap();
        let v: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 99);
    }

    #[test]
    fn fresh_database_gets_schema_version() {
        let (_d, s) = store();
        let conn = rusqlite::Connection::open(s.root().join("history.db")).unwrap();
        let v: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
    }

    #[test]
    fn record_debug_hides_private_fields() {
        let (_d, mut s) = store();
        let mut r = add(&mut s, T, CaptureMode::Region);
        r.notes = "my password".into();
        let text = format!("{r:?}");
        assert!(
            !text.contains("password") && !text.contains("Test App"),
            "{text}"
        );
        assert!(!text.contains("shot"), "{text}");
    }
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-core`
Expected: compile errors for `write_new_file`, `month_folder`, `SCHEMA_VERSION`, `Error::HistoryTooNew`.

- [ ] **Step 3: Implement `write_new_file` and remove `unique_path`**

`output.rs`: change `use crate::error::Result;` to `use crate::error::{Error, Result};` and add below the existing `use` lines:
```rust
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Highest `(N)` suffix tried before giving up.
const MAX_NAME_ATTEMPTS: u32 = 10_000;
```
Insert before `#[cfg(test)]`:
```rust
/// Write `bytes` to `dir/stem.ext`, or `dir/stem (N).ext` with the first free N ≥ 2,
/// and return the path. Files are opened with `create_new`, so an existing file is
/// never overwritten, even one that appears between attempts. The data is flushed
/// to disk; a partly written file is removed.
pub fn write_new_file(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf> {
    for i in 1..=MAX_NAME_ATTEMPTS {
        let path = if i == 1 {
            dir.join(format!("{stem}.{ext}"))
        } else {
            dir.join(format!("{stem} ({i}).{ext}"))
        };
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        };
        if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(e.into());
        }
        return Ok(path);
    }
    Err(Error::Io(std::io::Error::new(
        ErrorKind::AlreadyExists,
        "no free file name",
    )))
}
```

`filename.rs`: delete `pub fn unique_path` with its doc comment, remove the now-unused `use std::path::{Path, PathBuf};`, and replace
```rust
    } else if capped.starts_with('.') || is_windows_reserved(capped) {
        format!("_{capped}")
```
with
```rust
    } else if capped.starts_with('.') || is_windows_reserved(capped) {
        // Keep room for the `_` so the stem stays within MAX_STEM_BYTES; history
        // rejects longer stems, and saved and history names must stay identical.
        let shorter = trim_to_bytes(capped, MAX_STEM_BYTES - 1).trim_end_matches(['.', ' ']);
        format!("_{shorter}")
```

- [ ] **Step 4: Implement the history changes**

`error.rs`, after the `Capture(String)` variant:
```rust
    #[error("history database version {0} is newer than this app supports")]
    HistoryTooNew(i32),
```

`history/mod.rs`:
1. In the module doc, replace `(month from \`created_at\`, UTC; \`<stem>\` is the` with the two lines
```rust
//! `MM-YYYY/<stem>.thumb.png` (month from `created_at` in local time, matching the
//! local-time stamps in file names; `<stem>` is the
```
2. Replace the imports `use chrono::{DateTime, Datelike};` and `use std::fs;` / `use std::path::…` block so the `use` section reads:
```rust
use crate::error::{Error, Result};
use crate::mode::CaptureMode;
use chrono::{DateTime, Datelike, Local};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// Schema version stored in `PRAGMA user_version`.
const SCHEMA_VERSION: i32 = 1;
/// How long a write waits for another connection's lock before failing.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
/// Highest `(N)` suffix tried before giving up.
const MAX_NAME_ATTEMPTS: u32 = 10_000;
```
3. Delete the line `PRAGMA user_version = 1;` from `SCHEMA`.
4. Change `#[derive(Debug, Clone, PartialEq, Eq)]` on `CaptureRecord` to `#[derive(Clone, PartialEq, Eq)]` and insert after the struct:
```rust
/// Never prints paths, notes, OCR text, annotations or the app name: they are
/// private and must not reach logs.
impl std::fmt::Debug for CaptureRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CaptureRecord")
            .field("id", &self.id)
            .field("created_at", &self.created_at)
            .field("mode", &self.mode)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("starred", &self.starred)
            .field("size_bytes", &self.size_bytes)
            .finish_non_exhaustive()
    }
}
```
5. In `open`, replace `conn.execute_batch(SCHEMA)?;` with:
```rust
        conn.busy_timeout(BUSY_TIMEOUT)?;
        let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(Error::HistoryTooNew(version));
        }
        conn.execute_batch(SCHEMA)?;
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
```
6. In `insert`, replace the four lines from `let when = DateTime::from_timestamp_millis(new.created_at)` through `let rel_dir = PathBuf::from(format!(…));` with:
```rust
        // Only a month folder created here is restricted to the user.
        let rel_dir = PathBuf::from(month_folder(new.created_at)?);
```
and replace the block from `let (image_rel, thumb_rel) = free_names(&self.root, &rel_dir, &stem);` through the closing `}` of `if let Err(e) = written { … }` with:
```rust
        // On error `tx` is dropped, which rolls the row back.
        let (image_rel, thumb_rel) =
            create_pair(&self.root, &rel_dir, &stem, new.image_png, new.thumb_png)?;
        let image_abs = self.root.join(&image_rel);
        let thumb_abs = self.root.join(&thumb_rel);
```
7. Replace `fn free_names` (with its doc comment) by:
```rust
/// `MM-YYYY` folder name for a capture time, in local time like the file-name stamps.
fn month_folder(created_at_ms: i64) -> Result<String> {
    let when = DateTime::from_timestamp_millis(created_at_ms)
        .ok_or(Error::InvalidTimestamp(created_at_ms))?
        .with_timezone(&Local);
    Ok(format!("{:02}-{:04}", when.month(), when.year()))
}

/// Creates and fills the first free `<stem>[ (N)].png` / `.thumb.png` pair, using
/// `create_new` so an existing file is never overwritten. Returns relative paths.
fn create_pair(
    root: &Path,
    rel_dir: &Path,
    stem: &str,
    image: &[u8],
    thumb: &[u8],
) -> Result<(PathBuf, PathBuf)> {
    for i in 1..=MAX_NAME_ATTEMPTS {
        let name = if i == 1 {
            stem.to_string()
        } else {
            format!("{stem} ({i})")
        };
        let image_rel = rel_dir.join(format!("{name}.png"));
        let thumb_rel = rel_dir.join(format!("{name}.thumb.png"));
        let image_abs = root.join(&image_rel);
        let thumb_abs = root.join(&thumb_rel);
        let Some(mut image_file) = create_new(&image_abs)? else {
            continue;
        };
        let mut thumb_file = match create_new(&thumb_abs) {
            Ok(Some(f)) => f,
            Ok(None) => {
                drop(image_file);
                remove_quietly(&image_abs);
                continue;
            }
            Err(e) => {
                drop(image_file);
                remove_quietly(&image_abs);
                return Err(e);
            }
        };
        let written = image_file
            .write_all(image)
            .and_then(|()| thumb_file.write_all(thumb));
        if let Err(e) = written {
            drop((image_file, thumb_file));
            remove_quietly(&image_abs);
            remove_quietly(&thumb_abs);
            return Err(e.into());
        }
        return Ok((image_rel, thumb_rel));
    }
    Err(Error::Io(std::io::Error::new(
        ErrorKind::AlreadyExists,
        "no free file name",
    )))
}

/// `Ok(None)` when the file already exists.
fn create_new(path: &Path) -> Result<Option<File>> {
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(f) => Ok(Some(f)),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(None),
        Err(e) => Err(e.into()),
    }
}
```

- [ ] **Step 5: Run and confirm they pass**

Run: `cargo test -p snapjaw-core`
Expected: all pass, including `existing_thumb_name_also_forces_suffix`, `unsafe_stems_fall_back_to_id`, `newer_schema_is_refused_and_left_untouched`, `month_folder_uses_local_time`, `prefixed_long_stem_stays_within_limit`, `write_new_file_never_overwrites`.

- [ ] **Step 6: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/snapjaw-core
git commit -m "fix(core): Write files with create_new, cap prefixed stems and harden history

Month folders now use local time to match file-name stamps. The history
database refuses newer schemas and waits for locks.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Settings hardening and history location

**Files:**
- Modify: `crates/snapjaw-core/src/settings.rs`

**Interfaces:**
- Produces:
  - `HistorySettings.location: Option<PathBuf>` (default `None` = private app-data folder; serde default, so old files load).
  - `settings::MAX_STACK_PADDING: u32 = 256`.
  - `Settings::normalize` additionally: unbinds unparsable accelerators, clamps `stack_padding`, resets a blank `filename_pattern` to the default.
  - `SettingsStore::save` fsyncs the temp file and the folder; renames retry on Windows sharing errors (5, 32, 33) up to 5 × 50 ms.
  - `SettingsStore::load` no longer fails when the corrupt-file backup or the newer-version copy cannot be written (logged, not fatal).

- [ ] **Step 1: Write the failing tests**

In `defaults_match_spec`, add `assert_eq!(s.history.location, None);` before the `hotkeys.len()` assert. Then add after `defaults_match_spec`:
```rust
    #[test]
    fn history_location_round_trips() {
        let (_d, st) = store();
        let mut s = Settings::default();
        s.history.location = Some(PathBuf::from("/data/shots"));
        st.save(&s).unwrap();
        assert_eq!(
            st.load().unwrap().settings.history.location,
            Some(PathBuf::from("/data/shots"))
        );
    }

    #[test]
    fn normalize_unbinds_invalid_accelerators_and_fixes_pattern_and_padding() {
        let mut s = Settings::default();
        s.hotkeys[0].accelerator = Some("Ctrl+Nope".into());
        s.capture.stack_padding = 100_000;
        s.output.filename_pattern = "   ".into();
        s.normalize();
        assert_eq!(s.hotkeys[0].accelerator, None);
        assert_eq!(s.capture.stack_padding, MAX_STACK_PADDING);
        assert_eq!(s.output.filename_pattern, DEFAULT_PATTERN);
        assert_eq!(
            s.binding(HotkeyAction::CaptureWindow)
                .unwrap()
                .accelerator
                .as_deref(),
            Some("Alt+Shift+2")
        );
    }

    #[test]
    fn failed_corrupt_backup_still_loads_defaults() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        fs::write(st.path(), "{ not json").unwrap();
        // A non-empty directory where the backup should go makes the rename fail.
        fs::create_dir_all(st.backup_path().join("blocker")).unwrap();
        let loaded = st.load().unwrap();
        assert!(loaded.recovered_from_corrupt);
        assert_eq!(loaded.settings, Settings::default());
    }

    #[test]
    fn failed_newer_version_copy_still_loads() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        fs::write(st.path(), r#"{"version":2}"#).unwrap();
        fs::create_dir_all(with_suffix(st.path(), ".v2.bak").join("blocker")).unwrap();
        let loaded = st.load().unwrap();
        assert_eq!(loaded.newer_version, Some(2));
    }
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-core settings`
Expected: compile errors (`location`, `MAX_STACK_PADDING`).

- [ ] **Step 3: Implement**

Imports and constant (replace the `use crate::hotkeys::…` line and add the new `use`s and constant):
```rust
use crate::compose::{GapFill, MultiLayout, OutputResolution};
use crate::error::Result;
use crate::filename::DEFAULT_PATTERN;
use crate::hotkeys::{
    ALLOWED_DELAYS, Accelerator, AfterCapture, HotkeyAction, HotkeyBinding, default_bindings,
};
use crate::output::{EncodeOptions, ImageFormat};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const SETTINGS_VERSION: u32 = 1;
/// Largest gap between stacked multi-capture areas, in pixels.
pub const MAX_STACK_PADDING: u32 = 256;
```

`HistorySettings` and its `Default`:
```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistorySettings {
    pub enabled: bool,
    /// History root folder. `None` = the private app-data folder.
    pub location: Option<PathBuf>,
    pub max_age_days: Option<u32>,
    pub max_size_mb: Option<u64>,
}

impl Default for HistorySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            location: None,
            max_age_days: Some(30),
            max_size_mb: Some(2048),
        }
    }
}
```

In `normalize`, update the doc comment and replace the `for b in &mut self.hotkeys { … }` loop with:
```rust
    /// Repair values from a loaded file: one binding per action (first wins),
    /// missing actions get defaults, invalid delays reset to 0, unparsable
    /// accelerators unbound, numeric ranges clamped, a blank filename pattern
    /// reset to the default, version bumped.
    pub fn normalize(&mut self) {
        let mut seen = HashSet::new();
        self.hotkeys.retain(|b| seen.insert(b.action));
        for d in default_bindings() {
            if !seen.contains(&d.action) {
                self.hotkeys.push(d);
            }
        }
        self.hotkeys.sort_by_key(|b| b.action);
        for b in &mut self.hotkeys {
            if !ALLOWED_DELAYS.contains(&b.delay_secs) {
                b.delay_secs = 0;
            }
            if b.accelerator
                .as_deref()
                .is_some_and(|a| Accelerator::parse(a).is_err())
            {
                // Never log the accelerator text itself; the action name is enough.
                tracing::warn!(action = ?b.action, "invalid hotkey in settings; unbound");
                b.accelerator = None;
            }
        }
        self.capture.stack_padding = self.capture.stack_padding.min(MAX_STACK_PADDING);
        if self.output.filename_pattern.trim().is_empty() {
            self.output.filename_pattern = DEFAULT_PATTERN.into();
        }
```
(the lines before `self.output.png_level = …` stay as they are).

In `load`, replace the `Ok(mut settings) => { … }` and `Err(err) => { … }` arms with:
```rust
            Ok(mut settings) => {
                let file_version = settings.version;
                let mut newer_version = None;
                if file_version > SETTINGS_VERSION {
                    let copy = with_suffix(&self.path, &format!(".v{file_version}.bak"));
                    if let Err(e) = fs::copy(&self.path, copy) {
                        // Not fatal: the original stays in place until the next save.
                        tracing::warn!(kind = ?e.kind(), "could not keep a copy of the newer settings file");
                    }
                    tracing::warn!(file_version, "settings file was written by a newer version");
                    newer_version = Some(file_version);
                } else if file_version < SETTINGS_VERSION {
                    migrate(&mut settings, file_version);
                }
                settings.normalize();
                Ok(Loaded {
                    settings,
                    recovered_from_corrupt: false,
                    newer_version,
                })
            }
            Err(err) => {
                // Never log `%err`: its text can echo file content.
                tracing::warn!(
                    line = err.line(),
                    column = err.column(),
                    category = %format!("{:?}", err.classify()),
                    "settings file is corrupt; backing it up and using defaults"
                );
                if let Err(e) = rename_with_retry(&self.path, &self.backup_path()) {
                    // Not fatal: defaults still load; the next save replaces the file.
                    tracing::warn!(kind = ?e.kind(), "could not back up the corrupt settings file");
                }
                Ok(Loaded {
                    settings: Settings::default(),
                    recovered_from_corrupt: true,
                    newer_version: None,
                })
            }
```

Replace `save` and add the helpers after the `impl SettingsStore` block:
```rust
    /// Write to a temp file, flush it to disk, then rename over the real one, so a
    /// crash or power loss leaves either the old or the new file, never a torn one.
    pub fn save(&self, settings: &Settings) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = with_suffix(&self.path, ".tmp");
        {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(&serde_json::to_vec_pretty(settings)?)?;
            file.sync_all()?;
        }
        rename_with_retry(&tmp, &self.path)?;
        sync_parent_dir(&self.path);
        Ok(())
    }
}

/// Windows refuses a rename while another process (antivirus, search indexer) has
/// the file open. Retry briefly on those errors only.
fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut attempt = 0;
    loop {
        match fs::rename(from, to) {
            Err(e) if attempt < 5 && is_transient_lock(&e) => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

/// ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32), ERROR_LOCK_VIOLATION (33).
fn is_transient_lock(e: &std::io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

/// Makes the rename itself durable. Best effort: some file systems refuse it.
#[cfg(unix)]
fn sync_parent_dir(path: &Path) {
    if let Some(Ok(dir)) = path.parent().map(fs::File::open) {
        let _ = dir.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_parent_dir(_path: &Path) {}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-core settings`
Expected: all settings tests pass.

- [ ] **Step 5: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/snapjaw-core
git commit -m "fix(core): Make settings saves durable, backups non-fatal and add history location

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: Hotkey conflict rules

**Files:**
- Modify: `crates/snapjaw-core/src/hotkeys.rs`

**Interfaces:**
- Produces:
  - `hotkeys::ConflictKind { SameKey, DuplicateAction }`
  - `hotkeys::Conflict { first, second, kind: ConflictKind, accelerator: Option<String> }` (`accelerator` was `String`)
  - `find_conflicts` reports **every** pair on one physical key, and two bindings for the same action (even unbound).
  - `Accelerator::parse` rejects `CmdOrCtrl` together with `Ctrl` or `Super` (`"CmdOrCtrl already means Ctrl or Cmd"`).
- Plan 1b-ii relies on: `ConflictKind::SameKey`, `Conflict.first/second`.

- [ ] **Step 1: Write the failing tests**

In `mod tests`, insert before `fn unbound_and_invalid_bindings_never_conflict()`:
```rust
    #[test]
    fn every_pair_on_one_key_is_reported() {
        let b = vec![
            HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("Alt+Shift+9")),
            HotkeyBinding::new(HotkeyAction::CaptureWindow, Some("shift+alt+9")),
            HotkeyBinding::new(HotkeyAction::CaptureScreen, Some("Option+Shift+9")),
        ];
        let pairs: Vec<_> = find_conflicts(&b, Platform::Other)
            .iter()
            .map(|c| (c.first, c.second, c.kind))
            .collect();
        use HotkeyAction::*;
        assert_eq!(
            pairs,
            vec![
                (CaptureRegion, CaptureWindow, ConflictKind::SameKey),
                (CaptureRegion, CaptureScreen, ConflictKind::SameKey),
                (CaptureWindow, CaptureScreen, ConflictKind::SameKey),
            ]
        );
    }

    #[test]
    fn duplicate_action_is_reported_even_when_unbound() {
        let b = vec![
            HotkeyBinding::new(HotkeyAction::Ocr, None),
            HotkeyBinding::new(HotkeyAction::Ocr, Some("Ctrl+O")),
        ];
        let c = find_conflicts(&b, Platform::Other);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].kind, ConflictKind::DuplicateAction);
        assert_eq!(c[0].accelerator, None);
    }

    #[test]
    fn cmd_or_ctrl_cannot_be_combined_with_ctrl_or_super() {
        assert_eq!(
            why("CmdOrCtrl+Ctrl+A"),
            "CmdOrCtrl already means Ctrl or Cmd"
        );
        assert_eq!(
            why("CmdOrCtrl+Cmd+A"),
            "CmdOrCtrl already means Ctrl or Cmd"
        );
        assert!(Accelerator::parse("CmdOrCtrl+Alt+A").is_ok());
    }

    #[test]
    fn alias_spellings_conflict_with_canonical_names() {
        let b = vec![
            HotkeyBinding::new(HotkeyAction::PinLast, Some("Option+Command+K")),
            HotkeyBinding::new(HotkeyAction::OpenLast, Some("Alt+Super+K")),
        ];
        let c = find_conflicts(&b, Platform::MacOs);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].accelerator.as_deref(), Some("Alt+Super+K"));
    }
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-core hotkeys`
Expected: compile errors for `ConflictKind` and `c.kind`.

- [ ] **Step 3: Implement**

In `Accelerator::parse`, after `let key = key.ok_or_else(|| err("missing key"))?;` insert:
```rust
        if modifiers.contains(&Modifier::CmdOrCtrl)
            && (modifiers.contains(&Modifier::Ctrl) || modifiers.contains(&Modifier::Super))
        {
            return Err(err("CmdOrCtrl already means Ctrl or Cmd"));
        }
```

Replace `pub struct Conflict { … }` (with its derive) and the whole `find_conflicts` function (with its doc comment) by:
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    /// Both bindings resolve to the same physical shortcut.
    SameKey,
    /// The same action is bound twice.
    DuplicateAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub first: HotkeyAction,
    pub second: HotkeyAction,
    pub kind: ConflictKind,
    /// Canonical shortcut for `SameKey`; the first binding's shortcut, if any,
    /// for `DuplicateAction`.
    pub accelerator: Option<String>,
}

/// Every pair of bindings that clash on `platform`: same physical shortcut, or the
/// same action listed twice. Unbound and unparsable bindings never clash on keys
/// (invalid ones are reported by the settings UI via `Accelerator::parse`).
pub fn find_conflicts(bindings: &[HotkeyBinding], platform: Platform) -> Vec<Conflict> {
    let parsed: Vec<(HotkeyAction, Option<Accelerator>)> = bindings
        .iter()
        .map(|b| {
            let acc = b
                .accelerator
                .as_deref()
                .and_then(|raw| Accelerator::parse(raw).ok());
            (b.action, acc)
        })
        .collect();
    let mut conflicts = Vec::new();
    for (i, (first, a)) in parsed.iter().enumerate() {
        for (second, b) in &parsed[i + 1..] {
            let same_key = match (a, b) {
                (Some(a), Some(b)) => a.resolved(platform) == b.resolved(platform),
                _ => false,
            };
            let kind = if same_key {
                ConflictKind::SameKey
            } else if first == second {
                ConflictKind::DuplicateAction
            } else {
                continue;
            };
            conflicts.push(Conflict {
                first: *first,
                second: *second,
                kind,
                accelerator: a.as_ref().map(Accelerator::to_canonical),
            });
        }
    }
    conflicts
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-core hotkeys`
Expected: all hotkey tests pass, old and new.

- [ ] **Step 5: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/snapjaw-core
git commit -m "fix(core): Report every hotkey conflict pair and reject CmdOrCtrl with Ctrl or Super

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

Expected totals now: `cargo test --workspace` passes 122 core unit tests plus 1 ignored live test (fewer on Windows, where the Unix permission tests are compiled out).

---

### Task 7: Toolchain bump and the UI scaffold

**Files:**
- Modify: `Cargo.toml`, `.gitignore`
- Create: `package.json`, `pnpm-lock.yaml`, `vite.config.ts`, `svelte.config.js`, `tsconfig.json`, `ui/overlay.html`, `ui/src/vite-env.d.ts`, `ui/src/overlay/main.ts`, `ui/src/overlay/Overlay.svelte`, `ui/src/overlay/smoke.test.ts`

**Interfaces:**
- Produces: `pnpm dev` (Vite on port 5173), `pnpm build` (→ `ui/dist/overlay.html`), `pnpm test` (vitest over `ui/src/**/*.test.ts`), `pnpm check` (`tsc --noEmit`).

- [ ] **Step 1: Check the toolchain**

Run: `rustc --version && node --version && pnpm --version`
Expected: rustc ≥ 1.90, node 22, pnpm 11. If rustc is below 1.90, stop and ask the controller (see Global Constraints).

- [ ] **Step 2: Raise the workspace MSRV**

In `Cargo.toml` set `rust-version = "1.90"` (Tauri 2.12 requires it; `snapjaw-core` builds unchanged).

- [ ] **Step 3: Install the JS toolchain**

From the repo root:
```bash
cat > package.json <<'EOF'
{
  "name": "snapjaw",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "packageManager": "pnpm@11.23.0",
  "scripts": {
    "dev": "vite",
    "build": "vite build",
    "check": "tsc --noEmit -p tsconfig.json",
    "test": "vitest run",
    "tauri": "tauri"
  }
}
EOF
pnpm add -D vite svelte @sveltejs/vite-plugin-svelte typescript vitest @tauri-apps/cli@^2
pnpm add @tauri-apps/api@^2
```
Expected: `package.json` gains `dependencies` (`@tauri-apps/api` 2.x) and `devDependencies` (versions current on the day; at planning time: svelte 5.59, vite 8.3, @sveltejs/vite-plugin-svelte 7.3, typescript 7.0, vitest 5.1, @tauri-apps/cli 2.12), and `pnpm-lock.yaml` is created. If pnpm reports ignored build scripts, run `pnpm approve-builds` and approve only `esbuild`.

- [ ] **Step 4: Config files**

`vite.config.ts`:
```ts
import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { fileURLToPath } from 'node:url';

// Tauri serves `ui/dist` in release builds and this dev server in `tauri dev`.
export default defineConfig({
  root: 'ui',
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'es2022',
    rollupOptions: {
      input: { overlay: fileURLToPath(new URL('./ui/overlay.html', import.meta.url)) },
    },
  },
  test: {
    include: ['src/**/*.test.ts'],
    environment: 'node',
  },
});
```

`svelte.config.js`:
```js
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

export default { preprocess: vitePreprocess() };
```

`tsconfig.json`:
```json
{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "Bundler",
    "lib": ["ES2022", "DOM", "DOM.Iterable"],
    "types": ["vite/client"],
    "strict": true,
    "noEmit": true,
    "isolatedModules": true,
    "verbatimModuleSyntax": true,
    "skipLibCheck": true
  },
  "include": ["ui/src/**/*.ts"]
}
```

`ui/overlay.html`:
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <title>SnapJaw overlay</title>
    <style>
      html, body { margin: 0; padding: 0; overflow: hidden; background: transparent; cursor: crosshair; user-select: none; }
    </style>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/overlay/main.ts"></script>
  </body>
</html>
```

`ui/src/vite-env.d.ts`:
```ts
/// <reference types="svelte" />
/// <reference types="vite/client" />
```

`ui/src/overlay/main.ts`:
```ts
import { mount } from 'svelte';
import Overlay from './Overlay.svelte';

mount(Overlay, { target: document.getElementById('app')! });
```

`ui/src/overlay/Overlay.svelte` (placeholder; 1b-ii Task 9 replaces it):
```svelte
<script lang="ts">
  // Filled in by plan 1b-ii.
</script>
```

`ui/src/overlay/smoke.test.ts` (1b-ii Task 8 deletes it):
```ts
import { describe, expect, it } from 'vitest';

describe('test runner', () => {
  it('runs', () => {
    expect(1 + 1).toBe(2);
  });
});
```

Replace `.gitignore` with:
```
/target
.idea/
.DS_Store
*.png
!docs/**/*.png
!app/icons/*.png
node_modules/
ui/dist/
app/gen/
```

- [ ] **Step 5: Run the UI checks**

Run: `pnpm check && pnpm test && pnpm build`
Expected: `tsc` prints nothing; `Tests 1 passed (1)`; Vite writes `ui/dist/overlay.html` and one JS asset.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml .gitignore package.json pnpm-lock.yaml vite.config.ts svelte.config.js tsconfig.json ui
git commit -m "build: Add Vite, Svelte and vitest scaffold and raise MSRV to 1.90 for Tauri

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: Tauri app crate scaffold

**Files:**
- Modify: `Cargo.toml` (member), `README.md`
- Create: `app/Cargo.toml`, `app/build.rs`, `app/tauri.conf.json`, `app/capabilities/overlay.json`, `app/icons/snapjaw.svg` (+ generated icons), `app/src/main.rs`, `app/src/lib.rs`

**Interfaces:**
- Produces: crate `snapjaw-app` (lib `snapjaw_app`, bin `snapjaw`), `snapjaw_app::run()`. Overlay windows are labelled `overlay-<n>` (capability scope). Bundle identifier `org.snapjaw.desktop`. `app.macOSPrivateApi` is on (transparent overlay windows on macOS).

- [ ] **Step 1: Crate files**

In the root `Cargo.toml`: `members = ["crates/snapjaw-core", "app"]`.

`app/Cargo.toml`:
```toml
[package]
name = "snapjaw-app"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
description = "SnapJaw desktop app: tray, hotkeys, capture overlay and output"

[lib]
name = "snapjaw_app"
path = "src/lib.rs"

[[bin]]
name = "snapjaw"
path = "src/main.rs"

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
snapjaw-core = { path = "../crates/snapjaw-core" }
tauri = { version = "2.12", features = ["tray-icon", "macos-private-api"] }
tauri-plugin-global-shortcut = "2.4"
tauri-plugin-clipboard-manager = "2.5"
tauri-plugin-autostart = "2.7"
tauri-plugin-notification = "2.8"
tauri-plugin-single-instance = "2.5"
tauri-plugin-dialog = "2.8"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"
tracing = "0.1"
tracing-subscriber = { version = "0.3", default-features = false, features = ["fmt", "std"] }
chrono = { version = "0.4.45", default-features = false, features = ["clock", "std"] }
image = { version = "0.25", default-features = false, features = ["png", "jpeg", "webp"] }

[target.'cfg(target_os = "macos")'.dependencies]
objc2-app-kit = { version = "0.3.2", default-features = false, features = ["std", "NSResponder", "NSWindow"] }
objc2-core-graphics = { version = "0.3.2", default-features = false, features = ["std", "CGWindow"] }

[dev-dependencies]
tempfile = "3"
```
(The `objc2-*` entries are used by 1b-ii; they are declared now so the lockfile settles once.)

`app/build.rs`:
```rust
fn main() {
    tauri_build::build();
}
```

`app/tauri.conf.json`:
```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "SnapJaw",
  "version": "0.1.0",
  "identifier": "org.snapjaw.desktop",
  "build": {
    "beforeDevCommand": "pnpm dev",
    "devUrl": "http://localhost:5173",
    "beforeBuildCommand": "pnpm build",
    "frontendDist": "../ui/dist"
  },
  "app": {
    "macOSPrivateApi": true,
    "windows": [],
    "security": {
      "csp": "default-src 'self'; img-src 'self' data: snapjaw: http://snapjaw.localhost; connect-src ipc: http://ipc.localhost snapjaw: http://snapjaw.localhost; style-src 'self' 'unsafe-inline'",
      "devCsp": null
    }
  },
  "bundle": {
    "active": true,
    "targets": [
      "dmg",
      "nsis",
      "appimage",
      "deb"
    ],
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ],
    "macOS": {
      "minimumSystemVersion": "14.0"
    }
  }
}
```

`app/capabilities/overlay.json`:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "overlay",
  "description": "Capture overlays: events only for now. SnapJaw's own commands need no permission.",
  "windows": ["overlay-*"],
  "permissions": ["core:event:default"]
}
```

`app/src/main.rs`:
```rust
// No console window for release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    snapjaw_app::run();
}
```

`app/src/lib.rs`:
```rust
//! SnapJaw desktop shell (Tauri 2) on top of `snapjaw-core`.

/// Starts the app. Plan 1b-ii fills in tray, hotkeys and the capture flow.
pub fn run() {
    tauri::Builder::default()
        .build(tauri::generate_context!())
        .expect("failed to build the SnapJaw app")
        .run(|_app, event| {
            // SnapJaw lives in the tray: closing the last window must not quit.
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}
```

- [ ] **Step 2: Icons (SnapJaw's own artwork)**

`app/icons/snapjaw.svg`:
```svg
<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <rect x="64" y="64" width="896" height="896" rx="200" fill="#1f6feb"/>
  <path d="M260 380 V260 H380 M644 260 H764 V380 M764 644 V764 H644 M380 764 H260 V644"
        fill="none" stroke="#ffffff" stroke-width="72" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M400 470 L470 420 L540 470 L610 420 L640 440 V540 L610 600 L540 560 L470 600 L400 560 L384 540 V490 Z"
        fill="#ffffff"/>
</svg>
```
Generate and trim to the desktop set:
```bash
pnpm tauri icon app/icons/snapjaw.svg -o app/icons
rm -rf app/icons/android app/icons/ios app/icons/Square*Logo.png app/icons/StoreLogo.png app/icons/64x64.png
ls app/icons
```
Expected: `128x128.png 128x128@2x.png 32x32.png icon.icns icon.ico icon.png snapjaw.svg`.

- [ ] **Step 3: Build**

```bash
pnpm build
cargo build -p snapjaw-app
pnpm tauri build --debug --no-bundle
```
Expected: both builds finish; the last prints `Built application at: …/target/debug/snapjaw`. `app/gen/` is created and ignored by git. Do not launch the binary.

- [ ] **Step 4: README**

Replace the `## Develop` section of `README.md` with:
```markdown
## Develop

Needs Rust ≥ 1.90, Node 22 and pnpm 11.

    pnpm install
    pnpm build              # the app crate embeds ui/dist, so build the UI first
    cargo test --workspace
    pnpm test
    pnpm tauri dev          # run the app with the Vite dev server

Smoke test of the capture library on a real desktop:

    cargo run --release -p snapjaw-core --example grab -- /tmp/desktop.png
    cargo run --release -p snapjaw-core --example grab -- compare /tmp/snapjaw-compare

On macOS these need Screen Recording permission for your terminal (or for SnapJaw).

CLI (forwards to the running app): `snapjaw capture region|window|screen|all-screens`.
```

- [ ] **Step 5: Lint and commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add Cargo.toml Cargo.lock README.md app
git commit -m "feat(app): Add Tauri 2 app crate with config, capability and icons

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 9: Rotating log file

**Files:**
- Create: `app/src/logging.rs`
- Modify: `app/src/lib.rs`

**Interfaces:**
- Produces:
  - `logging::RotatingFile::open(dir: &Path, stem: &str, max_bytes: u64, keep: usize) -> io::Result<RotatingFile>` (`impl Write`), `path(index) -> PathBuf`
  - `logging::SharedLog` (`Clone`, `Write`, `MakeWriter`)
  - `logging::init(dir: &Path) -> io::Result<()>`: INFO and above to `<dir>/snapjaw.log`, rotated `snapjaw.1.log` … `snapjaw.4.log`, 1 MB each (spec §5: 5 × 1 MB).
  - `MAX_FILE_BYTES`, `KEEP_FILES`

- [ ] **Step 1: Write the failing tests**

Create `app/src/logging.rs` containing only the tests module:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: usize) -> Vec<u8> {
        format!("{n:029}\n").into_bytes() // 30 bytes
    }

    #[test]
    fn rotates_and_keeps_at_most_keep_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut log = RotatingFile::open(dir.path(), "t", 100, 3).unwrap();
        for n in 0..20 {
            log.write_all(&line(n)).unwrap();
        }
        log.flush().unwrap();
        for i in 0..3 {
            let len = fs::metadata(log.path(i)).unwrap().len();
            assert!(len <= 100, "file {i} has {len} bytes");
        }
        assert!(!log.path(3).exists());
        // Newest line is in the live file, older ones moved down.
        let live = fs::read_to_string(log.path(0)).unwrap();
        assert!(live.ends_with(&String::from_utf8(line(19)).unwrap()));
    }

    #[test]
    fn reopening_continues_counting_existing_bytes() {
        let dir = tempfile::tempdir().unwrap();
        {
            let mut log = RotatingFile::open(dir.path(), "t", 100, 2).unwrap();
            log.write_all(&line(1)).unwrap();
            log.write_all(&line(2)).unwrap();
        }
        let mut log = RotatingFile::open(dir.path(), "t", 100, 2).unwrap();
        log.write_all(&line(3)).unwrap(); // 90 bytes: still fits
        assert!(!log.path(1).exists());
        log.write_all(&line(4)).unwrap(); // 120 bytes: rotates
        assert!(log.path(1).exists());
        assert_eq!(fs::metadata(log.path(0)).unwrap().len(), 30);
    }

    #[test]
    fn single_oversized_line_is_still_written() {
        let dir = tempfile::tempdir().unwrap();
        let mut log = RotatingFile::open(dir.path(), "t", 10, 2).unwrap();
        log.write_all(&line(7)).unwrap();
        assert_eq!(fs::metadata(log.path(0)).unwrap().len(), 30);
    }
}
```
Add `pub mod logging;` to `app/src/lib.rs` (below the crate doc comment).

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-app logging`
Expected: compile errors (`RotatingFile` not found).

- [ ] **Step 3: Implement**

Put above the tests module:
```rust
//! Local rotating log file: `snapjaw.log` plus `snapjaw.1.log` … `snapjaw.4.log`,
//! 1 MB each (spec §5).
//!
//! Log lines carry event names, counts, error kinds and timings only. Never log
//! pixels, OCR text, notes, app names, window titles, file names or paths.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tracing_subscriber::fmt::MakeWriter;

pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const KEEP_FILES: usize = 5;
const STEM: &str = "snapjaw";

/// Append-only log file that rotates to `<stem>.1.log` … when it would grow
/// past `max_bytes`, keeping `keep` files in total.
pub struct RotatingFile {
    dir: PathBuf,
    stem: String,
    max_bytes: u64,
    keep: usize,
    file: Option<File>,
    written: u64,
}

impl RotatingFile {
    pub fn open(dir: &Path, stem: &str, max_bytes: u64, keep: usize) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let path = dir.join(format!("{stem}.log"));
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let written = file.metadata()?.len();
        Ok(Self {
            dir: dir.to_path_buf(),
            stem: stem.to_string(),
            max_bytes,
            keep: keep.max(1),
            file: Some(file),
            written,
        })
    }

    /// `index` 0 is the live file.
    pub fn path(&self, index: usize) -> PathBuf {
        if index == 0 {
            self.dir.join(format!("{}.log", self.stem))
        } else {
            self.dir.join(format!("{}.{index}.log", self.stem))
        }
    }

    fn rotate(&mut self) -> io::Result<()> {
        // Close first: Windows cannot rename an open file.
        self.file = None;
        match fs::remove_file(self.path(self.keep - 1)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        for i in (0..self.keep - 1).rev() {
            let from = self.path(i);
            if from.exists() {
                fs::rename(&from, self.path(i + 1))?;
            }
        }
        self.file = Some(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.path(0))?,
        );
        self.written = 0;
        Ok(())
    }
}

impl Write for RotatingFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.file.is_none()
            || (self.written > 0 && self.written + buf.len() as u64 > self.max_bytes)
        {
            self.rotate()?;
        }
        let file = self.file.as_mut().expect("rotate always opens a file");
        let n = file.write(buf)?;
        self.written += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), Write::flush)
    }
}

/// Thread-safe handle used as the `tracing` writer.
#[derive(Clone)]
pub struct SharedLog(Arc<Mutex<RotatingFile>>);

impl SharedLog {
    pub fn new(file: RotatingFile) -> Self {
        Self(Arc::new(Mutex::new(file)))
    }
}

impl Write for SharedLog {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).flush()
    }
}

impl<'a> MakeWriter<'a> for SharedLog {
    type Writer = SharedLog;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Send `tracing` output at INFO and above to the rotating file in `dir`.
pub fn init(dir: &Path) -> io::Result<()> {
    let file = RotatingFile::open(dir, STEM, MAX_FILE_BYTES, KEEP_FILES)?;
    tracing_subscriber::fmt()
        .with_writer(SharedLog::new(file))
        .with_ansi(false)
        .with_target(false)
        .with_max_level(tracing::Level::INFO)
        .try_init()
        .map_err(|e| io::Error::other(e.to_string()))
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-app logging`
Expected: 3 passed.

- [ ] **Step 5: Lint and commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add app
git commit -m "feat(app): Add rotating 5 x 1 MB log file

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 10: App paths and CLI parsing

**Files:**
- Create: `app/src/paths.rs`, `app/src/cli.rs`
- Modify: `app/src/lib.rs`

**Interfaces:**
- Produces:
  - `paths::AppPaths { settings_file, default_history_root, log_dir }`, `AppPaths::from_dirs(config, data, log)`, `AppPaths::history_root(&HistorySettings) -> PathBuf`
  - `cli::Cli { Start, Capture(HotkeyAction), Print(String), Fail(String) }`, `cli::parse(&[String]) -> Cli` (args without program name; `-psn_*` ignored), `cli::USAGE`
- Plan 1b-ii relies on: `cli::parse` for both the first launch and single-instance forwarding.

- [ ] **Step 1: Write the failing tests**

Create `app/src/paths.rs` with only:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_root_prefers_the_chosen_location() {
        let p = AppPaths::from_dirs(Path::new("/cfg"), Path::new("/data"), Path::new("/logs"));
        assert_eq!(p.settings_file, Path::new("/cfg/settings.json"));
        let mut h = HistorySettings::default();
        assert_eq!(p.history_root(&h), Path::new("/data/history"));
        h.location = Some(PathBuf::from("/picked"));
        assert_eq!(p.history_root(&h), Path::new("/picked"));
    }
}
```
Create `app/src/cli.rs` with only:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Cli {
        parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn capture_modes() {
        assert_eq!(
            p(&["capture", "region"]),
            Cli::Capture(HotkeyAction::CaptureRegion)
        );
        assert_eq!(
            p(&["capture", "window"]),
            Cli::Capture(HotkeyAction::CaptureWindow)
        );
        assert_eq!(
            p(&["capture", "screen"]),
            Cli::Capture(HotkeyAction::CaptureScreen)
        );
        assert_eq!(
            p(&["capture", "all-screens"]),
            Cli::Capture(HotkeyAction::CaptureAllScreens)
        );
        assert_eq!(
            p(&["capture", "all"]),
            Cli::Capture(HotkeyAction::CaptureAllScreens)
        );
    }

    #[test]
    fn start_help_version_and_errors() {
        assert_eq!(p(&[]), Cli::Start);
        assert_eq!(p(&["-psn_0_12345"]), Cli::Start);
        assert_eq!(p(&["--help"]), Cli::Print(USAGE.into()));
        assert!(matches!(p(&["version"]), Cli::Print(v) if v.starts_with("snapjaw ")));
        assert!(matches!(p(&["capture", "nope"]), Cli::Fail(_)));
        assert!(matches!(p(&["capture"]), Cli::Fail(_)));
        assert!(matches!(p(&["frobnicate"]), Cli::Fail(_)));
        assert!(matches!(p(&["capture", "region", "extra"]), Cli::Fail(_)));
    }
}
```
Add `pub mod cli;` and `pub mod paths;` to `app/src/lib.rs`.

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-app`
Expected: compile errors (`AppPaths`, `parse`, `Cli` not found).

- [ ] **Step 3: Implement**

Top of `paths.rs`:
```rust
//! Where SnapJaw keeps its files.

use snapjaw_core::settings::HistorySettings;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub settings_file: PathBuf,
    /// Used while `HistorySettings.location` is `None`.
    pub default_history_root: PathBuf,
    pub log_dir: PathBuf,
}

impl AppPaths {
    /// From the OS folders Tauri resolves (`app_config_dir`, `app_data_dir`, `app_log_dir`).
    pub fn from_dirs(config_dir: &Path, data_dir: &Path, log_dir: &Path) -> Self {
        Self {
            settings_file: config_dir.join("settings.json"),
            default_history_root: data_dir.join("history"),
            log_dir: log_dir.to_path_buf(),
        }
    }

    /// The folder the user picked, or the private default.
    pub fn history_root(&self, history: &HistorySettings) -> PathBuf {
        history
            .location
            .clone()
            .unwrap_or_else(|| self.default_history_root.clone())
    }
}
```
Top of `cli.rs`:
```rust
//! `snapjaw capture <mode>`: the app binary is also the CLI. A second launch is
//! forwarded to the running app by the single-instance plugin; with no app running,
//! this process starts the app and then runs the command.

use snapjaw_core::hotkeys::HotkeyAction;

pub const USAGE: &str = "\
Usage: snapjaw [command]

Commands:
  capture region        Drag to select an area
  capture window        Click a window
  capture screen        The screen under the cursor
  capture all-screens   Every screen in one image
  help                  Show this help
  version               Show the version

With no command, SnapJaw starts in the tray.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cli {
    /// Start (or keep running) with no command.
    Start,
    Capture(HotkeyAction),
    /// Print this text and exit without starting the app.
    Print(String),
    /// Print this error and the usage, then exit with status 2.
    Fail(String),
}

/// `args` excludes the program name. macOS `-psn_*` launch arguments are ignored.
pub fn parse(args: &[String]) -> Cli {
    let args: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| !a.starts_with("-psn_"))
        .collect();
    match args.as_slice() {
        [] => Cli::Start,
        ["help" | "--help" | "-h"] => Cli::Print(USAGE.to_string()),
        ["version" | "--version" | "-V"] => {
            Cli::Print(format!("snapjaw {}", env!("CARGO_PKG_VERSION")))
        }
        ["capture", mode] => match capture_action(mode) {
            Some(action) => Cli::Capture(action),
            None => Cli::Fail(format!("unknown capture mode: {mode}")),
        },
        ["capture"] => Cli::Fail("capture needs a mode".into()),
        [other, ..] => Cli::Fail(format!("unknown command: {other}")),
    }
}

fn capture_action(mode: &str) -> Option<HotkeyAction> {
    Some(match mode {
        "region" => HotkeyAction::CaptureRegion,
        "window" => HotkeyAction::CaptureWindow,
        "screen" => HotkeyAction::CaptureScreen,
        "all-screens" | "all" => HotkeyAction::CaptureAllScreens,
        _ => return None,
    })
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p snapjaw-app`
Expected: 6 passed (3 logging, 1 paths, 2 cli).

- [ ] **Step 5: Lint and commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add app
git commit -m "feat(app): Add app paths and the snapjaw capture CLI parser

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 11: CI for the app and the UI

**Files:**
- Modify: `.github/workflows/ci.yml`

- [ ] **Step 1: Replace the workflow**

`.github/workflows/ci.yml`:
```yaml
name: CI
on:
  push:
  pull_request:

jobs:
  test:
    strategy:
      fail-fast: false
      matrix:
        os: [macos-latest, windows-latest, ubuntu-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - name: Install Rust
        run: rustup toolchain install stable --profile minimal -c clippy,rustfmt && rustup default stable
      - name: Linux system libraries (xcap + Tauri; confirm on first CI run)
        if: runner.os == 'Linux'
        run: |
          sudo apt-get update
          sudo apt-get install -y pkg-config libclang-dev libxcb1-dev libxcb-randr0-dev \
            libdbus-1-dev libpipewire-0.3-dev libwayland-dev libegl-dev libgbm-dev \
            build-essential curl wget file libssl-dev libxdo-dev \
            libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
      - uses: actions/setup-node@v4
        with:
          node-version: 22
      - name: Install pnpm
        run: npm install -g pnpm@11
      - run: pnpm install --frozen-lockfile
      - run: pnpm check
      - run: pnpm test
      # The Tauri crate embeds ui/dist at compile time, so build the UI first.
      - run: pnpm build
      - run: cargo fmt --all -- --check
      - run: cargo clippy --workspace --all-targets -- -D warnings
      - run: cargo test --workspace
      - name: Build the app binary (no installer)
        run: pnpm tauri build --debug --no-bundle

  msrv:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Install Rust 1.90 (workspace rust-version)
        run: rustup toolchain install 1.90 --profile minimal && rustup default 1.90
      - name: Linux system libraries (same as above)
        run: |
          sudo apt-get update
          sudo apt-get install -y pkg-config libclang-dev libxcb1-dev libxcb-randr0-dev \
            libdbus-1-dev libpipewire-0.3-dev libwayland-dev libegl-dev libgbm-dev \
            build-essential curl wget file libssl-dev libxdo-dev \
            libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
      - uses: actions/setup-node@v4
        with:
          node-version: 22
      - run: npm install -g pnpm@11
      - run: pnpm install --frozen-lockfile
      - run: pnpm build
      - run: cargo build --workspace --all-targets
```
Notes for the controller:
- The Linux packages follow the Tauri 2 prerequisites for Debian/Ubuntu (`libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`) plus the xcap list from 1a. **To be confirmed when CI first runs** (the repo has no remote yet); add any package named in a failure.
- The `msrv` job pins Rust 1.90 (the new workspace `rust-version`).

- [ ] **Step 2: Validate locally**

Run: `pnpm check && pnpm test && pnpm build && cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
Expected: all clean.

- [ ] **Step 3: Commit**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: Build the Tauri app, run vitest and add a Rust 1.90 MSRV job

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```
Pushing to run CI needs the owner's approval; do not push.
