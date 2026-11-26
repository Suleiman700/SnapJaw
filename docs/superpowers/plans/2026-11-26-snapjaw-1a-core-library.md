# SnapJaw 1a — Core Library Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build `snapjaw-core`, a pure-Rust, fully unit-tested library covering geometry, screen grabbing, HiDPI cropping, multi-area composition, PNG/JPG output, filename patterns, hotkey/settings models, and the searchable history store with purge. CI runs on macOS, Windows and Linux.

**Architecture:** A Cargo workspace with one crate, `crates/snapjaw-core`, which has no UI or Tauri dependency. Each concern is one module with a small public API. Tests are inline `#[cfg(test)]` modules, apart from one ignored live-capture test and a manual example binary. Later plans (1b app shell, 1c UI) consume this crate.

**Tech Stack:** Rust 1.89 (edition 2024), `xcap` 0.9.10, `image` 0.25, `rusqlite` 0.43 (bundled SQLite + FTS5), `serde`/`serde_json`, `thiserror` 2, `tracing`, `chrono` 0.4, `tempfile` 3 (dev only). GitHub Actions for CI.

**Spec:** `docs/superpowers/specs/2026-11-26-snapjaw-design.md`

## Global Constraints

- Minimum Rust: `rust-version = "1.89"`, `edition = "2024"`, workspace `resolver = "3"`.
- Only these crates may be added: `xcap`, `image`, `rusqlite`, `serde`, `serde_json`, `thiserror`, `tracing`, `chrono`. `tempfile` is allowed as a dev-dependency only. Anything else needs new owner approval.
- No network access and no telemetry in library code.
- Logs never contain screenshot pixels, OCR text or notes.
- The history directory is created user-only (`0o700` on Unix).
- License: MIT. Copyright holder: "Suleiman".
- Default filename pattern: `SnapJaw {date} {time}`. Date `%Y-%m-%d`, time `%H.%M.%S`; colons are not allowed in Windows filenames.
- Defaults:
  - freeze `true`, pause media `false`, multi-capture `false`
  - gap fill `black`, layout `keep_positions`, stack padding `8`
  - history age `30` days, history size `2048` MB, JPEG quality `90`
- Default hotkeys:
  - Region `Alt+Shift+1`, Window `Alt+Shift+2`, Screen `Alt+Shift+3`, All screens `Alt+Shift+4`, Open history `Alt+Shift+H`
  - All other actions are unbound.
- Allowed per-hotkey delays: `0, 3, 5, 10` seconds.
- Every commit message follows conventional commits and ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Before every commit, run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`. Both must be clean.

## Coordinate model (read before Tasks 2–3 and 9)

- `Rect` is in **desktop coordinates**: the units the OS reports for monitor bounds. These are logical points on macOS and physical pixels on Windows.
- Each `MonitorFrame` stores its bounds plus the real captured pixels. `scale = image.width / bounds.width` (2.0 on Retina, 1.0 on Windows).
- Output images are produced at the **highest scale among the monitors a selection touches**. Parts from lower-density monitors are upscaled with Lanczos3. Areas that touch no monitor (gaps between screens) are filled with `GapFill`.

## File structure

```
Cargo.toml                         # workspace
LICENSE
README.md
.gitignore
.github/workflows/ci.yml
crates/snapjaw-core/
  Cargo.toml
  src/lib.rs                       # module list + re-exports
  src/error.rs                     # Error enum, Result alias
  src/geometry.rs                  # Rect, union_all
  src/frames.rs                    # MonitorFrame, FrozenFrames
  src/compose.rs                   # GapFill, MultiLayout, crop, compose_areas
  src/mode.rs                      # CaptureMode
  src/output.rs                    # ImageFormat, encode, thumbnail
  src/filename.rs                  # expand_pattern, unique_path
  src/hotkeys.rs                   # HotkeyAction, AfterCapture, HotkeyBinding, Accelerator, conflicts
  src/settings.rs                  # Settings + sections, SettingsStore
  src/history/mod.rs               # HistoryStore, CaptureRecord, ListFilter, search
  src/history/purge.rs             # PurgePolicy, purge, clear_all
  src/capture.rs                   # ScreenSource, XcapSource, WindowInfo, window picking
  examples/grab.rs                 # manual smoke test on a real desktop
  tests/live_capture.rs            # #[ignore] test needing a display + permission
```

---

### Task 1: Workspace, geometry, CI

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `LICENSE`, `README.md`, `.github/workflows/ci.yml`
- Create: `crates/snapjaw-core/Cargo.toml`, `crates/snapjaw-core/src/lib.rs`, `crates/snapjaw-core/src/error.rs`, `crates/snapjaw-core/src/geometry.rs`

**Interfaces:**
- Produces:
  - `snapjaw_core::geometry::Rect { x: i32, y: i32, width: u32, height: u32 }`
    - `new`, `from_points(x0,y0,x1,y1)`, `right()`, `bottom()`, `is_empty()`
    - `contains_point(x,y)`, `intersect(&Rect) -> Option<Rect>`, `union(&Rect) -> Rect`
  - `geometry::union_all(&[Rect]) -> Option<Rect>`
  - `snapjaw_core::error::{Error, Result}`, with an `Error::Io` variant.

- [ ] **Step 1: Create the workspace files**

`Cargo.toml`:
```toml
[workspace]
resolver = "3"
members = ["crates/snapjaw-core"]

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.89"
license = "MIT"
```

`.gitignore`:
```
/target
.idea/
.DS_Store
*.png
!docs/**/*.png
```

`LICENSE`: the standard MIT license text, with the line `Copyright (c) 2026 Suleiman`.

`README.md`:
```markdown
# SnapJaw

Free, open-source screenshot tool for macOS, Windows and Linux.

Status: early development. See `docs/superpowers/specs/2026-11-26-snapjaw-design.md`.

## Develop

    cargo test --workspace
    cargo run -p snapjaw-core --example grab -- /tmp/desktop.png

On macOS the example needs Screen Recording permission for your terminal.
```

`crates/snapjaw-core/Cargo.toml`:
```toml
[package]
name = "snapjaw-core"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true

[dependencies]
serde = { version = "1", features = ["derive"] }
thiserror = "2"
```

`crates/snapjaw-core/src/lib.rs`:
```rust
//! SnapJaw core: capture, composition, settings and history. No UI code.

pub mod error;
pub mod geometry;

pub use error::{Error, Result};
```

`crates/snapjaw-core/src/error.rs`:
```rust
/// All errors returned by `snapjaw-core`.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
```

- [ ] **Step 2: Write the failing geometry tests**

Create `crates/snapjaw-core/src/geometry.rs` with only the tests:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_points_normalises_any_drag_direction() {
        assert_eq!(Rect::from_points(30, 40, 10, 5), Rect::new(10, 5, 20, 35));
    }

    #[test]
    fn intersect_overlapping() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(50, -10, 100, 30);
        assert_eq!(a.intersect(&b), Some(Rect::new(50, 0, 50, 20)));
    }

    #[test]
    fn intersect_touching_edges_is_none() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(100, 0, 50, 50);
        assert_eq!(a.intersect(&b), None);
    }

    #[test]
    fn union_covers_both_including_negative_coords() {
        let a = Rect::new(-1920, 0, 1920, 1080);
        let b = Rect::new(0, 0, 2560, 1440);
        assert_eq!(a.union(&b), Rect::new(-1920, 0, 4480, 1440));
    }

    #[test]
    fn union_all_empty_is_none() {
        assert_eq!(union_all(&[]), None);
        assert_eq!(
            union_all(&[Rect::new(0, 0, 1, 1), Rect::new(5, 5, 1, 1)]),
            Some(Rect::new(0, 0, 6, 6))
        );
    }

    #[test]
    fn contains_point_is_half_open() {
        let r = Rect::new(0, 0, 10, 10);
        assert!(r.contains_point(0, 0));
        assert!(r.contains_point(9, 9));
        assert!(!r.contains_point(10, 5));
    }

    #[test]
    fn empty_rect() {
        assert!(Rect::new(0, 0, 0, 5).is_empty());
        assert!(!Rect::new(0, 0, 1, 1).is_empty());
    }
}
```
Add `pub mod geometry;` to `lib.rs` (already listed above).

- [ ] **Step 3: Run the tests and confirm they fail**

Run: `cargo test -p snapjaw-core geometry`
Expected: compile error `cannot find type Rect`.

- [ ] **Step 4: Implement `Rect`**

Insert above the tests module in `geometry.rs`:
```rust
use serde::{Deserialize, Serialize};

/// Axis-aligned rectangle in desktop coordinates (see the plan's coordinate model).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self { x, y, width, height }
    }

    /// Normalised rectangle spanning two drag points, in any direction.
    pub fn from_points(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self::new(x0.min(x1), y0.min(y1), x0.abs_diff(x1), y0.abs_diff(y1))
    }

    pub fn right(&self) -> i32 {
        self.x + self.width as i32
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.height as i32
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub fn contains_point(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }

    pub fn intersect(&self, other: &Rect) -> Option<Rect> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let r = self.right().min(other.right());
        let b = self.bottom().min(other.bottom());
        (r > x && b > y).then(|| Rect::new(x, y, (r - x) as u32, (b - y) as u32))
    }

    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let r = self.right().max(other.right());
        let b = self.bottom().max(other.bottom());
        Rect::new(x, y, (r - x) as u32, (b - y) as u32)
    }
}

/// Bounding box of all rectangles, or `None` for an empty slice.
pub fn union_all(rects: &[Rect]) -> Option<Rect> {
    let (first, rest) = rects.split_first()?;
    Some(rest.iter().fold(*first, |acc, r| acc.union(r)))
}
```

- [ ] **Step 5: Run the tests and confirm they pass**

Run: `cargo test -p snapjaw-core geometry`
Expected: 7 passed.

- [ ] **Step 6: Add CI**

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
      - name: Linux system libraries (xcap)
        if: runner.os == 'Linux'
        run: |
          sudo apt-get update
          sudo apt-get install -y pkg-config libclang-dev libxcb1-dev libxcb-randr0-dev \
            libdbus-1-dev libpipewire-0.3-dev libwayland-dev libegl-dev libgbm-dev
      - run: cargo fmt --all -- --check
      - run: cargo clippy --workspace --all-targets -- -D warnings
      - run: cargo test --workspace
```
(Only `actions/checkout`, GitHub's official action, is used. Rust is installed with plain `rustup`.)

- [ ] **Step 7: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add Cargo.toml .gitignore LICENSE README.md .github crates
git commit -m "feat(core): Add workspace, geometry primitives and CI

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```
`Cargo.lock` is committed too (`git add Cargo.lock`), because this workspace will ship an app.

---

### Task 2: Frozen frames and HiDPI crop

**Files:**
- Modify: `crates/snapjaw-core/Cargo.toml` (add `image`)
- Modify: `crates/snapjaw-core/src/error.rs`, `crates/snapjaw-core/src/lib.rs`
- Create: `crates/snapjaw-core/src/frames.rs`, `crates/snapjaw-core/src/compose.rs`

**Interfaces:**
- Consumes: `Rect`, `union_all` (Task 1).
- Produces:
  - `frames::MonitorFrame { monitor_id: u32, bounds: Rect, image: image::RgbaImage }` with `scale() -> f64`
  - `frames::FrozenFrames { frames: Vec<MonitorFrame> }` with `desktop_bounds() -> Option<Rect>`, `monitor_at(x,y) -> Option<&MonitorFrame>`, `max_scale_for(&Rect) -> Option<f64>`
  - `compose::GapFill { Black (default), Transparent, White }` (serde `snake_case`) with `rgba() -> image::Rgba<u8>`
  - `compose::crop(&FrozenFrames, Rect, GapFill) -> Result<RgbaImage>`
  - `pub(crate) compose::crop_at(&FrozenFrames, Rect, GapFill, scale: f64) -> RgbaImage`, plus `pub(crate) to_px(u32, f64) -> u32` and `offset_px(i32, f64) -> u32`
  - New `Error` variants `EmptySelection`, `OutsideScreens`, `Image(image::ImageError)`

- [ ] **Step 1: Add the dependency and error variants**

In `crates/snapjaw-core/Cargo.toml` `[dependencies]`:
```toml
image = { version = "0.25", default-features = false, features = ["png", "jpeg"] }
```
This must stay on 0.25, the version `xcap` 0.9 uses, so `RgbaImage` is the same type in both crates.

In `error.rs`, add the variants:
```rust
    #[error("selection is empty")]
    EmptySelection,
    #[error("selection does not overlap any screen")]
    OutsideScreens,
    #[error("image error: {0}")]
    Image(#[from] image::ImageError),
```
In `lib.rs`, add `pub mod frames;` and `pub mod compose;`.

- [ ] **Step 2: Write the failing tests**

`crates/snapjaw-core/src/frames.rs` (tests only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn frame(id: u32, bounds: Rect, img_w: u32, img_h: u32) -> MonitorFrame {
        MonitorFrame { monitor_id: id, bounds, image: RgbaImage::from_pixel(img_w, img_h, Rgba([1, 2, 3, 255])) }
    }

    #[test]
    fn scale_is_pixels_per_desktop_unit() {
        assert_eq!(frame(1, Rect::new(0, 0, 100, 50), 200, 100).scale(), 2.0);
    }

    #[test]
    fn desktop_bounds_and_lookup() {
        let frames = FrozenFrames {
            frames: vec![frame(1, Rect::new(0, 0, 100, 100), 100, 100), frame(2, Rect::new(-50, 0, 50, 50), 100, 100)],
        };
        assert_eq!(frames.desktop_bounds(), Some(Rect::new(-50, 0, 150, 100)));
        assert_eq!(frames.monitor_at(-10, 10).map(|f| f.monitor_id), Some(2));
        assert!(frames.monitor_at(500, 500).is_none());
    }

    #[test]
    fn max_scale_only_counts_overlapping_monitors() {
        let frames = FrozenFrames {
            frames: vec![frame(1, Rect::new(0, 0, 100, 100), 100, 100), frame(2, Rect::new(100, 0, 100, 100), 200, 200)],
        };
        assert_eq!(frames.max_scale_for(&Rect::new(10, 10, 10, 10)), Some(1.0));
        assert_eq!(frames.max_scale_for(&Rect::new(90, 10, 20, 10)), Some(2.0));
        assert_eq!(frames.max_scale_for(&Rect::new(900, 900, 5, 5)), None);
    }
}
```

`crates/snapjaw-core/src/compose.rs` (tests only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::frames::MonitorFrame;
    use image::{Rgba, RgbaImage};

    const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
    const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);

    fn mon(id: u32, bounds: Rect, scale: u32, color: Rgba<u8>) -> MonitorFrame {
        MonitorFrame { monitor_id: id, bounds, image: RgbaImage::from_pixel(bounds.width * scale, bounds.height * scale, color) }
    }

    fn close(a: Rgba<u8>, b: Rgba<u8>) -> bool {
        a.0.iter().zip(b.0.iter()).all(|(x, y)| x.abs_diff(*y) <= 2)
    }

    #[test]
    fn crop_single_monitor_exact_pixels() {
        let mut m = mon(1, Rect::new(0, 0, 100, 100), 1, BLUE);
        m.image.put_pixel(10, 20, RED);
        let frames = FrozenFrames { frames: vec![m] };
        let out = crop(&frames, Rect::new(10, 20, 5, 5), GapFill::Black).unwrap();
        assert_eq!(out.dimensions(), (5, 5));
        assert_eq!(*out.get_pixel(0, 0), RED);
        assert_eq!(*out.get_pixel(1, 1), BLUE);
    }

    #[test]
    fn crop_hidpi_keeps_native_resolution() {
        let frames = FrozenFrames { frames: vec![mon(1, Rect::new(0, 0, 100, 50), 2, BLUE)] };
        let out = crop(&frames, Rect::new(10, 10, 20, 10), GapFill::Black).unwrap();
        assert_eq!(out.dimensions(), (40, 20));
    }

    #[test]
    fn crop_across_mixed_dpi_monitors_uses_highest_scale() {
        let frames = FrozenFrames {
            frames: vec![mon(1, Rect::new(0, 0, 100, 100), 1, RED), mon(2, Rect::new(100, 0, 100, 100), 2, BLUE)],
        };
        let out = crop(&frames, Rect::new(90, 0, 20, 10), GapFill::Black).unwrap();
        assert_eq!(out.dimensions(), (40, 20));
        assert!(close(*out.get_pixel(5, 5), RED));
        assert!(close(*out.get_pixel(30, 5), BLUE));
    }

    #[test]
    fn crop_fills_gaps_between_monitors() {
        let frames = FrozenFrames {
            frames: vec![mon(1, Rect::new(0, 0, 100, 100), 1, RED), mon(2, Rect::new(200, 0, 100, 100), 1, BLUE)],
        };
        let out = crop(&frames, Rect::new(50, 0, 200, 10), GapFill::Transparent).unwrap();
        assert_eq!(out.dimensions(), (200, 10));
        assert_eq!(*out.get_pixel(10, 5), RED);
        assert_eq!(out.get_pixel(100, 5).0[3], 0);
        assert_eq!(*out.get_pixel(190, 5), BLUE);
    }

    #[test]
    fn crop_rejects_empty_and_offscreen() {
        let frames = FrozenFrames { frames: vec![mon(1, Rect::new(0, 0, 10, 10), 1, RED)] };
        assert!(matches!(crop(&frames, Rect::new(0, 0, 0, 5), GapFill::Black), Err(Error::EmptySelection)));
        assert!(matches!(crop(&frames, Rect::new(50, 50, 5, 5), GapFill::Black), Err(Error::OutsideScreens)));
    }

    #[test]
    fn gap_fill_colors() {
        assert_eq!(GapFill::Black.rgba(), Rgba([0, 0, 0, 255]));
        assert_eq!(GapFill::Transparent.rgba().0[3], 0);
        assert_eq!(GapFill::White.rgba(), Rgba([255, 255, 255, 255]));
        assert_eq!(serde_json::to_string(&GapFill::Transparent).unwrap(), "\"transparent\"");
    }
}
```
The last test uses `serde_json`, so add a dev-dependency to `crates/snapjaw-core/Cargo.toml`:
```toml
[dev-dependencies]
serde_json = "1"
```

- [ ] **Step 3: Run the tests and confirm they fail**

Run: `cargo test -p snapjaw-core frames compose`
Expected: compile errors `cannot find type MonitorFrame` / `cannot find function crop`.

- [ ] **Step 4: Implement `frames.rs`**

Insert above the tests module:
```rust
use crate::geometry::{Rect, union_all};
use image::RgbaImage;

/// One monitor's pixels, frozen at capture time.
#[derive(Debug, Clone)]
pub struct MonitorFrame {
    pub monitor_id: u32,
    /// Monitor bounds in desktop coordinates.
    pub bounds: Rect,
    /// Full-resolution pixels; larger than `bounds` on HiDPI screens.
    pub image: RgbaImage,
}

impl MonitorFrame {
    /// Image pixels per desktop unit (2.0 on a typical Retina display).
    pub fn scale(&self) -> f64 {
        f64::from(self.image.width()) / f64::from(self.bounds.width)
    }
}

/// Every monitor, frozen at the same moment.
#[derive(Debug, Clone, Default)]
pub struct FrozenFrames {
    pub frames: Vec<MonitorFrame>,
}

impl FrozenFrames {
    pub fn desktop_bounds(&self) -> Option<Rect> {
        let rects: Vec<Rect> = self.frames.iter().map(|f| f.bounds).collect();
        union_all(&rects)
    }

    pub fn monitor_at(&self, x: i32, y: i32) -> Option<&MonitorFrame> {
        self.frames.iter().find(|f| f.bounds.contains_point(x, y))
    }

    /// Highest pixel density among monitors overlapping `area`.
    pub fn max_scale_for(&self, area: &Rect) -> Option<f64> {
        self.frames
            .iter()
            .filter(|f| f.bounds.intersect(area).is_some())
            .map(MonitorFrame::scale)
            .reduce(f64::max)
    }
}
```

- [ ] **Step 5: Implement crop in `compose.rs`**

Insert above the tests module:
```rust
use crate::error::{Error, Result};
use crate::frames::FrozenFrames;
use crate::geometry::Rect;
use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

/// What fills output pixels that no monitor covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapFill {
    #[default]
    Black,
    Transparent,
    White,
}

impl GapFill {
    pub fn rgba(self) -> Rgba<u8> {
        match self {
            GapFill::Black => Rgba([0, 0, 0, 255]),
            GapFill::Transparent => Rgba([0, 0, 0, 0]),
            GapFill::White => Rgba([255, 255, 255, 255]),
        }
    }
}

/// Crop `area` (desktop coordinates) out of the frozen frames at the highest
/// pixel density of the monitors it touches.
pub fn crop(frames: &FrozenFrames, area: Rect, fill: GapFill) -> Result<RgbaImage> {
    if area.is_empty() {
        return Err(Error::EmptySelection);
    }
    let scale = frames.max_scale_for(&area).ok_or(Error::OutsideScreens)?;
    Ok(crop_at(frames, area, fill, scale))
}

/// Crop `area` at an explicit output `scale`. `area` must be non-empty.
pub(crate) fn crop_at(frames: &FrozenFrames, area: Rect, fill: GapFill, scale: f64) -> RgbaImage {
    let mut out = RgbaImage::from_pixel(to_px(area.width, scale), to_px(area.height, scale), fill.rgba());
    for frame in &frames.frames {
        let Some(part) = frame.bounds.intersect(&area) else { continue };
        let (iw, ih) = frame.image.dimensions();
        if iw == 0 || ih == 0 {
            continue;
        }
        let fs = frame.scale();
        let sx = offset_px(part.x - frame.bounds.x, fs).min(iw - 1);
        let sy = offset_px(part.y - frame.bounds.y, fs).min(ih - 1);
        let sw = to_px(part.width, fs).min(iw - sx);
        let sh = to_px(part.height, fs).min(ih - sy);
        let src = imageops::crop_imm(&frame.image, sx, sy, sw, sh).to_image();
        let (dw, dh) = (to_px(part.width, scale), to_px(part.height, scale));
        let piece = if (sw, sh) == (dw, dh) { src } else { imageops::resize(&src, dw, dh, FilterType::Lanczos3) };
        let dx = offset_px(part.x - area.x, scale);
        let dy = offset_px(part.y - area.y, scale);
        imageops::replace(&mut out, &piece, i64::from(dx), i64::from(dy));
    }
    out
}

/// Desktop length → pixel length at `scale` (at least 1 px).
pub(crate) fn to_px(len: u32, scale: f64) -> u32 {
    (f64::from(len) * scale).round().max(1.0) as u32
}

/// Non-negative desktop offset → pixel offset at `scale`.
pub(crate) fn offset_px(offset: i32, scale: f64) -> u32 {
    (f64::from(offset) * scale).round().max(0.0) as u32
}
```

- [ ] **Step 6: Run the tests and confirm they pass**

Run: `cargo test -p snapjaw-core`
Expected: all geometry, frames and compose tests pass (16 total).

- [ ] **Step 7: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add -A crates Cargo.lock
git commit -m "feat(core): Add frozen frames and HiDPI-aware crop

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: Multi-area composition

**Files:**
- Modify: `crates/snapjaw-core/src/compose.rs`

**Interfaces:**
- Consumes: `crop_at`, `to_px`, `offset_px`, `GapFill` (Task 2); `union_all` (Task 1).
- Produces:
  - `compose::MultiLayout { KeepPositions (default), StackVertical, StackGrid }` (serde `snake_case`)
  - `compose::compose_areas(frames: &FrozenFrames, areas: &[Rect], layout: MultiLayout, fill: GapFill, padding: u32) -> Result<RgbaImage>`
- Notes:
  - `padding` is in output pixels and only applies to the stack layouts.
  - Empty rects in `areas` are ignored.
  - If every rect is empty → `EmptySelection`. If none touch a screen → `OutsideScreens`.

- [ ] **Step 1: Write the failing tests**

Append inside the existing `mod tests` in `compose.rs`:
```rust
    fn single_red_screen() -> FrozenFrames {
        FrozenFrames { frames: vec![mon(1, Rect::new(0, 0, 100, 100), 1, RED)] }
    }

    #[test]
    fn keep_positions_preserves_layout_and_fills_gaps() {
        let frames = single_red_screen();
        let areas = [Rect::new(0, 0, 10, 10), Rect::new(30, 0, 10, 10)];
        let out = compose_areas(&frames, &areas, MultiLayout::KeepPositions, GapFill::White, 0).unwrap();
        assert_eq!(out.dimensions(), (40, 10));
        assert_eq!(*out.get_pixel(5, 5), RED);
        assert_eq!(*out.get_pixel(15, 5), GapFill::White.rgba());
        assert_eq!(*out.get_pixel(35, 5), RED);
    }

    #[test]
    fn stack_vertical_sizes_and_padding() {
        let frames = single_red_screen();
        let areas = [Rect::new(0, 0, 10, 10), Rect::new(20, 20, 20, 5)];
        let out = compose_areas(&frames, &areas, MultiLayout::StackVertical, GapFill::Black, 4).unwrap();
        assert_eq!(out.dimensions(), (20, 19));
        assert_eq!(*out.get_pixel(15, 5), GapFill::Black.rgba());
        assert_eq!(*out.get_pixel(0, 12), GapFill::Black.rgba());
        assert_eq!(*out.get_pixel(0, 14), RED);
    }

    #[test]
    fn stack_grid_uses_square_ish_columns() {
        let frames = single_red_screen();
        let areas = [Rect::new(0, 0, 10, 10), Rect::new(20, 0, 10, 10), Rect::new(40, 0, 10, 10)];
        let out = compose_areas(&frames, &areas, MultiLayout::StackGrid, GapFill::Black, 2).unwrap();
        assert_eq!(out.dimensions(), (22, 22));
        assert_eq!(*out.get_pixel(15, 15), GapFill::Black.rgba());
    }

    #[test]
    fn single_area_matches_crop() {
        let frames = single_red_screen();
        let area = Rect::new(5, 5, 20, 10);
        let a = compose_areas(&frames, &[area], MultiLayout::KeepPositions, GapFill::Black, 0).unwrap();
        let b = crop(&frames, area, GapFill::Black).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn compose_rejects_empty_and_offscreen() {
        let frames = single_red_screen();
        assert!(matches!(
            compose_areas(&frames, &[Rect::new(0, 0, 0, 0)], MultiLayout::KeepPositions, GapFill::Black, 0),
            Err(Error::EmptySelection)
        ));
        assert!(matches!(
            compose_areas(&frames, &[Rect::new(500, 500, 5, 5)], MultiLayout::StackVertical, GapFill::Black, 0),
            Err(Error::OutsideScreens)
        ));
    }
```

- [ ] **Step 2: Run the tests and confirm they fail**

Run: `cargo test -p snapjaw-core compose`
Expected: compile error `cannot find function compose_areas` / type `MultiLayout`.

- [ ] **Step 3: Implement**

Add to `compose.rs` above the tests module. Extend the geometry import to `use crate::geometry::{Rect, union_all};`.
```rust
/// How several selected areas are combined into one image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MultiLayout {
    /// Keep the areas' real relative positions; gaps get `GapFill`.
    #[default]
    KeepPositions,
    /// One column, top to bottom, in selection order.
    StackVertical,
    /// Row-major grid with ceil(sqrt(n)) columns.
    StackGrid,
}

/// Compose several areas into one image at a single, highest-needed scale.
pub fn compose_areas(
    frames: &FrozenFrames,
    areas: &[Rect],
    layout: MultiLayout,
    fill: GapFill,
    padding: u32,
) -> Result<RgbaImage> {
    let areas: Vec<Rect> = areas.iter().copied().filter(|a| !a.is_empty()).collect();
    if areas.is_empty() {
        return Err(Error::EmptySelection);
    }
    let scale = areas
        .iter()
        .filter_map(|a| frames.max_scale_for(a))
        .reduce(f64::max)
        .ok_or(Error::OutsideScreens)?;
    Ok(match layout {
        MultiLayout::KeepPositions => keep_positions(frames, &areas, fill, scale),
        MultiLayout::StackVertical => stack(&crop_each(frames, &areas, fill, scale), 1, fill, padding),
        MultiLayout::StackGrid => {
            let cols = (areas.len() as f64).sqrt().ceil() as usize;
            stack(&crop_each(frames, &areas, fill, scale), cols, fill, padding)
        }
    })
}

fn crop_each(frames: &FrozenFrames, areas: &[Rect], fill: GapFill, scale: f64) -> Vec<RgbaImage> {
    areas.iter().map(|a| crop_at(frames, *a, fill, scale)).collect()
}

fn keep_positions(frames: &FrozenFrames, areas: &[Rect], fill: GapFill, scale: f64) -> RgbaImage {
    let bbox = union_all(areas).expect("areas is non-empty");
    let mut out = RgbaImage::from_pixel(to_px(bbox.width, scale), to_px(bbox.height, scale), fill.rgba());
    for area in areas {
        let piece = crop_at(frames, *area, fill, scale);
        let dx = offset_px(area.x - bbox.x, scale);
        let dy = offset_px(area.y - bbox.y, scale);
        imageops::replace(&mut out, &piece, i64::from(dx), i64::from(dy));
    }
    out
}

/// Lay pieces out row-major in `cols` columns; each cell is top-left aligned.
fn stack(pieces: &[RgbaImage], cols: usize, fill: GapFill, padding: u32) -> RgbaImage {
    let rows = pieces.len().div_ceil(cols);
    let mut col_w = vec![0u32; cols];
    let mut row_h = vec![0u32; rows];
    for (i, p) in pieces.iter().enumerate() {
        col_w[i % cols] = col_w[i % cols].max(p.width());
        row_h[i / cols] = row_h[i / cols].max(p.height());
    }
    let width = col_w.iter().sum::<u32>() + padding * (cols as u32 - 1);
    let height = row_h.iter().sum::<u32>() + padding * (rows as u32 - 1);
    let mut out = RgbaImage::from_pixel(width, height, fill.rgba());
    for (i, p) in pieces.iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        let x = col_w[..c].iter().sum::<u32>() + padding * c as u32;
        let y = row_h[..r].iter().sum::<u32>() + padding * r as u32;
        imageops::replace(&mut out, p, i64::from(x), i64::from(y));
    }
    out
}
```

- [ ] **Step 4: Run the tests and confirm they pass**

Run: `cargo test -p snapjaw-core compose`
Expected: all compose tests pass (11).

- [ ] **Step 5: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates
git commit -m "feat(core): Add multi-area composition with keep-positions and stack layouts

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Capture mode, image output, filenames

**Files:**
- Modify: `crates/snapjaw-core/Cargo.toml` (add `chrono`, dev-dep `tempfile`), `src/lib.rs`
- Create: `crates/snapjaw-core/src/mode.rs`, `src/output.rs`, `src/filename.rs`

**Interfaces:**
- Produces:
  - `mode::CaptureMode { Region, Window, Screen, AllScreens, Multi, Scrolling }` (serde `snake_case`), with `ALL: [CaptureMode; 6]`, `as_str() -> &'static str` (equal to the serde name) and `parse(&str) -> Option<CaptureMode>`
  - `output::ImageFormat { Png (default), Jpeg }` (serde `lowercase`) with `extension() -> &'static str` (`"png"`/`"jpg"`)
  - `output::encode(&RgbaImage, ImageFormat, jpeg_quality: u8) -> Result<Vec<u8>>`. JPEG output is flattened onto white.
  - `output::thumbnail(&RgbaImage, max_side: u32) -> RgbaImage`. Never upscales.
  - `filename::DEFAULT_PATTERN: &str = "SnapJaw {date} {time}"`
  - `filename::expand_pattern(pattern: &str, at: chrono::NaiveDateTime, mode: CaptureMode, n: u32) -> String`
  - `filename::unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf`

- [ ] **Step 1: Dependencies and module registration**

`crates/snapjaw-core/Cargo.toml`:
```toml
# [dependencies]
chrono = { version = "0.4.45", default-features = false, features = ["clock", "std"] }

# [dev-dependencies]
tempfile = "3"
```
In `lib.rs`, add `pub mod mode;`, `pub mod output;` and `pub mod filename;`.

- [ ] **Step 2: Write the failing tests**

`src/mode.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_str_round_trips_and_matches_serde() {
        for m in CaptureMode::ALL {
            assert_eq!(CaptureMode::parse(m.as_str()), Some(m));
            assert_eq!(serde_json::to_string(&m).unwrap(), format!("\"{}\"", m.as_str()));
        }
        assert_eq!(CaptureMode::parse("nope"), None);
    }
}
```

`src/output.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn png_round_trip_is_lossless() {
        let mut img = RgbaImage::from_pixel(3, 2, Rgba([10, 20, 30, 255]));
        img.put_pixel(1, 1, Rgba([0, 0, 0, 0]));
        let bytes = encode(&img, ImageFormat::Png, 90).unwrap();
        let back = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!(back, img);
    }

    #[test]
    fn jpeg_flattens_transparency_onto_white() {
        let img = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 0]));
        let bytes = encode(&img, ImageFormat::Jpeg, 90).unwrap();
        let back = image::load_from_memory(&bytes).unwrap().to_rgb8();
        assert_eq!(back.dimensions(), (8, 8));
        assert!(back.get_pixel(4, 4).0.iter().all(|c| *c >= 250));
    }

    #[test]
    fn thumbnail_keeps_aspect_and_never_upscales() {
        let big = RgbaImage::new(400, 200);
        assert_eq!(thumbnail(&big, 100).dimensions(), (100, 50));
        let small = RgbaImage::new(40, 20);
        assert_eq!(thumbnail(&small, 100).dimensions(), (40, 20));
    }

    #[test]
    fn extensions() {
        assert_eq!(ImageFormat::Png.extension(), "png");
        assert_eq!(ImageFormat::Jpeg.extension(), "jpg");
    }
}
```

`src/filename.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, 26).unwrap().and_hms_opt(14, 5, 9).unwrap()
    }

    #[test]
    fn default_pattern() {
        assert_eq!(expand_pattern(DEFAULT_PATTERN, at(), CaptureMode::Region, 1), "SnapJaw 2026-11-26 14.05.09");
    }

    #[test]
    fn mode_and_counter_tokens() {
        assert_eq!(expand_pattern("{mode}-{n}", at(), CaptureMode::AllScreens, 7), "all_screens-7");
    }

    #[test]
    fn illegal_characters_are_replaced() {
        assert_eq!(expand_pattern("a/b:c*d?\"e<f>g|h\\i", at(), CaptureMode::Region, 1), "a-b-c-d--e-f-g-h-i");
    }

    #[test]
    fn blank_result_falls_back() {
        assert_eq!(expand_pattern("  .. ", at(), CaptureMode::Region, 1), "SnapJaw");
        assert_eq!(expand_pattern("shot. ", at(), CaptureMode::Region, 1), "shot");
    }

    #[test]
    fn unique_path_adds_counter() {
        let dir = tempfile::tempdir().unwrap();
        let first = unique_path(dir.path(), "shot", "png");
        assert_eq!(first, dir.path().join("shot.png"));
        std::fs::write(&first, b"x").unwrap();
        assert_eq!(unique_path(dir.path(), "shot", "png"), dir.path().join("shot (2).png"));
    }
}
```

- [ ] **Step 3: Run the tests and confirm they fail**

Run: `cargo test -p snapjaw-core mode output filename`
Expected: compile errors for the missing items.

- [ ] **Step 4: Implement `mode.rs`**

```rust
use serde::{Deserialize, Serialize};

/// How a capture was taken. Stored in history and usable in filenames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureMode {
    Region,
    Window,
    Screen,
    AllScreens,
    Multi,
    Scrolling,
}

impl CaptureMode {
    pub const ALL: [CaptureMode; 6] = [
        CaptureMode::Region,
        CaptureMode::Window,
        CaptureMode::Screen,
        CaptureMode::AllScreens,
        CaptureMode::Multi,
        CaptureMode::Scrolling,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            CaptureMode::Region => "region",
            CaptureMode::Window => "window",
            CaptureMode::Screen => "screen",
            CaptureMode::AllScreens => "all_screens",
            CaptureMode::Multi => "multi",
            CaptureMode::Scrolling => "scrolling",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.as_str() == s)
    }
}
```

- [ ] **Step 5: Implement `output.rs`**

```rust
use crate::error::Result;
use image::codecs::{jpeg::JpegEncoder, png::PngEncoder};
use image::{ExtendedColorType, ImageEncoder, Rgb, RgbImage, RgbaImage, imageops};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    #[default]
    Png,
    Jpeg,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
        }
    }
}

/// Encode an image for saving or the clipboard. JPEG has no alpha, so
/// transparent pixels are composited onto white first.
pub fn encode(img: &RgbaImage, format: ImageFormat, jpeg_quality: u8) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    match format {
        ImageFormat::Png => {
            PngEncoder::new(&mut buf).write_image(img.as_raw(), img.width(), img.height(), ExtendedColorType::Rgba8)?;
        }
        ImageFormat::Jpeg => {
            let rgb = flatten_on_white(img);
            JpegEncoder::new_with_quality(&mut buf, jpeg_quality.clamp(1, 100)).write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                ExtendedColorType::Rgb8,
            )?;
        }
    }
    Ok(buf)
}

fn flatten_on_white(img: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0;
        let a = u32::from(a);
        let blend = |c: u8| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
        Rgb([blend(r), blend(g), blend(b)])
    })
}

/// Shrink so the longest side is at most `max_side`; never upscale.
pub fn thumbnail(img: &RgbaImage, max_side: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let longest = w.max(h);
    if longest <= max_side {
        return img.clone();
    }
    let ratio = f64::from(max_side) / f64::from(longest);
    let tw = ((f64::from(w) * ratio).round() as u32).max(1);
    let th = ((f64::from(h) * ratio).round() as u32).max(1);
    imageops::thumbnail(img, tw, th)
}
```

- [ ] **Step 6: Implement `filename.rs`**

```rust
use crate::mode::CaptureMode;
use chrono::NaiveDateTime;
use std::path::{Path, PathBuf};

pub const DEFAULT_PATTERN: &str = "SnapJaw {date} {time}";
const FALLBACK: &str = "SnapJaw";
const ILLEGAL: &str = "/\\:*?\"<>|";

/// Expand `{date}`, `{time}`, `{mode}` and `{n}`, then make the result a safe
/// filename stem on every OS.
pub fn expand_pattern(pattern: &str, at: NaiveDateTime, mode: CaptureMode, n: u32) -> String {
    let raw = pattern
        .replace("{date}", &at.format("%Y-%m-%d").to_string())
        .replace("{time}", &at.format("%H.%M.%S").to_string())
        .replace("{mode}", mode.as_str())
        .replace("{n}", &n.to_string());
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() || ILLEGAL.contains(c) { '-' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']);
    if trimmed.is_empty() { FALLBACK.to_string() } else { trimmed.to_string() }
}

/// `dir/stem.ext`, or `dir/stem (N).ext` with the first free N ≥ 2.
pub fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2u32..)
        .map(|i| dir.join(format!("{stem} ({i}).{ext}")))
        .find(|p| !p.exists())
        .expect("unbounded range always finds a free name")
}
```

- [ ] **Step 7: Run the tests and confirm they pass**

Run: `cargo test -p snapjaw-core`
Expected: all tests pass.

- [ ] **Step 8: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add -A crates Cargo.lock
git commit -m "feat(core): Add capture modes, PNG/JPG encoding, thumbnails and filename patterns

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Hotkey model and conflict detection

**Files:**
- Modify: `crates/snapjaw-core/src/error.rs`, `src/lib.rs`
- Create: `crates/snapjaw-core/src/hotkeys.rs`

**Interfaces:**
- Produces:
  - `hotkeys::HotkeyAction`: `CaptureRegion, CaptureWindow, CaptureScreen, CaptureAllScreens, ScrollingCapture, Ocr, ColorPicker, Ruler, PinLast, OpenLast, OpenHistory` (serde `snake_case`, derives `Ord` in this order). Has `ALL: [HotkeyAction; 11]` and `is_capture() -> bool`.
  - `hotkeys::AfterCapture { OpenEditor (default), Instant, CopyWithPreview, Pin }` (serde `snake_case`)
  - `hotkeys::HotkeyBinding { action, accelerator: Option<String>, delay_secs: u8, freeze: Option<bool>, after_capture: Option<AfterCapture> }`, with `new(action, Option<&str>)`
  - `hotkeys::ALLOWED_DELAYS: [u8; 4] = [0, 3, 5, 10]`
  - `hotkeys::default_bindings() -> Vec<HotkeyBinding>`: one per action, in `ALL` order.
  - `hotkeys::Modifier { CmdOrCtrl, Ctrl, Alt, Shift, Super }`
  - `hotkeys::Platform { MacOs, Other }`, with `current()`
  - `hotkeys::Accelerator { modifiers: BTreeSet<Modifier>, key: String }`, with `parse(&str) -> Result<Accelerator>` and `to_canonical() -> String`. The canonical form is a Tauri accelerator string such as `"CmdOrCtrl+Shift+A"`.
  - `hotkeys::Conflict { first: HotkeyAction, second: HotkeyAction, accelerator: String }`
  - `hotkeys::find_conflicts(&[HotkeyBinding], Platform) -> Vec<Conflict>`
  - New `Error::InvalidAccelerator(String, &'static str)`

- [ ] **Step 1: Error variant and module registration**

In `error.rs`:
```rust
    #[error("invalid hotkey `{0}`: {1}")]
    InvalidAccelerator(String, &'static str),
```
In `lib.rs`, add `pub mod hotkeys;`.

- [ ] **Step 2: Write the failing tests**

`src/hotkeys.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn why(input: &str) -> &'static str {
        match Accelerator::parse(input) {
            Err(Error::InvalidAccelerator(_, why)) => why,
            other => panic!("expected InvalidAccelerator for {input:?}, got {other:?}"),
        }
    }

    #[test]
    fn parse_is_case_and_order_insensitive() {
        let a = Accelerator::parse("cmdorctrl+shift+a").unwrap();
        assert_eq!(a.to_canonical(), "CmdOrCtrl+Shift+A");
        assert_eq!(Accelerator::parse("Shift+Alt+1").unwrap(), Accelerator::parse("Alt+Shift+1").unwrap());
        assert_eq!(Accelerator::parse("ctrl+pageup").unwrap().to_canonical(), "Ctrl+PageUp");
        assert_eq!(Accelerator::parse("Option+Command+K").unwrap().to_canonical(), "Alt+Super+K");
    }

    #[test]
    fn function_keys_may_stand_alone() {
        assert_eq!(Accelerator::parse("f5").unwrap().to_canonical(), "F5");
        assert_eq!(why("F"), "needs a modifier");
        assert_eq!(why("F25"), "needs a modifier");
    }

    #[test]
    fn invalid_inputs_explain_why() {
        assert_eq!(why(""), "empty");
        assert_eq!(why("A"), "needs a modifier");
        assert_eq!(why("Ctrl+Shift"), "missing key");
        assert_eq!(why("Ctrl+A+B"), "more than one key");
        assert_eq!(why("Ctrl++A"), "empty part");
        assert_eq!(why("Ctrl+Ctrl+A"), "repeated modifier");
        assert_eq!(why("Ctrl+Foo"), "unknown key");
    }

    #[test]
    fn cmd_or_ctrl_resolves_per_platform() {
        let b = vec![
            HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("CmdOrCtrl+1")),
            HotkeyBinding::new(HotkeyAction::CaptureWindow, Some("Super+1")),
            HotkeyBinding::new(HotkeyAction::CaptureScreen, Some("Ctrl+1")),
        ];
        let mac = find_conflicts(&b, Platform::MacOs);
        assert_eq!(mac.len(), 1);
        assert_eq!((mac[0].first, mac[0].second), (HotkeyAction::CaptureRegion, HotkeyAction::CaptureWindow));
        let other = find_conflicts(&b, Platform::Other);
        assert_eq!(other.len(), 1);
        assert_eq!((other[0].first, other[0].second), (HotkeyAction::CaptureRegion, HotkeyAction::CaptureScreen));
    }

    #[test]
    fn unbound_and_invalid_bindings_never_conflict() {
        let b = vec![
            HotkeyBinding::new(HotkeyAction::Ocr, None),
            HotkeyBinding::new(HotkeyAction::Ruler, None),
            HotkeyBinding::new(HotkeyAction::PinLast, Some("nonsense")),
            HotkeyBinding::new(HotkeyAction::OpenLast, Some("nonsense")),
        ];
        assert!(find_conflicts(&b, Platform::Other).is_empty());
    }

    #[test]
    fn defaults_cover_every_action_once_without_conflicts() {
        let d = default_bindings();
        assert_eq!(d.iter().map(|b| b.action).collect::<Vec<_>>(), HotkeyAction::ALL.to_vec());
        assert!(find_conflicts(&d, Platform::MacOs).is_empty());
        assert!(find_conflicts(&d, Platform::Other).is_empty());
        let region = &d[0];
        assert_eq!(region.accelerator.as_deref(), Some("Alt+Shift+1"));
        assert_eq!(region.delay_secs, 0);
        for b in &d {
            if let Some(a) = &b.accelerator {
                Accelerator::parse(a).unwrap();
            }
        }
    }

    #[test]
    fn binding_json_fills_missing_fields() {
        let b: HotkeyBinding = serde_json::from_str(r#"{"action":"capture_region"}"#).unwrap();
        assert_eq!(b, HotkeyBinding::new(HotkeyAction::CaptureRegion, None));
    }

    #[test]
    fn capture_actions() {
        assert!(HotkeyAction::CaptureRegion.is_capture());
        assert!(HotkeyAction::Ocr.is_capture());
        assert!(!HotkeyAction::OpenHistory.is_capture());
    }
}
```

- [ ] **Step 3: Run the tests and confirm they fail**

Run: `cargo test -p snapjaw-core hotkeys`
Expected: compile errors for the missing items.

- [ ] **Step 4: Implement**

Insert above the tests module in `hotkeys.rs`:
```rust
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyAction {
    CaptureRegion,
    CaptureWindow,
    CaptureScreen,
    CaptureAllScreens,
    ScrollingCapture,
    Ocr,
    ColorPicker,
    Ruler,
    PinLast,
    OpenLast,
    OpenHistory,
}

impl HotkeyAction {
    pub const ALL: [HotkeyAction; 11] = [
        HotkeyAction::CaptureRegion,
        HotkeyAction::CaptureWindow,
        HotkeyAction::CaptureScreen,
        HotkeyAction::CaptureAllScreens,
        HotkeyAction::ScrollingCapture,
        HotkeyAction::Ocr,
        HotkeyAction::ColorPicker,
        HotkeyAction::Ruler,
        HotkeyAction::PinLast,
        HotkeyAction::OpenLast,
        HotkeyAction::OpenHistory,
    ];

    /// Actions that open the capture overlay and honour delay/freeze/after-capture.
    pub fn is_capture(self) -> bool {
        !matches!(self, HotkeyAction::PinLast | HotkeyAction::OpenLast | HotkeyAction::OpenHistory)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterCapture {
    #[default]
    OpenEditor,
    Instant,
    CopyWithPreview,
    Pin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub action: HotkeyAction,
    #[serde(default)]
    pub accelerator: Option<String>,
    #[serde(default)]
    pub delay_secs: u8,
    /// `None` = use the global freeze setting.
    #[serde(default)]
    pub freeze: Option<bool>,
    /// `None` = use the global default action.
    #[serde(default)]
    pub after_capture: Option<AfterCapture>,
}

impl HotkeyBinding {
    pub fn new(action: HotkeyAction, accelerator: Option<&str>) -> Self {
        Self { action, accelerator: accelerator.map(str::to_string), delay_secs: 0, freeze: None, after_capture: None }
    }
}

pub const ALLOWED_DELAYS: [u8; 4] = [0, 3, 5, 10];

pub fn default_bindings() -> Vec<HotkeyBinding> {
    HotkeyAction::ALL
        .iter()
        .map(|&action| {
            let key = match action {
                HotkeyAction::CaptureRegion => Some("Alt+Shift+1"),
                HotkeyAction::CaptureWindow => Some("Alt+Shift+2"),
                HotkeyAction::CaptureScreen => Some("Alt+Shift+3"),
                HotkeyAction::CaptureAllScreens => Some("Alt+Shift+4"),
                HotkeyAction::OpenHistory => Some("Alt+Shift+H"),
                _ => None,
            };
            HotkeyBinding::new(action, key)
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Modifier {
    CmdOrCtrl,
    Ctrl,
    Alt,
    Shift,
    Super,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Other,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") { Platform::MacOs } else { Platform::Other }
    }
}

const NAMED_KEYS: [&str; 20] = [
    "Space", "Enter", "Tab", "Escape", "Backspace", "Delete", "Home", "End", "PageUp", "PageDown", "Up", "Down",
    "Left", "Right", "PrintScreen", "Minus", "Equal", "Comma", "Period", "Slash",
];

/// A parsed, normalised global shortcut.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Accelerator {
    pub modifiers: BTreeSet<Modifier>,
    pub key: String,
}

impl Accelerator {
    pub fn parse(input: &str) -> Result<Self> {
        let err = |why: &'static str| Error::InvalidAccelerator(input.to_string(), why);
        let tokens: Vec<&str> = input.split('+').map(str::trim).collect();
        if tokens.iter().all(|t| t.is_empty()) {
            return Err(err("empty"));
        }
        if tokens.iter().any(|t| t.is_empty()) {
            return Err(err("empty part"));
        }
        let mut modifiers = BTreeSet::new();
        let mut key = None;
        for token in tokens {
            if let Some(m) = parse_modifier(token) {
                if !modifiers.insert(m) {
                    return Err(err("repeated modifier"));
                }
                continue;
            }
            if key.is_some() {
                return Err(err("more than one key"));
            }
            key = Some(parse_key(token).ok_or_else(|| err("unknown key"))?);
        }
        let key = key.ok_or_else(|| err("missing key"))?;
        if modifiers.is_empty() && !is_function_key(&key) {
            return Err(err("needs a modifier"));
        }
        Ok(Self { modifiers, key })
    }

    /// Canonical form, e.g. `CmdOrCtrl+Shift+A` (accepted by Tauri's global-shortcut plugin).
    pub fn to_canonical(&self) -> String {
        let mut parts: Vec<&str> = self
            .modifiers
            .iter()
            .map(|m| match m {
                Modifier::CmdOrCtrl => "CmdOrCtrl",
                Modifier::Ctrl => "Ctrl",
                Modifier::Alt => "Alt",
                Modifier::Shift => "Shift",
                Modifier::Super => "Super",
            })
            .collect();
        parts.push(&self.key);
        parts.join("+")
    }

    /// Physical key combination on `platform` (CmdOrCtrl resolved).
    fn resolved(&self, platform: Platform) -> (BTreeSet<Modifier>, String) {
        let modifiers = self
            .modifiers
            .iter()
            .map(|&m| match (m, platform) {
                (Modifier::CmdOrCtrl, Platform::MacOs) => Modifier::Super,
                (Modifier::CmdOrCtrl, Platform::Other) => Modifier::Ctrl,
                (m, _) => m,
            })
            .collect();
        (modifiers, self.key.clone())
    }
}

fn parse_modifier(token: &str) -> Option<Modifier> {
    match token.to_ascii_lowercase().as_str() {
        "cmdorctrl" | "commandorcontrol" => Some(Modifier::CmdOrCtrl),
        "ctrl" | "control" => Some(Modifier::Ctrl),
        "alt" | "option" => Some(Modifier::Alt),
        "shift" => Some(Modifier::Shift),
        "super" | "cmd" | "command" | "meta" => Some(Modifier::Super),
        _ => None,
    }
}

fn parse_key(token: &str) -> Option<String> {
    let mut chars = token.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return c.is_ascii_alphanumeric().then(|| c.to_ascii_uppercase().to_string());
    }
    let upper = token.to_ascii_uppercase();
    if upper.starts_with('F') && upper[1..].chars().all(|c| c.is_ascii_digit()) {
        return Some(upper);
    }
    NAMED_KEYS.iter().find(|k| k.eq_ignore_ascii_case(token)).map(|k| k.to_string())
}

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub first: HotkeyAction,
    pub second: HotkeyAction,
    pub accelerator: String,
}

/// Pairs of bindings that resolve to the same physical shortcut on `platform`.
/// Unbound and unparsable bindings are skipped (invalid ones are reported by the
/// settings UI via `Accelerator::parse`).
pub fn find_conflicts(bindings: &[HotkeyBinding], platform: Platform) -> Vec<Conflict> {
    let mut seen: Vec<(HotkeyAction, (BTreeSet<Modifier>, String))> = Vec::new();
    let mut conflicts = Vec::new();
    for binding in bindings {
        let Some(raw) = &binding.accelerator else { continue };
        let Ok(acc) = Accelerator::parse(raw) else { continue };
        let signature = acc.resolved(platform);
        if let Some((first, _)) = seen.iter().find(|(_, s)| *s == signature) {
            conflicts.push(Conflict { first: *first, second: binding.action, accelerator: acc.to_canonical() });
        } else {
            seen.push((binding.action, signature));
        }
    }
    conflicts
}
```
Why `"F25"` fails with "needs a modifier": `parse_key` accepts any `F<digits>` as a key, but `is_function_key` only exempts F1–F24 from needing a modifier. `"F"` is a single letter, so it also needs a modifier.

- [ ] **Step 5: Run the tests and confirm they pass**

Run: `cargo test -p snapjaw-core hotkeys`
Expected: 8 passed.

- [ ] **Step 6: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates
git commit -m "feat(core): Add hotkey bindings, accelerator parsing and conflict detection

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: Settings model and store

**Files:**
- Modify: `crates/snapjaw-core/Cargo.toml` (move `serde_json` to `[dependencies]`, add `tracing`), `src/error.rs`, `src/lib.rs`
- Create: `crates/snapjaw-core/src/settings.rs`

**Interfaces:**
- Consumes:
  - `GapFill`, `MultiLayout` (Tasks 2–3)
  - `ImageFormat` (Task 4), `DEFAULT_PATTERN` (Task 4)
  - `HotkeyAction`, `AfterCapture`, `HotkeyBinding`, `default_bindings`, `ALLOWED_DELAYS` (Task 5)
- Produces:
  - `settings::SETTINGS_VERSION: u32 = 1`
  - `settings::Theme { System (default), Light, Dark }`
  - Section structs, all `#[serde(default)]` with `Default`:
    - `GeneralSettings { launch_at_login: bool, show_tray_icon: bool, theme: Theme, language: String }`
    - `CaptureSettings { freeze: bool, pause_media: bool, multi_capture: bool, gap_fill: GapFill, multi_layout: MultiLayout, stack_padding: u32, show_cursor: bool, magnifier_zoom: u8, screen_confirm: bool }`
    - `OutputSettings { default_action: AfterCapture, copy_to_clipboard: bool, save_to_file: bool, save_folder: Option<PathBuf>, filename_pattern: String, format: ImageFormat, jpeg_quality: u8 }`
    - `HistorySettings { enabled: bool, max_age_days: Option<u32>, max_size_mb: Option<u64> }`
  - `settings::Settings { version, general, capture, hotkeys: Vec<HotkeyBinding>, output, history }`, with:
    - `binding(HotkeyAction) -> Option<&HotkeyBinding>`
    - `effective_freeze(HotkeyAction) -> bool`
    - `effective_after_capture(HotkeyAction) -> AfterCapture`
    - `normalize(&mut self)`
  - `settings::SettingsStore::new(impl Into<PathBuf>)`, with:
    - `path() -> &Path`, `backup_path() -> PathBuf`
    - `load() -> Result<Loaded>`, `save(&Settings) -> Result<()>`
  - `settings::Loaded { settings: Settings, recovered_from_corrupt: bool }`
  - New `Error::Json(serde_json::Error)`
- Notes: `save_folder: None` means the app picks the OS Pictures folder plus `SnapJaw` (decided in plan 1b).

- [ ] **Step 1: Dependencies, error variant, module registration**

`crates/snapjaw-core/Cargo.toml` `[dependencies]` gains (and `serde_json` is removed from `[dev-dependencies]`):
```toml
serde_json = "1"
tracing = "0.1"
```
In `error.rs`:
```rust
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
```
In `lib.rs`, add `pub mod settings;`.

- [ ] **Step 2: Write the failing tests**

`src/settings.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn store() -> (tempfile::TempDir, SettingsStore) {
        let dir = tempfile::tempdir().unwrap();
        let s = SettingsStore::new(dir.path().join("cfg").join("settings.json"));
        (dir, s)
    }

    #[test]
    fn defaults_match_spec() {
        let s = Settings::default();
        assert_eq!(s.version, SETTINGS_VERSION);
        assert!(s.capture.freeze);
        assert!(!s.capture.pause_media);
        assert!(!s.capture.multi_capture);
        assert_eq!(s.capture.gap_fill, GapFill::Black);
        assert_eq!(s.capture.multi_layout, MultiLayout::KeepPositions);
        assert_eq!(s.capture.stack_padding, 8);
        assert_eq!(s.output.filename_pattern, "SnapJaw {date} {time}");
        assert_eq!(s.output.jpeg_quality, 90);
        assert_eq!(s.history.max_age_days, Some(30));
        assert_eq!(s.history.max_size_mb, Some(2048));
        assert_eq!(s.hotkeys.len(), HotkeyAction::ALL.len());
    }

    #[test]
    fn missing_file_gives_defaults() {
        let (_d, st) = store();
        let loaded = st.load().unwrap();
        assert_eq!(loaded.settings, Settings::default());
        assert!(!loaded.recovered_from_corrupt);
    }

    #[test]
    fn save_then_load_round_trips() {
        let (_d, st) = store();
        let mut s = Settings::default();
        s.capture.freeze = false;
        s.output.format = ImageFormat::Jpeg;
        s.hotkeys[0].delay_secs = 5;
        st.save(&s).unwrap();
        assert_eq!(st.load().unwrap().settings, s);
        assert!(!st.path().with_extension("json.tmp").exists());
    }

    #[test]
    fn corrupt_file_is_backed_up_and_defaults_used() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        fs::write(st.path(), "{ not json").unwrap();
        let loaded = st.load().unwrap();
        assert!(loaded.recovered_from_corrupt);
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(fs::read_to_string(st.backup_path()).unwrap(), "{ not json");
        assert!(!st.path().exists());
    }

    #[test]
    fn partial_file_fills_defaults_and_all_hotkeys() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        fs::write(st.path(), r#"{"capture":{"freeze":false},"hotkeys":[{"action":"ocr","accelerator":"Alt+Shift+O"}]}"#)
            .unwrap();
        let s = st.load().unwrap().settings;
        assert!(!s.capture.freeze);
        assert_eq!(s.capture.stack_padding, 8);
        assert_eq!(s.hotkeys.len(), HotkeyAction::ALL.len());
        assert_eq!(s.binding(HotkeyAction::Ocr).unwrap().accelerator.as_deref(), Some("Alt+Shift+O"));
        assert_eq!(s.binding(HotkeyAction::CaptureRegion).unwrap().accelerator.as_deref(), Some("Alt+Shift+1"));
        assert_eq!(s.version, SETTINGS_VERSION);
    }

    #[test]
    fn normalize_dedups_and_repairs_values() {
        let mut s = Settings::default();
        let mut dup = HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("Alt+Shift+9"));
        dup.delay_secs = 7;
        s.hotkeys.push(dup);
        s.hotkeys[1].delay_secs = 7;
        s.output.jpeg_quality = 0;
        s.capture.magnifier_zoom = 200;
        s.normalize();
        assert_eq!(s.hotkeys.len(), HotkeyAction::ALL.len());
        assert_eq!(s.binding(HotkeyAction::CaptureRegion).unwrap().accelerator.as_deref(), Some("Alt+Shift+1"));
        assert_eq!(s.hotkeys[1].delay_secs, 0);
        assert_eq!(s.output.jpeg_quality, 1);
        assert_eq!(s.capture.magnifier_zoom, 32);
    }

    #[test]
    fn effective_freeze_and_after_capture() {
        let mut s = Settings::default();
        assert!(s.effective_freeze(HotkeyAction::CaptureRegion));
        assert!(!s.effective_freeze(HotkeyAction::ScrollingCapture));
        s.hotkeys[0].freeze = Some(false);
        assert!(!s.effective_freeze(HotkeyAction::CaptureRegion));
        s.capture.freeze = false;
        assert!(!s.effective_freeze(HotkeyAction::CaptureWindow));
        assert_eq!(s.effective_after_capture(HotkeyAction::CaptureWindow), AfterCapture::OpenEditor);
        s.hotkeys[1].after_capture = Some(AfterCapture::Instant);
        assert_eq!(s.effective_after_capture(HotkeyAction::CaptureWindow), AfterCapture::Instant);
    }
}
```

- [ ] **Step 3: Run the tests and confirm they fail**

Run: `cargo test -p snapjaw-core settings`
Expected: compile errors for the missing items.

- [ ] **Step 4: Implement**

Insert above the tests module in `settings.rs`:
```rust
use crate::compose::{GapFill, MultiLayout};
use crate::error::Result;
use crate::filename::DEFAULT_PATTERN;
use crate::hotkeys::{ALLOWED_DELAYS, AfterCapture, HotkeyAction, HotkeyBinding, default_bindings};
use crate::output::ImageFormat;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    pub launch_at_login: bool,
    pub show_tray_icon: bool,
    pub theme: Theme,
    pub language: String,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self { launch_at_login: false, show_tray_icon: true, theme: Theme::System, language: "en".into() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureSettings {
    pub freeze: bool,
    pub pause_media: bool,
    pub multi_capture: bool,
    pub gap_fill: GapFill,
    pub multi_layout: MultiLayout,
    pub stack_padding: u32,
    pub show_cursor: bool,
    pub magnifier_zoom: u8,
    /// Active-screen mode waits for a click before capturing.
    pub screen_confirm: bool,
}

impl Default for CaptureSettings {
    fn default() -> Self {
        Self {
            freeze: true,
            pause_media: false,
            multi_capture: false,
            gap_fill: GapFill::Black,
            multi_layout: MultiLayout::KeepPositions,
            stack_padding: 8,
            show_cursor: false,
            magnifier_zoom: 8,
            screen_confirm: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputSettings {
    pub default_action: AfterCapture,
    pub copy_to_clipboard: bool,
    pub save_to_file: bool,
    /// `None` = OS Pictures folder + "SnapJaw" (resolved by the app).
    pub save_folder: Option<PathBuf>,
    pub filename_pattern: String,
    pub format: ImageFormat,
    pub jpeg_quality: u8,
}

impl Default for OutputSettings {
    fn default() -> Self {
        Self {
            default_action: AfterCapture::OpenEditor,
            copy_to_clipboard: true,
            save_to_file: true,
            save_folder: None,
            filename_pattern: DEFAULT_PATTERN.into(),
            format: ImageFormat::Png,
            jpeg_quality: 90,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistorySettings {
    pub enabled: bool,
    pub max_age_days: Option<u32>,
    pub max_size_mb: Option<u64>,
}

impl Default for HistorySettings {
    fn default() -> Self {
        Self { enabled: true, max_age_days: Some(30), max_size_mb: Some(2048) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub general: GeneralSettings,
    pub capture: CaptureSettings,
    pub hotkeys: Vec<HotkeyBinding>,
    pub output: OutputSettings,
    pub history: HistorySettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            general: GeneralSettings::default(),
            capture: CaptureSettings::default(),
            hotkeys: default_bindings(),
            output: OutputSettings::default(),
            history: HistorySettings::default(),
        }
    }
}

impl Settings {
    pub fn binding(&self, action: HotkeyAction) -> Option<&HotkeyBinding> {
        self.hotkeys.iter().find(|b| b.action == action)
    }

    /// Scrolling capture always needs the live screen, so it never freezes.
    pub fn effective_freeze(&self, action: HotkeyAction) -> bool {
        if action == HotkeyAction::ScrollingCapture {
            return false;
        }
        self.binding(action).and_then(|b| b.freeze).unwrap_or(self.capture.freeze)
    }

    pub fn effective_after_capture(&self, action: HotkeyAction) -> AfterCapture {
        self.binding(action).and_then(|b| b.after_capture).unwrap_or(self.output.default_action)
    }

    /// Repair values from a loaded file: one binding per action (first wins),
    /// missing actions get defaults, invalid delays reset to 0, numeric ranges
    /// clamped, version bumped.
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
        }
        self.output.jpeg_quality = self.output.jpeg_quality.clamp(1, 100);
        self.capture.magnifier_zoom = self.capture.magnifier_zoom.clamp(2, 32);
        self.version = SETTINGS_VERSION;
    }
}

#[derive(Debug)]
pub struct Loaded {
    pub settings: Settings,
    /// The file was unreadable JSON; it was moved to `backup_path()`.
    pub recovered_from_corrupt: bool,
}

/// Reads and atomically writes `settings.json`.
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn backup_path(&self) -> PathBuf {
        with_suffix(&self.path, ".bak")
    }

    pub fn load(&self) -> Result<Loaded> {
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Loaded { settings: Settings::default(), recovered_from_corrupt: false });
            }
            Err(e) => return Err(e.into()),
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(mut settings) => {
                settings.normalize();
                Ok(Loaded { settings, recovered_from_corrupt: false })
            }
            Err(err) => {
                tracing::warn!(%err, "settings file is corrupt; backing it up and using defaults");
                fs::rename(&self.path, self.backup_path())?;
                Ok(Loaded { settings: Settings::default(), recovered_from_corrupt: true })
            }
        }
    }

    /// Write to a temp file, then rename over the real one.
    pub fn save(&self, settings: &Settings) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = with_suffix(&self.path, ".tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(settings)?)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}
```
`path.with_extension("json.tmp")` in the round-trip test produces `settings.json.tmp`, the same path as `with_suffix(path, ".tmp")`.

- [ ] **Step 5: Run the tests and confirm they pass**

Run: `cargo test -p snapjaw-core settings`
Expected: 7 passed.

- [ ] **Step 6: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add -A crates Cargo.lock
git commit -m "feat(core): Add settings model with atomic store and corrupt-file recovery

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: History store with full-text search

**Files:**
- Modify: `crates/snapjaw-core/Cargo.toml` (add `rusqlite`), `src/error.rs`, `src/lib.rs`
- Create: `crates/snapjaw-core/src/history/mod.rs`

**Interfaces:**
- Consumes: `CaptureMode` (Task 4).
- Produces:
  - `history::HistoryStore`:
    - `open(root: &Path) -> Result<Self>`, `root() -> &Path`
    - `insert(&mut self, NewCapture<'_>) -> Result<CaptureRecord>`
    - `get(&self, id: i64) -> Result<Option<CaptureRecord>>`
    - `list(&self, &ListFilter) -> Result<Vec<CaptureRecord>>`
    - `set_notes`, `set_ocr_text(&self, id, &str) -> Result<()>`
    - `set_annotations(&self, id, Option<&str>) -> Result<()>`
    - `set_starred(&self, id, bool) -> Result<()>`
    - `delete(&self, id) -> Result<u64>` (returns the bytes freed)
    - `total_size(&self) -> Result<u64>`
  - `history::NewCapture<'a> { created_at: i64 /* unix ms */, mode: CaptureMode, width: u32, height: u32, image_png: &'a [u8], thumb_png: &'a [u8] }`
  - `history::CaptureRecord { id: i64, created_at: i64, mode, width, height, image_path: PathBuf, thumb_path: PathBuf, annotations: Option<String>, notes: String, ocr_text: String, starred: bool, size_bytes: u64 }`. Paths are absolute.
  - `history::ListFilter { query: Option<String>, mode: Option<CaptureMode>, starred_only: bool, from_ms: Option<i64>, to_ms: Option<i64>, limit: u32, offset: u32 }`. `Default` has `limit: 200`.
  - New `Error` variants `Db(rusqlite::Error)`, `NotFound(i64)`, `InvalidTimestamp(i64)`
- Layout on disk:
  - `<root>/history.db`
  - `<root>/<yyyy>/<mm>/<id>.png` and `<id>.thumb.png`, where year and month are taken from `created_at` in UTC.
  - Stored paths use `/` separators.

- [ ] **Step 1: Dependency, errors, module registration**

`crates/snapjaw-core/Cargo.toml`:
```toml
rusqlite = { version = "0.43", features = ["bundled"] }
```
In `error.rs`:
```rust
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("capture {0} not found")]
    NotFound(i64),
    #[error("invalid timestamp {0}")]
    InvalidTimestamp(i64),
```
In `lib.rs`, add `pub mod history;`.

- [ ] **Step 2: Write the failing tests**

`src/history/mod.rs`:
```rust
#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// 2026-11-26 12:00:00 UTC.
    pub(crate) const T: i64 = 1_795_694_400_000;
    pub(crate) const DAY: i64 = 86_400_000;

    pub(crate) fn store() -> (tempfile::TempDir, HistoryStore) {
        let dir = tempfile::tempdir().unwrap();
        let s = HistoryStore::open(&dir.path().join("history")).unwrap();
        (dir, s)
    }

    /// Inserts a capture whose files total 5 bytes.
    pub(crate) fn add(s: &mut HistoryStore, at: i64, mode: CaptureMode) -> CaptureRecord {
        s.insert(NewCapture { created_at: at, mode, width: 4, height: 3, image_png: b"img", thumb_png: b"th" })
            .unwrap()
    }

    #[test]
    fn insert_writes_files_and_record() {
        let (_d, mut s) = store();
        let r = add(&mut s, T, CaptureMode::Region);
        assert!(r.image_path.ends_with(format!("2026/11/{}.png", r.id)));
        assert!(r.thumb_path.ends_with(format!("2026/11/{}.thumb.png", r.id)));
        assert_eq!(std::fs::read(&r.image_path).unwrap(), b"img");
        assert_eq!(r.size_bytes, 5);
        assert_eq!((r.width, r.height, r.mode), (4, 3, CaptureMode::Region));
        assert_eq!(s.get(r.id).unwrap(), Some(r));
    }

    #[cfg(unix)]
    #[test]
    fn root_is_user_only() {
        use std::os::unix::fs::PermissionsExt;
        let (_d, s) = store();
        let mode = std::fs::metadata(s.root()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn list_orders_newest_first_and_filters() {
        let (_d, mut s) = store();
        let a = add(&mut s, T - 2 * DAY, CaptureMode::Region);
        let b = add(&mut s, T - DAY, CaptureMode::Window);
        let c = add(&mut s, T, CaptureMode::Region);
        let ids = |f: &ListFilter| s.list(f).unwrap().iter().map(|r| r.id).collect::<Vec<_>>();
        assert_eq!(ids(&ListFilter::default()), vec![c.id, b.id, a.id]);
        assert_eq!(ids(&ListFilter { mode: Some(CaptureMode::Region), ..Default::default() }), vec![c.id, a.id]);
        s.set_starred(b.id, true).unwrap();
        assert_eq!(ids(&ListFilter { starred_only: true, ..Default::default() }), vec![b.id]);
        assert_eq!(ids(&ListFilter { from_ms: Some(T - DAY), to_ms: Some(T), ..Default::default() }), vec![b.id]);
        assert_eq!(ids(&ListFilter { limit: 1, offset: 1, ..Default::default() }), vec![b.id]);
    }

    #[test]
    fn search_matches_ocr_and_notes_by_prefix() {
        let (_d, mut s) = store();
        let a = add(&mut s, T, CaptureMode::Region);
        let b = add(&mut s, T + 1, CaptureMode::Region);
        s.set_ocr_text(a.id, "Invoice 4471 total due").unwrap();
        s.set_notes(b.id, "Bug report for checkout page").unwrap();
        let find = |q: &str| {
            s.list(&ListFilter { query: Some(q.into()), ..Default::default() }).unwrap().iter().map(|r| r.id).collect::<Vec<_>>()
        };
        assert_eq!(find("invoice"), vec![a.id]);
        assert_eq!(find("invo 44"), vec![a.id]);
        assert_eq!(find("checkout"), vec![b.id]);
        assert!(find("missing").is_empty());
        assert_eq!(find("   ").len(), 2);
        assert!(find(r#"he said "hi" OR"#).is_empty());
        s.set_ocr_text(a.id, "something else").unwrap();
        assert!(find("invoice").is_empty());
    }

    #[test]
    fn updates_on_unknown_id_fail() {
        let (_d, s) = store();
        assert!(matches!(s.set_notes(99, "x"), Err(Error::NotFound(99))));
        assert!(matches!(s.set_starred(99, true), Err(Error::NotFound(99))));
        assert!(matches!(s.delete(99), Err(Error::NotFound(99))));
    }

    #[test]
    fn annotations_round_trip() {
        let (_d, mut s) = store();
        let r = add(&mut s, T, CaptureMode::Region);
        s.set_annotations(r.id, Some(r#"{"shapes":[]}"#)).unwrap();
        assert_eq!(s.get(r.id).unwrap().unwrap().annotations.as_deref(), Some(r#"{"shapes":[]}"#));
        s.set_annotations(r.id, None).unwrap();
        assert_eq!(s.get(r.id).unwrap().unwrap().annotations, None);
    }

    #[test]
    fn delete_removes_row_and_files_and_updates_total() {
        let (_d, mut s) = store();
        let a = add(&mut s, T, CaptureMode::Region);
        add(&mut s, T + 1, CaptureMode::Region);
        assert_eq!(s.total_size().unwrap(), 10);
        assert_eq!(s.delete(a.id).unwrap(), 5);
        assert!(s.get(a.id).unwrap().is_none());
        assert!(!a.image_path.exists() && !a.thumb_path.exists());
        assert_eq!(s.total_size().unwrap(), 5);
    }

    #[test]
    fn reopen_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("history");
        let id = {
            let mut s = HistoryStore::open(&root).unwrap();
            add(&mut s, T, CaptureMode::Multi).id
        };
        let s = HistoryStore::open(&root).unwrap();
        assert_eq!(s.get(id).unwrap().unwrap().mode, CaptureMode::Multi);
    }
}
```

- [ ] **Step 3: Run the tests and confirm they fail**

Run: `cargo test -p snapjaw-core history`
Expected: compile errors for the missing items.

- [ ] **Step 4: Implement**

Insert above the tests module in `src/history/mod.rs`:
```rust
//! Capture history: image files on disk + SQLite index with FTS5 search.

use crate::error::{Error, Result};
use crate::mode::CaptureMode;
use chrono::{DateTime, Datelike};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use std::fs;
use std::path::{Path, PathBuf};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS captures (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at  INTEGER NOT NULL,
    mode        TEXT    NOT NULL,
    width       INTEGER NOT NULL,
    height      INTEGER NOT NULL,
    image_path  TEXT    NOT NULL,
    thumb_path  TEXT    NOT NULL,
    annotations TEXT,
    notes       TEXT    NOT NULL DEFAULT '',
    ocr_text    TEXT    NOT NULL DEFAULT '',
    starred     INTEGER NOT NULL DEFAULT 0,
    size_bytes  INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS captures_created ON captures(created_at);
CREATE VIRTUAL TABLE IF NOT EXISTS captures_fts
    USING fts5(ocr_text, notes, content='captures', content_rowid='id');
CREATE TRIGGER IF NOT EXISTS captures_ai AFTER INSERT ON captures BEGIN
    INSERT INTO captures_fts(rowid, ocr_text, notes) VALUES (new.id, new.ocr_text, new.notes);
END;
CREATE TRIGGER IF NOT EXISTS captures_ad AFTER DELETE ON captures BEGIN
    INSERT INTO captures_fts(captures_fts, rowid, ocr_text, notes) VALUES ('delete', old.id, old.ocr_text, old.notes);
END;
CREATE TRIGGER IF NOT EXISTS captures_au AFTER UPDATE OF ocr_text, notes ON captures BEGIN
    INSERT INTO captures_fts(captures_fts, rowid, ocr_text, notes) VALUES ('delete', old.id, old.ocr_text, old.notes);
    INSERT INTO captures_fts(rowid, ocr_text, notes) VALUES (new.id, new.ocr_text, new.notes);
END;
PRAGMA user_version = 1;
";

const COLUMNS: &str = "c.id, c.created_at, c.mode, c.width, c.height, c.image_path, c.thumb_path, \
                       c.annotations, c.notes, c.ocr_text, c.starred, c.size_bytes";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRecord {
    pub id: i64,
    /// Unix milliseconds.
    pub created_at: i64,
    pub mode: CaptureMode,
    pub width: u32,
    pub height: u32,
    pub image_path: PathBuf,
    pub thumb_path: PathBuf,
    /// Editor's vector document (JSON), for re-editing.
    pub annotations: Option<String>,
    pub notes: String,
    pub ocr_text: String,
    pub starred: bool,
    pub size_bytes: u64,
}

pub struct NewCapture<'a> {
    pub created_at: i64,
    pub mode: CaptureMode,
    pub width: u32,
    pub height: u32,
    pub image_png: &'a [u8],
    pub thumb_png: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListFilter {
    /// Free text; every word must prefix-match OCR text or notes.
    pub query: Option<String>,
    pub mode: Option<CaptureMode>,
    pub starred_only: bool,
    /// Inclusive lower bound, unix ms.
    pub from_ms: Option<i64>,
    /// Exclusive upper bound, unix ms.
    pub to_ms: Option<i64>,
    pub limit: u32,
    pub offset: u32,
}

impl Default for ListFilter {
    fn default() -> Self {
        Self { query: None, mode: None, starred_only: false, from_ms: None, to_ms: None, limit: 200, offset: 0 }
    }
}

pub struct HistoryStore {
    conn: Connection,
    root: PathBuf,
}

impl HistoryStore {
    /// Open (or create) the history at `root`, restricted to the current user.
    pub fn open(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        restrict_to_user(root)?;
        let conn = Connection::open(root.join("history.db"))?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn, root: root.to_path_buf() })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn insert(&mut self, new: NewCapture<'_>) -> Result<CaptureRecord> {
        let when = DateTime::from_timestamp_millis(new.created_at).ok_or(Error::InvalidTimestamp(new.created_at))?;
        let rel_dir = PathBuf::from(format!("{:04}", when.year())).join(format!("{:02}", when.month()));
        fs::create_dir_all(self.root.join(&rel_dir))?;
        let size = (new.image_png.len() + new.thumb_png.len()) as i64;

        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO captures (created_at, mode, width, height, image_path, thumb_path, size_bytes)
             VALUES (?1, ?2, ?3, ?4, '', '', ?5)",
            params![new.created_at, new.mode.as_str(), new.width, new.height, size],
        )?;
        let id = tx.last_insert_rowid();
        let image_rel = rel_dir.join(format!("{id}.png"));
        let thumb_rel = rel_dir.join(format!("{id}.thumb.png"));
        let written = fs::write(self.root.join(&image_rel), new.image_png)
            .and_then(|()| fs::write(self.root.join(&thumb_rel), new.thumb_png));
        if let Err(e) = written {
            remove_quietly(&self.root.join(&image_rel));
            remove_quietly(&self.root.join(&thumb_rel));
            return Err(e.into()); // dropping `tx` rolls the row back
        }
        tx.execute(
            "UPDATE captures SET image_path = ?1, thumb_path = ?2 WHERE id = ?3",
            params![to_db_path(&image_rel), to_db_path(&thumb_rel), id],
        )?;
        tx.commit()?;
        self.get(id)?.ok_or(Error::NotFound(id))
    }

    pub fn get(&self, id: i64) -> Result<Option<CaptureRecord>> {
        let sql = format!("SELECT {COLUMNS} FROM captures c WHERE c.id = ?1");
        Ok(self.conn.query_row(&sql, [id], |row| record_from_row(&self.root, row)).optional()?)
    }

    pub fn list(&self, filter: &ListFilter) -> Result<Vec<CaptureRecord>> {
        let mut sql = format!("SELECT {COLUMNS} FROM captures c");
        let mut clauses: Vec<&str> = Vec::new();
        let mut args: Vec<Value> = Vec::new();
        if let Some(q) = filter.query.as_deref().and_then(fts_query) {
            sql.push_str(" JOIN captures_fts ON captures_fts.rowid = c.id");
            clauses.push("captures_fts MATCH ?");
            args.push(Value::Text(q));
        }
        if let Some(mode) = filter.mode {
            clauses.push("c.mode = ?");
            args.push(Value::Text(mode.as_str().into()));
        }
        if filter.starred_only {
            clauses.push("c.starred = 1");
        }
        if let Some(from) = filter.from_ms {
            clauses.push("c.created_at >= ?");
            args.push(Value::Integer(from));
        }
        if let Some(to) = filter.to_ms {
            clauses.push("c.created_at < ?");
            args.push(Value::Integer(to));
        }
        if !clauses.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&clauses.join(" AND "));
        }
        sql.push_str(" ORDER BY c.created_at DESC, c.id DESC LIMIT ? OFFSET ?");
        args.push(Value::Integer(filter.limit.into()));
        args.push(Value::Integer(filter.offset.into()));

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(args), |row| record_from_row(&self.root, row))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn set_notes(&self, id: i64, notes: &str) -> Result<()> {
        self.update(id, "UPDATE captures SET notes = ?1 WHERE id = ?2", Value::Text(notes.into()))
    }

    pub fn set_ocr_text(&self, id: i64, text: &str) -> Result<()> {
        self.update(id, "UPDATE captures SET ocr_text = ?1 WHERE id = ?2", Value::Text(text.into()))
    }

    pub fn set_annotations(&self, id: i64, json: Option<&str>) -> Result<()> {
        let value = json.map_or(Value::Null, |j| Value::Text(j.into()));
        self.update(id, "UPDATE captures SET annotations = ?1 WHERE id = ?2", value)
    }

    pub fn set_starred(&self, id: i64, starred: bool) -> Result<()> {
        self.update(id, "UPDATE captures SET starred = ?1 WHERE id = ?2", Value::Integer(starred.into()))
    }

    /// Delete the row and its files. Returns the bytes freed.
    pub fn delete(&self, id: i64) -> Result<u64> {
        let record = self.get(id)?.ok_or(Error::NotFound(id))?;
        self.conn.execute("DELETE FROM captures WHERE id = ?1", [id])?;
        remove_quietly(&record.image_path);
        remove_quietly(&record.thumb_path);
        Ok(record.size_bytes)
    }

    pub fn total_size(&self) -> Result<u64> {
        let total: i64 = self.conn.query_row("SELECT COALESCE(SUM(size_bytes), 0) FROM captures", [], |r| r.get(0))?;
        Ok(total as u64)
    }

    fn update(&self, id: i64, sql: &str, value: Value) -> Result<()> {
        match self.conn.execute(sql, params![value, id])? {
            0 => Err(Error::NotFound(id)),
            _ => Ok(()),
        }
    }
}

fn record_from_row(root: &Path, row: &rusqlite::Row<'_>) -> rusqlite::Result<CaptureRecord> {
    let mode: String = row.get(2)?;
    let image: String = row.get(5)?;
    let thumb: String = row.get(6)?;
    Ok(CaptureRecord {
        id: row.get(0)?,
        created_at: row.get(1)?,
        mode: CaptureMode::parse(&mode).unwrap_or(CaptureMode::Region),
        width: row.get(3)?,
        height: row.get(4)?,
        image_path: root.join(image),
        thumb_path: root.join(thumb),
        annotations: row.get(7)?,
        notes: row.get(8)?,
        ocr_text: row.get(9)?,
        starred: row.get::<_, i64>(10)? != 0,
        size_bytes: row.get::<_, i64>(11)? as u64,
    })
}

/// Free text → safe FTS5 query: each word is quoted and prefix-matched; all must match.
fn fts_query(input: &str) -> Option<String> {
    let terms: Vec<String> =
        input.split_whitespace().map(|w| format!("\"{}\"*", w.replace('"', "\"\""))).collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

fn to_db_path(rel: &Path) -> String {
    rel.to_string_lossy().replace('\\', "/")
}

fn remove_quietly(path: &Path) {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            tracing::warn!(error = %e, "could not remove history file");
        }
        _ => {}
    }
}

#[cfg(unix)]
fn restrict_to_user(dir: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(not(unix))]
fn restrict_to_user(_dir: &Path) -> Result<()> {
    // Windows: the per-user AppData directory's ACL already limits access.
    Ok(())
}
```

- [ ] **Step 5: Run the tests and confirm they pass**

Run: `cargo test -p snapjaw-core history`
Expected: 8 passed (7 on Windows, where the permission test is skipped). If an `fts5` "no such module" error appears, the `bundled` feature is missing from `rusqlite`. Fix the Cargo.toml line; do not add other crates.

- [ ] **Step 6: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add -A crates Cargo.lock
git commit -m "feat(core): Add history store with FTS5 search over OCR text and notes

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: History purge and clear-all

**Files:**
- Modify: `crates/snapjaw-core/src/history/mod.rs` (add `mod purge; pub use purge::{PurgePolicy, PurgeReport};`)
- Create: `crates/snapjaw-core/src/history/purge.rs`

**Interfaces:**
- Consumes:
  - `HistoryStore::{delete, total_size}` and the test helpers `history::tests::{store, add, T, DAY}` (Task 7)
  - `settings::HistorySettings` (Task 6)
- Produces:
  - `history::PurgePolicy { max_age_days: Option<u32>, max_size_bytes: Option<u64> }`, with `From<&HistorySettings>`. Megabytes are converted as MB × 1024 × 1024.
  - `history::PurgeReport { deleted: usize, freed_bytes: u64 }`
  - `HistoryStore::purge(&self, &PurgePolicy, now_ms: i64) -> Result<PurgeReport>`. Removes too-old items first, then the oldest items until under the size limit. Starred items are never purged.
  - `HistoryStore::clear_all(&self, include_starred: bool) -> Result<PurgeReport>`

- [ ] **Step 1: Write the failing tests**

Add to the top of `src/history/mod.rs` (below the `//!` doc line):
```rust
mod purge;
pub use purge::{PurgePolicy, PurgeReport};
```
`src/history/purge.rs` (tests only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::{DAY, T, add, store};
    use crate::mode::CaptureMode;

    #[test]
    fn age_limit_removes_old_unstarred_only() {
        let (_d, mut s) = store();
        let old = add(&mut s, T - 40 * DAY, CaptureMode::Region);
        let old_starred = add(&mut s, T - 40 * DAY, CaptureMode::Region);
        let recent = add(&mut s, T - DAY, CaptureMode::Region);
        s.set_starred(old_starred.id, true).unwrap();
        let report = s.purge(&PurgePolicy { max_age_days: Some(30), max_size_bytes: None }, T).unwrap();
        assert_eq!(report, PurgeReport { deleted: 1, freed_bytes: 5 });
        assert!(s.get(old.id).unwrap().is_none());
        assert!(!old.image_path.exists());
        assert!(s.get(old_starred.id).unwrap().is_some());
        assert!(s.get(recent.id).unwrap().is_some());
    }

    #[test]
    fn size_limit_removes_oldest_first() {
        let (_d, mut s) = store();
        let a = add(&mut s, T - 3 * DAY, CaptureMode::Region);
        let b = add(&mut s, T - 2 * DAY, CaptureMode::Region);
        let c = add(&mut s, T - DAY, CaptureMode::Region);
        let report = s.purge(&PurgePolicy { max_age_days: None, max_size_bytes: Some(10) }, T).unwrap();
        assert_eq!(report.deleted, 1);
        assert!(s.get(a.id).unwrap().is_none());
        assert!(s.get(b.id).unwrap().is_some() && s.get(c.id).unwrap().is_some());
        assert_eq!(s.total_size().unwrap(), 10);
    }

    #[test]
    fn size_limit_skips_starred_even_if_still_over() {
        let (_d, mut s) = store();
        let a = add(&mut s, T - 3 * DAY, CaptureMode::Region);
        add(&mut s, T - 2 * DAY, CaptureMode::Region);
        add(&mut s, T - DAY, CaptureMode::Region);
        s.set_starred(a.id, true).unwrap();
        let report = s.purge(&PurgePolicy { max_age_days: None, max_size_bytes: Some(1) }, T).unwrap();
        assert_eq!(report.deleted, 2);
        assert_eq!(s.list(&Default::default()).unwrap().iter().map(|r| r.id).collect::<Vec<_>>(), vec![a.id]);
    }

    #[test]
    fn empty_policy_does_nothing() {
        let (_d, mut s) = store();
        add(&mut s, T - 400 * DAY, CaptureMode::Region);
        assert_eq!(s.purge(&PurgePolicy::default(), T).unwrap(), PurgeReport::default());
    }

    #[test]
    fn policy_from_settings_converts_megabytes() {
        let p = PurgePolicy::from(&crate::settings::HistorySettings::default());
        assert_eq!(p, PurgePolicy { max_age_days: Some(30), max_size_bytes: Some(2048 * 1024 * 1024) });
    }

    #[test]
    fn clear_all_respects_starred_flag() {
        let (_d, mut s) = store();
        let a = add(&mut s, T, CaptureMode::Region);
        add(&mut s, T + 1, CaptureMode::Region);
        s.set_starred(a.id, true).unwrap();
        assert_eq!(s.clear_all(false).unwrap().deleted, 1);
        assert!(s.get(a.id).unwrap().is_some());
        assert_eq!(s.clear_all(true).unwrap().deleted, 1);
        assert_eq!(s.total_size().unwrap(), 0);
    }
}
```

- [ ] **Step 2: Run the tests and confirm they fail**

Run: `cargo test -p snapjaw-core purge`
Expected: compile errors for `PurgePolicy`, `purge` and `clear_all`.

- [ ] **Step 3: Implement**

Insert above the tests module in `purge.rs`:
```rust
use super::HistoryStore;
use crate::error::Result;
use crate::settings::HistorySettings;

const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PurgePolicy {
    pub max_age_days: Option<u32>,
    pub max_size_bytes: Option<u64>,
}

impl From<&HistorySettings> for PurgePolicy {
    fn from(h: &HistorySettings) -> Self {
        Self { max_age_days: h.max_age_days, max_size_bytes: h.max_size_mb.map(|mb| mb * 1024 * 1024) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PurgeReport {
    pub deleted: usize,
    pub freed_bytes: u64,
}

impl PurgeReport {
    fn add(&mut self, freed: u64) {
        self.deleted += 1;
        self.freed_bytes += freed;
    }
}

impl HistoryStore {
    /// Apply automatic cleanup. Starred captures are never removed.
    pub fn purge(&self, policy: &PurgePolicy, now_ms: i64) -> Result<PurgeReport> {
        let mut report = PurgeReport::default();
        if let Some(days) = policy.max_age_days {
            let cutoff = now_ms - i64::from(days) * DAY_MS;
            let old = self.ids("SELECT id FROM captures WHERE starred = 0 AND created_at < ?1", [cutoff])?;
            for id in old {
                report.add(self.delete(id)?);
            }
        }
        if let Some(limit) = policy.max_size_bytes {
            let mut total = self.total_size()?;
            if total > limit {
                let oldest_first =
                    self.ids("SELECT id FROM captures WHERE starred = 0 ORDER BY created_at ASC, id ASC", ())?;
                for id in oldest_first {
                    if total <= limit {
                        break;
                    }
                    let freed = self.delete(id)?;
                    total -= freed;
                    report.add(freed);
                }
            }
        }
        Ok(report)
    }

    /// Manual "Clear all" from Settings (UI confirms first).
    pub fn clear_all(&self, include_starred: bool) -> Result<PurgeReport> {
        let sql = if include_starred { "SELECT id FROM captures" } else { "SELECT id FROM captures WHERE starred = 0" };
        let mut report = PurgeReport::default();
        for id in self.ids(sql, ())? {
            report.add(self.delete(id)?);
        }
        Ok(report)
    }

    fn ids(&self, sql: &str, params: impl rusqlite::Params) -> Result<Vec<i64>> {
        let mut stmt = self.conn.prepare(sql)?;
        let ids = stmt.query_map(params, |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        Ok(ids)
    }
}
```
`purge.rs` is a child module, so it can read the private `conn` field of `HistoryStore`.

- [ ] **Step 4: Run the tests and confirm they pass**

Run: `cargo test -p snapjaw-core history`
Expected: all history and purge tests pass (14).

- [ ] **Step 5: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates
git commit -m "feat(core): Add history purge by age and size plus clear-all

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 9: Screen source (xcap), window picking, smoke test

**Files:**
- Modify: `crates/snapjaw-core/Cargo.toml` (add `xcap`), `src/error.rs`, `src/lib.rs`
- Create: `crates/snapjaw-core/src/capture.rs`, `crates/snapjaw-core/examples/grab.rs`, `crates/snapjaw-core/tests/live_capture.rs`

**Interfaces:**
- Consumes:
  - `Rect` (Task 1), `FrozenFrames`, `MonitorFrame` (Task 2)
  - `crop`, `GapFill` (Task 2), `encode`, `ImageFormat` (Task 4)
- Produces:
  - `capture::WindowInfo { id: u32, pid: u32, app_name: String, title: String, bounds: Rect, z: i32, minimized: bool }`. A higher `z` is closer to the front.
  - `capture::ScreenSource` trait, with `grab_all(&self) -> Result<FrozenFrames>` and `list_windows(&self) -> Result<Vec<WindowInfo>>`
  - `capture::XcapSource`: a unit struct implementing `ScreenSource`
  - `capture::pickable_windows(Vec<WindowInfo>, exclude_pid: Option<u32>) -> Vec<WindowInfo>`. Drops minimized windows, windows under 2 px, and windows owned by `exclude_pid`, then sorts front to back.
  - `capture::window_at(&[WindowInfo], x, y) -> Option<&WindowInfo>`. Expects front-to-back input.
  - New `Error::Capture(String)`
- Plan 1b relies on: the overlay excludes SnapJaw's own windows by passing `Some(std::process::id())`.

- [ ] **Step 1: Dependency, error, module registration**

`crates/snapjaw-core/Cargo.toml`:
```toml
xcap = "0.9.10"
```
In `error.rs`:
```rust
    #[error("screen capture failed: {0}")]
    Capture(String),
```
In `lib.rs`, add `pub mod capture;`.

- [ ] **Step 2: Write the failing tests for the pure functions**

`src/capture.rs`:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn win(id: u32, pid: u32, bounds: Rect, z: i32, minimized: bool) -> WindowInfo {
        WindowInfo { id, pid, app_name: format!("app{id}"), title: String::new(), bounds, z, minimized }
    }

    #[test]
    fn pickable_filters_and_sorts_front_to_back() {
        let list = vec![
            win(1, 10, Rect::new(0, 0, 100, 100), 1, false),
            win(2, 10, Rect::new(0, 0, 100, 100), 5, false),
            win(3, 10, Rect::new(0, 0, 100, 100), 9, true),
            win(4, 10, Rect::new(0, 0, 1, 100), 8, false),
            win(5, 99, Rect::new(0, 0, 100, 100), 7, false),
        ];
        let ids: Vec<u32> = pickable_windows(list, Some(99)).iter().map(|w| w.id).collect();
        assert_eq!(ids, vec![2, 1]);
    }

    #[test]
    fn window_at_returns_frontmost_hit() {
        let list = pickable_windows(
            vec![win(1, 1, Rect::new(0, 0, 100, 100), 1, false), win(2, 1, Rect::new(50, 50, 100, 100), 2, false)],
            None,
        );
        assert_eq!(window_at(&list, 60, 60).map(|w| w.id), Some(2));
        assert_eq!(window_at(&list, 10, 10).map(|w| w.id), Some(1));
        assert!(window_at(&list, 500, 500).is_none());
    }
}
```

- [ ] **Step 3: Run the tests and confirm they fail**

Run: `cargo test -p snapjaw-core capture`
Expected: compile errors for `WindowInfo` / `pickable_windows`.

- [ ] **Step 4: Implement**

Insert above the tests module in `capture.rs`:
```rust
//! Grabbing monitors and listing windows via `xcap`.

use crate::error::{Error, Result};
use crate::frames::{FrozenFrames, MonitorFrame};
use crate::geometry::Rect;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub id: u32,
    pub pid: u32,
    pub app_name: String,
    pub title: String,
    /// Desktop coordinates.
    pub bounds: Rect,
    /// Higher = closer to the front.
    pub z: i32,
    pub minimized: bool,
}

/// Source of screen pixels and window geometry. Faked in tests.
pub trait ScreenSource {
    /// Capture every monitor, as close to simultaneously as possible.
    fn grab_all(&self) -> Result<FrozenFrames>;
    fn list_windows(&self) -> Result<Vec<WindowInfo>>;
}

/// Windows the user can pick, front to back.
pub fn pickable_windows(windows: Vec<WindowInfo>, exclude_pid: Option<u32>) -> Vec<WindowInfo> {
    let mut out: Vec<WindowInfo> = windows
        .into_iter()
        .filter(|w| !w.minimized && w.bounds.width >= 2 && w.bounds.height >= 2 && Some(w.pid) != exclude_pid)
        .collect();
    out.sort_by(|a, b| b.z.cmp(&a.z));
    out
}

/// Frontmost window containing the point. `windows` must be front to back.
pub fn window_at(windows: &[WindowInfo], x: i32, y: i32) -> Option<&WindowInfo> {
    windows.iter().find(|w| w.bounds.contains_point(x, y))
}

/// Real OS capture through the `xcap` crate.
pub struct XcapSource;

fn cap_err(e: xcap::XCapError) -> Error {
    Error::Capture(e.to_string())
}

impl ScreenSource for XcapSource {
    fn grab_all(&self) -> Result<FrozenFrames> {
        let monitors = xcap::Monitor::all().map_err(cap_err)?;
        if monitors.is_empty() {
            return Err(Error::Capture("no monitors found".into()));
        }
        let frames = monitors
            .iter()
            .map(|m| -> Result<MonitorFrame> {
                Ok(MonitorFrame {
                    monitor_id: m.id().map_err(cap_err)?,
                    bounds: Rect::new(
                        m.x().map_err(cap_err)?,
                        m.y().map_err(cap_err)?,
                        m.width().map_err(cap_err)?,
                        m.height().map_err(cap_err)?,
                    ),
                    image: m.capture_image().map_err(cap_err)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(FrozenFrames { frames })
    }

    fn list_windows(&self) -> Result<Vec<WindowInfo>> {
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
}
```

- [ ] **Step 5: Run the unit tests and confirm they pass**

Run: `cargo test -p snapjaw-core capture`
Expected: 2 passed.

- [ ] **Step 6: Add the ignored live test and the example**

`crates/snapjaw-core/tests/live_capture.rs`:
```rust
use snapjaw_core::capture::{ScreenSource, XcapSource};

#[test]
#[ignore = "needs a real display and (on macOS) Screen Recording permission"]
fn grab_all_returns_every_monitor_with_pixels() {
    let frames = XcapSource.grab_all().expect("capture");
    assert!(!frames.frames.is_empty());
    for f in &frames.frames {
        assert!(f.image.width() >= f.bounds.width, "image narrower than monitor bounds");
        assert!(f.scale() >= 1.0);
    }
}
```

`crates/snapjaw-core/examples/grab.rs`:
```rust
//! Manual smoke test on a real desktop:
//! `cargo run -p snapjaw-core --example grab -- /tmp/desktop.png`

use snapjaw_core::capture::{ScreenSource, XcapSource, pickable_windows};
use snapjaw_core::compose::{GapFill, crop};
use snapjaw_core::output::{ImageFormat, encode};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "snapjaw-grab.png".into());

    let started = Instant::now();
    let frames = XcapSource.grab_all()?;
    println!("grabbed {} monitor(s) in {:?}", frames.frames.len(), started.elapsed());
    for f in &frames.frames {
        println!("  monitor {} bounds {:?} scale {:.2}", f.monitor_id, f.bounds, f.scale());
    }

    let desktop = frames.desktop_bounds().ok_or("no monitors")?;
    let image = crop(&frames, desktop, GapFill::Black)?;
    std::fs::write(&out, encode(&image, ImageFormat::Png, 90)?)?;
    println!("wrote {out} ({}x{})", image.width(), image.height());

    let windows = pickable_windows(XcapSource.list_windows()?, Some(std::process::id()));
    println!("{} pickable windows; frontmost app: {:?}", windows.len(), windows.first().map(|w| &w.app_name));
    Ok(())
}
```

- [ ] **Step 7: Build everything; run the smoke test locally**

Run: `cargo test --workspace`
Expected: all unit tests pass. `grab_all_returns_every_monitor_with_pixels` is listed as ignored.

Then run the following on the owner's Mac (and later Windows), not in CI:
```bash
cargo test -p snapjaw-core --test live_capture -- --ignored
cargo run -p snapjaw-core --example grab -- /tmp/snapjaw-desktop.png
```
Expected:
- The test passes, and the example prints each monitor with a sensible scale (2.00 on Retina) and a grab time.
- `/tmp/snapjaw-desktop.png` opens and shows every screen.
- On macOS the first run may fail until the terminal is granted Screen Recording permission (System Settings → Privacy & Security → Screen Recording). Then re-run.
- Record the printed grab time in the commit body; plan 1b's 150 ms freeze target depends on it.

- [ ] **Step 8: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add -A crates Cargo.lock
git commit -m "feat(core): Add xcap screen source, window picking and capture smoke test

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 10: Public re-exports and CI green on all three OSes

**Files:**
- Modify: `crates/snapjaw-core/src/lib.rs`, `README.md`

**Interfaces:**
- Produces the crate-root re-exports that plans 1b/1c import:
  ```rust
  pub use capture::{ScreenSource, WindowInfo, XcapSource};
  pub use compose::{GapFill, MultiLayout};
  pub use frames::{FrozenFrames, MonitorFrame};
  pub use geometry::Rect;
  pub use history::{CaptureRecord, HistoryStore, ListFilter, NewCapture, PurgePolicy};
  pub use hotkeys::{AfterCapture, HotkeyAction, HotkeyBinding};
  pub use mode::CaptureMode;
  pub use output::ImageFormat;
  pub use settings::{Settings, SettingsStore};
  ```

- [ ] **Step 1: Add the re-exports**

Final `lib.rs`:
```rust
//! SnapJaw core: capture, composition, settings and history. No UI code.

pub mod capture;
pub mod compose;
pub mod error;
pub mod filename;
pub mod frames;
pub mod geometry;
pub mod history;
pub mod hotkeys;
pub mod mode;
pub mod output;
pub mod settings;

pub use capture::{ScreenSource, WindowInfo, XcapSource};
pub use compose::{GapFill, MultiLayout};
pub use error::{Error, Result};
pub use frames::{FrozenFrames, MonitorFrame};
pub use geometry::Rect;
pub use history::{CaptureRecord, HistoryStore, ListFilter, NewCapture, PurgePolicy};
pub use hotkeys::{AfterCapture, HotkeyAction, HotkeyBinding};
pub use mode::CaptureMode;
pub use output::ImageFormat;
pub use settings::{Settings, SettingsStore};
```

- [ ] **Step 2: Full local verification**

Run:
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
Expected: no formatting diff, no clippy warnings, and every test passes (62, plus 1 ignored; 61 on Windows, where the Unix permission test is skipped).

- [ ] **Step 3: Commit**

```bash
git add crates README.md
git commit -m "feat(core): Re-export the public snapjaw-core API

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 4: CI on all three OSes (needs owner approval to push)**

Pushing publishes the branch to GitHub, so **ask the owner before pushing**. Once approved:
```bash
git push -u origin HEAD
gh run watch --exit-status
```
Expected: the `macos-latest`, `windows-latest` and `ubuntu-latest` jobs all pass.

If the Linux job fails on missing system libraries, add the exact package named in the error to the `apt-get install` line. Commit as `ci: Add missing Linux build dependency`, then push again (with approval).
