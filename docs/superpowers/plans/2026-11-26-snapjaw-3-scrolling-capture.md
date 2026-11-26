# SnapJaw 3 — Scrolling Capture Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A "Scrolling capture" hotkey (also in the tray and CLI) lets the user drag over an area of the **live** screen. SnapJaw then scrolls that area with synthetic wheel events, grabs it after every step, stitches the frames into one tall image (fixed headers and footers kept once), and stops at the end of the content, at a 30 000 px cap, or when the user presses Stop or Esc in a small floating control. The result goes through the normal after-capture path (editor, instant, preview) with mode `scrolling`, the usual file name and a history entry.

**Architecture:** All image logic is pure and lives in `snapjaw-core`: `stitch` (row fingerprints, offset matching, header/footer bands, stop conditions, final image) and `scroll_pace` (wheel clicks per step, wait-for-redraw timing), tested with synthetic images only. `XcapSource::grab_area` grabs one area on one monitor. The app adds `scrolling.rs`: a worker-thread loop (`enigo` scroll → settle → grab → stitch) with a shared `ScrollControl` (stop/cancel request + progress), a content-protected floating control window (`scroll.html`), and a temporary global Esc shortcut. `flow.rs` routes the ScrollingCapture action through the existing overlay (freeze is always off for it: `Settings::effective_freeze`) and hands the selection to `scrolling::run`, which ends in `flow::deliver_capture`. macOS Accessibility is checked with a guided dialog before anything is shown; Linux Wayland gets a clear message.

**Tech Stack:** as 1c (Tauri 2.12 + approved plugins, Svelte 5 runes, TypeScript, vitest) plus `enigo` 0.6.1 (MIT, approved for phase 3).

**Spec:** `docs/superpowers/specs/2026-11-26-snapjaw-design.md` §1 (platforms), §2 (mode table: "Scrolling — no freeze"), §8 phase 3, §9 (`enigo`) · **Before this:** 1a, 1b, 1c (all landed on `feat/app-shell`) · **Independent of:** `2026-11-26-snapjaw-2-tools.md` (see "Assumed from phase 2").

## Global Constraints

- **Toolchain:** rustc ≥ 1.90. Run every cargo command as `PATH="$HOME/.cargo/bin:$PATH" cargo …` (the owner's default `PATH` resolves an older Homebrew rustc). Below, `cargo` always means that form.
- **Build order:** `pnpm build` before any workspace cargo command (the Tauri crate embeds `ui/dist`). Keep `svelte({ configFile })` in `vite.config.ts`.
- **Dependencies:** only those approved (spec §9): Rust `tauri` 2 + `tauri-build`, the plugins global-shortcut, clipboard-manager, autostart, notification, single-instance, dialog; `xcap`, `image` (png/jpeg/webp), `rusqlite` (bundled), `serde`/`serde_json`, `thiserror`, `tracing`, `tracing-subscriber`, `chrono`, `objc2` + `objc2-*`, `windows`, `tempfile` (dev), and **`enigo` (phase 3, pinned `0.6.1`, MIT)**. JS: `svelte` 5, `vite`, `typescript`, `@sveltejs/vite-plugin-svelte`, `@tauri-apps/api` 2, `@tauri-apps/cli` 2, JS bindings of approved plugins, `vitest`. Anything else: stop and ask. No `svelte-check`: logic lives in `.ts` modules checked by `pnpm check` (tsc) and tested by vitest; `.svelte` files stay thin.
- **Privacy:** no network. Logs never contain pixels, OCR text, notes, app names, window titles, file names or paths. Scrolling logs only frame counts, heights, durations, step kinds and request kinds. `enigo` logs through the `log` crate, which SnapJaw does not forward (no `tracing-log`), so its debug output (pointer coordinates) never reaches the log file. Error strings shown to the user carry no paths.
- **IPC least privilege:** every new `#[tauri::command]` is added to `app/src/command_list.rs` and to `generate_handler!` in `app/src/lib.rs`, and granted (`allow-<name-with-dashes>`) only in the capability file of the window that calls it. `app/src/acl_tests.rs` enforces this; new capability files are added to its `CAPABILITIES` list.
- **CSP:** unchanged (`default-src 'self'; img-src 'self' data: snapjaw: http://snapjaw.localhost; connect-src ipc: http://ipc.localhost snapjaw: http://snapjaw.localhost; style-src 'self' 'unsafe-inline'`).
- **Windows creation:** IPC commands that create or destroy windows are `async`. (This plan creates the control window only from the capture worker thread, never from a command.)
- **Save folder:** a folder picked during a save becomes the save folder (`flow::remember_folder`). Scrolling capture delivers through `flow::deliver_capture`, which already does this; do not add another save path.
- **UI text:** English, from `ui/src/lib/i18n/*.en.ts` via `t(key)`. CSS uses logical properties only; `ui/src/lib/logical-css.test.ts` fails on physical ones (this plan adds the `scroll` folder to it).
- **OWNER RUN:** steps marked **OWNER RUN** need a live desktop. Implementers never launch the app (`pnpm tauri dev`, the built binary without `--help`, live tests), never run `scripts/dev-bundle.sh`, and never write to `target/debug/bundle`. Stop there, hand the exact command and checklist to the controller, continue with the owner's result.
- **Before every commit:** `pnpm check && pnpm test && pnpm build`, then `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.
- **Commits:** conventional commits ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never push. Never skip hooks.

## Assumed from 1a–1c (on the branch)

Read these before starting; if one differs, stop and report:

- `crates/snapjaw-core/src/lib.rs` declares modules `capture … output, settings` and ends with `pub use settings::{Settings, SettingsStore};`.
- `crates/snapjaw-core/src/capture.rs`: private `fn cap_err(e: xcap::XCapError) -> Error`, `pub struct XcapSource;`, `impl ScreenSource for XcapSource`, `pub fn window_at(…)` directly followed by the doc comment `/// Real OS capture through the \`xcap\` crate.`; tests module ends with `grab_parallel_reports_errors_and_empty_input`.
- `crates/snapjaw-core/src/mode.rs` has `CaptureMode::Scrolling`; `settings.rs` `Settings::effective_freeze` returns `false` for `HotkeyAction::ScrollingCapture`; `hotkeys.rs` default binding for `ScrollingCapture` is unbound (`None`) — this plan keeps it unbound.
- `app/src/flow.rs`: `FlowError { Core, Tauri }`; private `start`, `finish` (destructures `Session { action, frozen, frames, windows, frontmost_app, started_at, .. }` and then `let result = (|| {`), private `fn end`, private `fn deliver_capture(app, settings, action, composed: Composed, at)`, `pub fn toast`, `pub fn remember_folder`.
- `app/src/session.rs`: `Composed { image, mode, app }`, `Selection::{Areas { rects }, Window { id }, Screen { monitor_id }, AllScreens}`, `OverlayInit { …, multi, magnifier_zoom }`, test helper `fn session(overlay, frozen) -> Session` and test `frame_urls_round_trip`.
- `app/src/overlay.rs`: `pub fn place(window: &WebviewWindow, bounds: Rect, units: Units) -> tauri::Result<()>`.
- `app/src/permissions.rs`: `ensure_screen_capture`, `PermissionStatus { required, screen_recording, accessibility }`, `PermissionKind`, `status()`, `pane_url`, `open_pane` (macOS: `if kind == PermissionKind::ScreenRecording { … CGRequestScreenCaptureAccess … }`), private `accessibility_trusted()` (macOS), test `panes_and_kinds`.
- `app/src/registration.rs` `implemented()` lists the four capture modes + `OpenLast`, with `OpenHistory => HISTORY_WINDOW_READY`; `tray.rs` `CAPTURES: [(&str, &str, HotkeyAction); 4]`; `cli.rs` `capture_action` maps `region|window|screen|all-screens|all`.
- `app/src/lib.rs` `generate_handler![…]` ends with `ocr::ocr_recognize,`; `setup` has `app.manage(preview::Preview::default());`.
- `ui/src/lib/page.ts` `boot(component)`; `ui/src/lib/i18n/index.ts` spreads `{ ...common, ...editor, ...preview, ...settings, ...welcome }`; `ui/src/settings/hotkeys.ts` exports `isCaptureAction`; `ui/src/settings/Hotkeys.svelte` freeze cell starts `{#if capture}`; `vite.config.ts` `pages = ['overlay', 'editor', 'preview', 'settings', 'welcome']`.

## Assumed from phase 2

**Nothing.** Phase 3 uses no phase-2 code. Phase 2 edits some of the same files; whichever plan lands second re-applies its edits to the moved anchors (the edits are additive):

| File | Phase 3 adds | Likely phase-2 overlap |
|---|---|---|
| `app/Cargo.toml` | `enigo = "0.6.1"` | `windows` crate / `objc2-vision` lines |
| `app/src/registration.rs` | `ScrollingCapture` in `implemented()` | OCR, colour picker, ruler, pin |
| `app/src/tray.rs` | 5th `CAPTURES` entry | tool entries (array length changes) |
| `app/src/cli.rs` | `scrolling` mode | `ocr`, `pick-color`, … |
| `app/src/flow.rs` | scrolling branch in `start`/`finish`, two `FlowError` variants, `pub(crate)` on `end`/`deliver_capture` | tool branches in `finish` |
| `app/src/session.rs` | `OverlayInit::scrolling` | an overlay tool field |
| `app/src/lib.rs`, `command_list.rs`, `acl_tests.rs` | 3 commands, 1 capability | pin/OCR commands and capabilities |
| `ui/src/overlay/{types.ts,Overlay.svelte}` | `scrolling` hint | tool overlays |
| `ui/src/lib/i18n/index.ts`, `vite.config.ts` | `scroll` strings and page | `pin` strings and page |

## Approval needed

**None.** `enigo` is approved for phase 3 (spec §9). Pinned to `0.6.1` (current stable on crates.io, `license: MIT`, `rust-version: 1.85` ≤ our 1.90; checked 2026-11-26 with `cargo info enigo`). Its transitive dependencies are covered by the approval (spec §9 last paragraph); Task 3 Step 2 lists them with licenses so the controller can see them. On Linux, `enigo`'s default `x11rb` backend links the system `libxkbcommon` (CI installs `libxkbcommon-dev`). The optional `wayland` / `libei_*` features are **not** enabled (they would pull `tokio`/`ashpd` etc. and need a new approval).

## File structure

```
crates/snapjaw-core/src/stitch.rs        # Stitcher, Step, Bands, StitchOptions, same_content   (T1)
crates/snapjaw-core/src/scroll_pace.rs   # ScrollPacer (clicks per step), Settle (redraw wait)  (T2)
crates/snapjaw-core/src/capture.rs       # + offset_in, XcapSource::grab_area                   (T2)
crates/snapjaw-core/src/lib.rs           # + modules, re-exports                                (T1, T2)
app/Cargo.toml                           # + enigo 0.6.1                                        (T3)
app/src/permissions.rs                   # + ensure_scrolling, is_wayland, Accessibility dialog (T3)
.github/workflows/ci.yml                 # + libxkbcommon-dev                                   (T3)
app/src/scrolling.rs                     # loop, ScrollControl, control window, Esc, commands   (T4)
app/src/flow.rs                          # FlowError variants, pub(crate) (T4); routing (T5)
app/src/lib.rs, command_list.rs, acl_tests.rs, capabilities/scroll.json                        (T4)
app/src/session.rs, registration.rs, tray.rs, cli.rs                                           (T5)
ui/scroll.html, ui/src/scroll/{main.ts,api.ts,progress.ts,progress.test.ts,ScrollControl.svelte} (T6)
ui/src/lib/i18n/{scroll.en.ts,index.ts,settings.en.ts}, ui/src/lib/logical-css.test.ts          (T6)
ui/src/overlay/{types.ts,Overlay.svelte}, ui/src/settings/{hotkeys.ts,hotkeys.test.ts,Hotkeys.svelte} (T6)
vite.config.ts                                                                                  (T6)
README.md                                                                                       (T7)
```

## Batching

The owner wants speed: run each batch's tasks back to back (one implementer per task, reviews between tasks as usual), and only stop for the owner at the end of a batch.

| Batch | Tasks | Why together | Ends with |
|---|---|---|---|
| A | 1, 2 | Pure core logic, no app changes | `cargo test -p snapjaw-core` green; no owner action |
| B | 3, 4, 5 | App backend: dependency + permissions, the loop, the wiring | Full pre-commit suite green; no owner action (UI page missing until T6) |
| C | 6, 7 | UI control + settings, docs, then the live check | **OWNER RUN** on macOS (Task 7 Step 3), optional Windows run (Step 4) |

---
### Task 1: Frame stitching (core)

**Files:**
- Create: `crates/snapjaw-core/src/stitch.rs`
- Modify: `crates/snapjaw-core/src/lib.rs`

**Interfaces:**
- Produces (`snapjaw_core::stitch`):
  - `pub const DEFAULT_MAX_HEIGHT: u32 = 30_000; pub const DEFAULT_MAX_FRAMES: u32 = 400;`
  - `pub struct StitchOptions { pub max_height: u32, pub max_frames: u32, pub tolerance: f32, pub min_overlap: u32, pub still_frames_to_end: u32 }` + `Default` (30 000, 400, 6.0, 16, 2)
  - `pub enum Step { Moved { offset: u32, added: u32 }, Still, End, Full, Lost }` + `Step::is_final(self) -> bool` (End | Full)
  - `pub struct Bands { pub header: u32, pub footer: u32 }`
  - `pub struct Stitcher` with `new(first: RgbaImage, opts: StitchOptions) -> Self`, `push(&mut self, frame: RgbaImage) -> Step`, `frames(&self) -> u32` (first included), `height(&self) -> u32`, `bands(&self) -> Option<Bands>`, `band_height(&self) -> u32`, `finish(self) -> RgbaImage`
  - `pub fn same_content(a: &RgbaImage, b: &RgbaImage, tolerance: f32) -> bool`
  - re-export `snapjaw_core::{StitchOptions, Stitcher}`
- Consumed by: Task 2 (`Step` in the pacer), Task 4 (the loop).

**How it works (for reviewers):** each row becomes a 64-bin luminance fingerprint. For a new frame, rows equal to the previous frame at offset 0 from the top and bottom are candidate header/footer rows; the first pair that moves locks them as `Bands`. Between the bands, every offset `0..=band−min_overlap` is scored as the mean fingerprint distance over overlapping rows that are not flat (plain background says nothing about the offset); a score above `tolerance` is rejected early. Offset 0 is "still"; no acceptable offset is "lost" (the frame is ignored). Ties prefer the offset nearest the previous one (repeating list rows). The result is header (first frame) + band of the first frame + `offset` new rows per moved frame + footer (last frame). Rows mistaken for a header or footer (blank page margins) are still stitched exactly: content only enters the band from below and leaves at the top, and every content row passes through the appended slice exactly once (tested).

- [ ] **Step 1: Write the failing tests**

In `crates/snapjaw-core/src/lib.rs` add the module and the re-export:
```rust
pub mod settings;
pub mod stitch;
```
(replacing the line `pub mod settings;`), and after `pub use settings::{Settings, SettingsStore};` add:
```rust
pub use stitch::{StitchOptions, Stitcher};
```

Create `crates/snapjaw-core/src/stitch.rs` with only the tests:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const W: u32 = 160;

    /// Deterministic pseudo-random number for (x, y, seed).
    fn hash(x: u32, y: u32, seed: u32) -> u32 {
        let mut v = x.wrapping_mul(0x9E37_79B1)
            ^ y.wrapping_mul(0x85EB_CA77)
            ^ seed.wrapping_mul(0xC2B2_AE3D);
        v ^= v >> 15;
        v = v.wrapping_mul(0x2C1B_3C6D);
        v ^= v >> 12;
        v
    }

    /// A page that looks like text: blocks of "words" on lines, blank gaps
    /// between paragraphs, and `blank_top` empty rows first.
    fn page(height: u32, blank_top: u32) -> RgbaImage {
        RgbaImage::from_fn(W, height, |x, y| {
            if y < blank_top || (y / 40) % 5 == 4 {
                return Rgba([255, 255, 255, 255]);
            }
            let v = hash(x / 5, y / 2, 7) % 256;
            let ink = if v < 110 { 30 } else { 250 };
            Rgba([ink, ink, (ink as u32 + y % 7) as u8, 255])
        })
    }

    fn solid_band(height: u32, seed: u32) -> RgbaImage {
        RgbaImage::from_fn(W, height, |x, y| {
            let v = (hash(x / 8, y / 3, seed) % 200) as u8;
            Rgba([v, 40, 255 - v, 255])
        })
    }

    /// Stack images vertically.
    fn stack(parts: &[&RgbaImage]) -> RgbaImage {
        let h = parts.iter().map(|p| p.height()).sum();
        let mut out = RgbaImage::new(W, h);
        let mut y = 0;
        for p in parts {
            image::imageops::replace(&mut out, *p, 0, i64::from(y));
            y += p.height();
        }
        out
    }

    fn rows(img: &RgbaImage, from: u32, count: u32) -> RgbaImage {
        image::imageops::crop_imm(img, 0, from, W, count).to_image()
    }

    /// The viewport at scroll position `pos`: header, `band` rows of `page`, footer.
    fn frame(
        page: &RgbaImage,
        header: &RgbaImage,
        footer: &RgbaImage,
        band: u32,
        pos: u32,
    ) -> RgbaImage {
        stack(&[header, &rows(page, pos, band), footer])
    }

    fn opts() -> StitchOptions {
        StitchOptions::default()
    }

    #[test]
    fn stitches_frames_back_into_the_page_with_header_and_footer_once() {
        let page = page(900, 0);
        let header = solid_band(24, 1);
        let footer = solid_band(16, 2);
        let band = 200;
        let positions = [0, 70, 165, 166, 260, 380, 500, 610, 700];
        let mut s = Stitcher::new(frame(&page, &header, &footer, band, 0), opts());
        let mut steps = Vec::new();
        for pos in &positions[1..] {
            steps.push(s.push(frame(&page, &header, &footer, band, *pos)));
        }
        assert_eq!(
            steps[0],
            Step::Moved {
                offset: 70,
                added: 70
            }
        );
        assert_eq!(
            steps[2],
            Step::Moved {
                offset: 1,
                added: 1
            }
        );
        assert_eq!(
            s.bands(),
            Some(Bands {
                header: 24,
                footer: 16
            })
        );
        // The bottom of the page: two frames without movement end the capture.
        assert_eq!(
            s.push(frame(&page, &header, &footer, band, 700)),
            Step::Still
        );
        assert_eq!(s.push(frame(&page, &header, &footer, band, 700)), Step::End);
        assert_eq!(
            s.push(frame(&page, &header, &footer, band, 700)),
            Step::Full
        );
        assert_eq!(s.frames(), positions.len() as u32 + 2);
        let expected = stack(&[&header, &rows(&page, 0, 700 + band), &footer]);
        assert_eq!(s.height(), expected.height());
        assert!(
            s.finish() == expected,
            "stitched image differs from the page"
        );
    }

    #[test]
    fn works_without_fixed_bands() {
        let page = page(600, 0);
        let empty = RgbaImage::new(W, 0);
        let band = 180;
        let mut s = Stitcher::new(frame(&page, &empty, &empty, band, 0), opts());
        for pos in [90, 180, 260, 345, 420] {
            assert!(matches!(
                s.push(frame(&page, &empty, &empty, band, pos)),
                Step::Moved { .. }
            ));
        }
        assert_eq!(
            s.bands(),
            Some(Bands {
                header: 0,
                footer: 0
            })
        );
        assert!(s.finish() == rows(&page, 0, 420 + band));
    }

    #[test]
    fn a_blank_page_top_mistaken_for_header_still_stitches_exactly() {
        let page = page(700, 60);
        let header = solid_band(20, 3);
        let empty = RgbaImage::new(W, 0);
        let band = 220;
        let mut s = Stitcher::new(frame(&page, &header, &empty, band, 0), opts());
        for pos in [30, 120, 250, 380, 480] {
            assert!(matches!(
                s.push(frame(&page, &header, &empty, band, pos)),
                Step::Moved { .. }
            ));
        }
        // 20 header rows plus 30 blank rows that matched at offset 0.
        assert_eq!(s.bands().unwrap().header, 50);
        assert!(s.finish() == stack(&[&header, &rows(&page, 0, 480 + band)]));
    }

    #[test]
    fn tolerates_noise_and_anti_aliasing() {
        let page = page(800, 0);
        let header = solid_band(20, 4);
        let footer = solid_band(20, 5);
        let band = 200;
        let noisy = |img: RgbaImage, seed: u32| {
            let mut img = img;
            for (x, y, px) in img.enumerate_pixels_mut() {
                let n = (hash(x, y, seed) % 7) as i16 - 3;
                for c in 0..3 {
                    px[c] = (i16::from(px[c]) + n).clamp(0, 255) as u8;
                }
            }
            img
        };
        let positions = [0u32, 80, 170, 260, 350, 450, 560];
        let mut s = Stitcher::new(noisy(frame(&page, &header, &footer, band, 0), 0), opts());
        for (i, pos) in positions.iter().enumerate().skip(1) {
            let step = s.push(noisy(frame(&page, &header, &footer, band, *pos), i as u32));
            let moved = pos - positions[i - 1];
            assert_eq!(
                step,
                Step::Moved {
                    offset: moved,
                    added: moved
                },
                "frame {i}"
            );
        }
        assert_eq!(s.finish().height(), 20 + 560 + band + 20);
    }

    #[test]
    fn a_frame_without_overlap_is_lost_and_ignored() {
        let page = page(2000, 0);
        let empty = RgbaImage::new(W, 0);
        let band = 150;
        let mut s = Stitcher::new(frame(&page, &empty, &empty, band, 0), opts());
        assert!(matches!(
            s.push(frame(&page, &empty, &empty, band, 60)),
            Step::Moved { .. }
        ));
        assert_eq!(s.push(frame(&page, &empty, &empty, band, 900)), Step::Lost);
        assert_eq!(s.push(RgbaImage::new(W + 1, band)), Step::Lost);
        assert_eq!(s.frames(), 2);
        assert!(s.finish() == rows(&page, 0, 60 + band));
    }

    #[test]
    fn stops_at_the_height_cap() {
        let page = page(1000, 0);
        let empty = RgbaImage::new(W, 0);
        let band = 200;
        let o = StitchOptions {
            max_height: 330,
            ..opts()
        };
        let mut s = Stitcher::new(frame(&page, &empty, &empty, band, 0), o);
        assert_eq!(
            s.push(frame(&page, &empty, &empty, band, 100)),
            Step::Moved {
                offset: 100,
                added: 100
            }
        );
        assert_eq!(s.push(frame(&page, &empty, &empty, band, 200)), Step::Full);
        assert_eq!(s.push(frame(&page, &empty, &empty, band, 300)), Step::Full);
        let out = s.finish();
        assert_eq!(out.height(), 330);
        assert!(out == rows(&page, 0, 330));
    }

    #[test]
    fn stops_at_the_frame_cap() {
        let page = page(1000, 0);
        let empty = RgbaImage::new(W, 0);
        let o = StitchOptions {
            max_frames: 2,
            ..opts()
        };
        let mut s = Stitcher::new(frame(&page, &empty, &empty, 200, 0), o);
        assert!(matches!(
            s.push(frame(&page, &empty, &empty, 200, 50)),
            Step::Moved { .. }
        ));
        assert_eq!(s.push(frame(&page, &empty, &empty, 200, 100)), Step::Full);
        assert_eq!(s.finish().height(), 300);
    }

    #[test]
    fn nothing_moves_returns_the_frame() {
        let page = page(400, 0);
        let empty = RgbaImage::new(W, 0);
        let f = frame(&page, &empty, &empty, 200, 0);
        let mut s = Stitcher::new(f.clone(), opts());
        assert_eq!(s.push(f.clone()), Step::Still);
        assert_eq!(s.push(f.clone()), Step::End);
        assert_eq!(s.bands(), None);
        assert!(s.finish() == f);
    }

    #[test]
    fn a_blinking_caret_is_not_movement() {
        let page = page(400, 0);
        let empty = RgbaImage::new(W, 0);
        let a = frame(&page, &empty, &empty, 200, 0);
        let mut b = a.clone();
        for y in 100..112 {
            for x in 0..40 {
                b.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        let mut s = Stitcher::new(a, opts());
        assert_eq!(s.push(b), Step::Still);
    }

    #[test]
    fn same_content_ignores_noise_but_not_scrolling() {
        let page = page(400, 0);
        let empty = RgbaImage::new(W, 0);
        let a = frame(&page, &empty, &empty, 200, 0);
        let mut b = a.clone();
        b.put_pixel(3, 3, Rgba([0, 0, 0, 255]));
        assert!(same_content(&a, &b, 6.0));
        assert!(!same_content(
            &a,
            &frame(&page, &empty, &empty, 200, 10),
            6.0
        ));
        assert!(!same_content(&a, &RgbaImage::new(W, 10), 6.0));
    }

    #[test]
    fn narrow_and_empty_frames_do_not_panic() {
        let narrow = RgbaImage::from_fn(5, 50, |_, y| Rgba([(y * 5) as u8, 0, 0, 255]));
        let mut s = Stitcher::new(narrow.clone(), opts());
        let _ = s.push(narrow);
        let mut e = Stitcher::new(RgbaImage::new(0, 0), opts());
        assert_eq!(e.push(RgbaImage::new(0, 0)), Step::Lost);
        assert_eq!(e.finish().dimensions(), (0, 0));
    }
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p snapjaw-core --lib stitch`
Expected: compile errors such as `cannot find struct, variant or union type \`Stitcher\``, `cannot find type \`StitchOptions\``.

- [ ] **Step 3: Implement**

Insert this above the `#[cfg(test)]` line of `crates/snapjaw-core/src/stitch.rs`:
```rust
//! Scrolling capture: join frames of one screen area, grabbed while its content
//! scrolls, into one tall image (spec §8, phase 3). Pure: no OS calls.
//!
//! Every row of a frame is reduced to a fingerprint: the average luminance of
//! `BINS` equal column groups. Two consecutive frames are matched by trying each
//! vertical offset and comparing the fingerprints of the rows that overlap; small
//! noise and anti-aliasing stay under `StitchOptions::tolerance`. Rows that did not
//! change at the top and bottom of the first pair that moved are the fixed header
//! and footer: the header is taken from the first frame, the footer from the last,
//! and only the band between them is stitched, so both appear once.

use image::RgbaImage;

/// Column groups per row fingerprint.
const BINS: usize = 64;
/// A row whose bins differ by less than this is flat (plain background). Flat
/// rows say nothing about the offset and are not scored.
const FLAT_CONTRAST: u8 = 12;
/// Scores this close count as a tie; the offset nearest the previous one wins.
const TIE: f32 = 0.25;

type Print = [u8; BINS];

/// Default cap on the stitched height, in image pixels.
pub const DEFAULT_MAX_HEIGHT: u32 = 30_000;
/// Default cap on the number of frames after the first.
pub const DEFAULT_MAX_FRAMES: u32 = 400;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StitchOptions {
    /// The result is never taller than this (image pixels).
    pub max_height: u32,
    /// Frames accepted after the first before the capture ends.
    pub max_frames: u32,
    /// Mean luminance difference per fingerprint bin (0–255) under which two rows
    /// count as the same row.
    pub tolerance: f32,
    /// Fewest non-flat overlapping rows that make an offset trustworthy.
    pub min_overlap: u32,
    /// Frames in a row without movement that mean the end was reached.
    pub still_frames_to_end: u32,
}

impl Default for StitchOptions {
    fn default() -> Self {
        Self {
            max_height: DEFAULT_MAX_HEIGHT,
            max_frames: DEFAULT_MAX_FRAMES,
            tolerance: 6.0,
            min_overlap: 16,
            still_frames_to_end: 2,
        }
    }
}

/// What one new frame did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The content moved up by `offset` rows; `added` new rows were appended
    /// (`added < offset` only when the height cap was reached).
    Moved { offset: u32, added: u32 },
    /// Same content as the previous frame (still rendering, or at the end).
    Still,
    /// `still_frames_to_end` frames in a row did not move: the end is reached.
    End,
    /// The height or frame cap was reached; the result is complete up to it.
    Full,
    /// The frame does not overlap the previous one (scrolled too far, the content
    /// changed, or the frame has another size). It was ignored.
    Lost,
}

impl Step {
    /// `End` and `Full` finish the capture.
    pub fn is_final(self) -> bool {
        matches!(self, Step::End | Step::Full)
    }
}

/// Rows that stay fixed while the content scrolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bands {
    pub header: u32,
    pub footer: u32,
}

pub struct Stitcher {
    opts: StitchOptions,
    width: u32,
    height: u32,
    /// The first frame: source of the header.
    first: RgbaImage,
    /// The last accepted frame (source of the footer) and its fingerprints.
    last: RgbaImage,
    last_prints: Vec<Print>,
    bands: Option<Bands>,
    /// Rows between header and footer, RGBA, `width * 4` bytes each.
    body: Vec<u8>,
    body_rows: u32,
    pushed: u32,
    still: u32,
    last_offset: Option<u32>,
    done: bool,
}

impl Stitcher {
    pub fn new(first: RgbaImage, opts: StitchOptions) -> Self {
        let (width, height) = first.dimensions();
        let last_prints = prints(&first);
        Self {
            opts,
            width,
            height,
            last: first.clone(),
            first,
            last_prints,
            bands: None,
            body: Vec::new(),
            body_rows: 0,
            pushed: 0,
            still: 0,
            last_offset: None,
            done: false,
        }
    }

    /// Frames taken so far, the first one included.
    pub fn frames(&self) -> u32 {
        self.pushed + 1
    }

    /// Height of the result so far (image pixels).
    pub fn height(&self) -> u32 {
        match self.bands {
            Some(b) => b.header + self.body_rows + b.footer,
            None => self.height,
        }
    }

    /// The fixed header and footer, once the content has moved.
    pub fn bands(&self) -> Option<Bands> {
        self.bands
    }

    /// Rows that scroll: the frame height without header and footer.
    pub fn band_height(&self) -> u32 {
        match self.bands {
            Some(b) => self.height - b.header - b.footer,
            None => self.height,
        }
    }

    /// Add the next frame. After `End` or `Full`, further frames return `Full`
    /// and are ignored.
    pub fn push(&mut self, frame: RgbaImage) -> Step {
        if self.done {
            return Step::Full;
        }
        if frame.dimensions() != (self.width, self.height) || self.width == 0 || self.height == 0 {
            return Step::Lost;
        }
        let prints = prints(&frame);
        let tol = self.row_tolerance();
        let min_overlap = self.opts.min_overlap as usize;
        let h = self.height as usize;

        let (top, bottom) = match self.bands {
            Some(b) => (b.header as usize, h - b.footer as usize),
            None => {
                let lead = (0..h)
                    .take_while(|&y| dist(&self.last_prints[y], &prints[y]) <= tol)
                    .count();
                let trail = (lead..h)
                    .rev()
                    .take_while(|&y| dist(&self.last_prints[y], &prints[y]) <= tol)
                    .count();
                (lead, h - trail)
            }
        };

        let found = if bottom - top < 2 * min_overlap {
            // Almost every row is unchanged: only a caret or spinner moved.
            (self.bands.is_none()).then_some(0)
        } else {
            best_offset(
                &self.last_prints,
                &prints,
                top,
                bottom,
                tol,
                self.opts.min_overlap,
                self.last_offset,
            )
        };

        let step = match found {
            None => return Step::Lost,
            Some(0) => {
                self.still += 1;
                self.last = frame;
                self.last_prints = prints;
                if self.still >= self.opts.still_frames_to_end {
                    self.done = true;
                    Step::End
                } else {
                    Step::Still
                }
            }
            Some(dy) => {
                self.still = 0;
                if self.bands.is_none() {
                    self.lock_bands(top as u32, (h - bottom) as u32);
                }
                let room = self.opts.max_height.saturating_sub(self.height());
                let added = dy.min(room);
                let start = bottom as u32 - dy;
                let stride = self.width as usize * 4;
                let raw = frame.as_raw();
                self.body.extend_from_slice(
                    &raw[start as usize * stride..(start + added) as usize * stride],
                );
                self.body_rows += added;
                self.last_offset = Some(dy);
                self.last = frame;
                self.last_prints = prints;
                if added < dy {
                    self.done = true;
                    return Step::Full;
                }
                Step::Moved { offset: dy, added }
            }
        };
        self.pushed += 1;
        if !step.is_final() && self.pushed >= self.opts.max_frames {
            self.done = true;
            return Step::Full;
        }
        step
    }

    /// The stitched image: header from the first frame, the stitched band, footer
    /// from the last frame. Without movement it is the last frame.
    pub fn finish(self) -> RgbaImage {
        let Some(b) = self.bands else {
            return self.last;
        };
        let stride = self.width as usize * 4;
        let mut out = Vec::with_capacity(stride * self.height() as usize);
        out.extend_from_slice(&self.first.as_raw()[..b.header as usize * stride]);
        out.extend_from_slice(&self.body);
        out.extend_from_slice(&self.last.as_raw()[(self.height - b.footer) as usize * stride..]);
        let rows = b.header + self.body_rows + b.footer;
        RgbaImage::from_raw(self.width, rows, out).expect("rows match the buffer")
    }

    fn lock_bands(&mut self, header: u32, footer: u32) {
        self.bands = Some(Bands { header, footer });
        let stride = self.width as usize * 4;
        let band = self.height - header - footer;
        let start = header as usize * stride;
        // Cap the first band too (a frame taller than `max_height`).
        let rows = band.min(self.opts.max_height.saturating_sub(header + footer));
        self.body
            .extend_from_slice(&self.first.as_raw()[start..start + rows as usize * stride]);
        self.body_rows = rows;
    }

    fn row_tolerance(&self) -> u32 {
        (self.opts.tolerance * BINS as f32).round() as u32
    }
}

/// `true` when two grabs of the same area show the same content (all but 1% of
/// rows within `tolerance`); used to wait until a scroll animation settles.
pub fn same_content(a: &RgbaImage, b: &RgbaImage, tolerance: f32) -> bool {
    if a.dimensions() != b.dimensions() {
        return false;
    }
    let tol = (tolerance * BINS as f32).round() as u32;
    let (pa, pb) = (prints(a), prints(b));
    let differing = pa.iter().zip(&pb).filter(|(x, y)| dist(x, y) > tol).count();
    differing * 100 <= pa.len()
}

/// Offset `dy` (rows the content moved up) that best maps `cur` onto `prev`
/// inside rows `top..bottom`, or `None` when no offset is trustworthy. `dy = 0`
/// means no movement.
fn best_offset(
    prev: &[Print],
    cur: &[Print],
    top: usize,
    bottom: usize,
    tol: u32,
    min_overlap: u32,
    hint: Option<u32>,
) -> Option<u32> {
    let prev_info = informative(prev, tol);
    let cur_info = informative(cur, tol);
    let band = bottom - top;
    let max_dy = band.checked_sub(min_overlap as usize)?;
    let mut best: Option<(u32, f32)> = None;
    for dy in 0..=max_dy {
        let n = band - dy;
        let limit = u64::from(tol) * n as u64;
        let mut acc: u64 = 0;
        let mut counted: u32 = 0;
        let mut rejected = false;
        for i in 0..n {
            let (c, p) = (top + i, top + dy + i);
            if !(cur_info[c] || prev_info[p]) {
                continue;
            }
            acc += u64::from(dist(&cur[c], &prev[p]));
            counted += 1;
            if acc > limit {
                rejected = true;
                break;
            }
        }
        if rejected || counted < min_overlap {
            continue;
        }
        let score = acc as f32 / (counted as f32 * BINS as f32);
        if score * BINS as f32 > tol as f32 {
            continue;
        }
        let dy = dy as u32;
        best = match best {
            None => Some((dy, score)),
            Some((_, s)) if score + TIE < s => Some((dy, score)),
            Some((b, s)) if (score - s).abs() <= TIE && closer(dy, b, hint) => {
                Some((dy, score.min(s)))
            }
            keep => keep,
        };
    }
    best.map(|(dy, _)| dy)
}

/// Is `a` a better tie-break than `b`? Nearest to the previous offset; without
/// one, the smaller offset.
fn closer(a: u32, b: u32, hint: Option<u32>) -> bool {
    match hint {
        Some(h) => a.abs_diff(h) < b.abs_diff(h),
        None => a < b,
    }
}

/// Rows worth scoring: not flat, or different from the row above.
fn informative(prints: &[Print], tol: u32) -> Vec<bool> {
    prints
        .iter()
        .enumerate()
        .map(|(y, p)| {
            let (lo, hi) = p
                .iter()
                .fold((u8::MAX, 0), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            hi - lo >= FLAT_CONTRAST || (y > 0 && dist(p, &prints[y - 1]) > tol)
        })
        .collect()
}

fn dist(a: &Print, b: &Print) -> u32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| u32::from(x.abs_diff(*y)))
        .sum()
}

fn prints(img: &RgbaImage) -> Vec<Print> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w == 0 {
        return vec![[0; BINS]; h];
    }
    let spans: Vec<(usize, usize)> = (0..BINS)
        .map(|i| {
            let start = (i * w / BINS).min(w - 1);
            (start, ((i + 1) * w / BINS).clamp(start + 1, w))
        })
        .collect();
    let raw = img.as_raw();
    let stride = w * 4;
    (0..h)
        .map(|y| {
            let row = &raw[y * stride..(y + 1) * stride];
            let mut p = [0u8; BINS];
            for (bin, &(s, e)) in p.iter_mut().zip(&spans) {
                let sum: u32 = row[s * 4..e * 4]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|px| {
                        (u32::from(px[0]) * 77 + u32::from(px[1]) * 150 + u32::from(px[2]) * 29)
                            >> 8
                    })
                    .sum();
                *bin = (sum / (e - s) as u32) as u8;
            }
            p
        })
        .collect()
}
```

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p snapjaw-core --lib stitch && cargo clippy -p snapjaw-core --all-targets -- -D warnings`
Expected: `test result: ok. 11 passed`; clippy clean. (If clippy suggests `as_chunks` the code already uses it; `as_chunks` is stable since Rust 1.88.)

- [ ] **Step 5: Commit**

Run the pre-commit suite, then:
```bash
git add crates/snapjaw-core/src/stitch.rs crates/snapjaw-core/src/lib.rs
git commit -m "feat(core): Add frame stitching for scrolling capture

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 2: Scroll pacing and single-area grabs (core)

**Files:**
- Create: `crates/snapjaw-core/src/scroll_pace.rs`
- Modify: `crates/snapjaw-core/src/capture.rs`, `crates/snapjaw-core/src/lib.rs`

**Interfaces:**
- Consumes: `stitch::Step` (Task 1).
- Produces:
  - `scroll_pace::ScrollPacer` — `new()` (1 click), `clicks(&self) -> u32`, `observe(&mut self, step: Step, band: u32)`: after a `Moved` step it aims the next step at half the band (`offset / clicks` px per click), at most doubling per step, clamped to `1..=MAX_CLICKS` (`pub const MAX_CLICKS: u32 = 15`); other steps keep the pace.
  - `scroll_pace::Settle` — `new()` (150 ms), `wait(&self) -> Duration`, `record(&mut self, rechecks: u32)` (−10 ms when calm, +40 ms per recheck, within `MIN_MS = 80`..`MAX_MS = 600`), consts `START_MS`, `MIN_MS`, `MAX_MS`, `RECHECK: Duration = 50 ms`, `MAX_RECHECKS: u32 = 6`.
  - `capture::offset_in(area: Rect, monitor: Rect) -> Option<(u32, u32)>` — area offset inside the monitor, `None` if empty or not fully inside.
  - `XcapSource::grab_area(&self, area: Rect) -> Result<RgbaImage>` — grabs one area (desktop units, inside one monitor) at native resolution via `xcap::Monitor::capture_region` (monitor-relative desktop units on every OS in xcap 0.9.10). Not on the `ScreenSource` trait (no fakes to update).
- Consumed by: Task 4.

- [ ] **Step 1: Write the failing tests**

In `crates/snapjaw-core/src/lib.rs` replace `pub mod output;` with:
```rust
pub mod output;
pub mod scroll_pace;
```

Create `crates/snapjaw-core/src/scroll_pace.rs` with only the tests:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn moved(offset: u32) -> Step {
        Step::Moved {
            offset,
            added: offset,
        }
    }

    #[test]
    fn pacer_grows_towards_half_the_band_at_most_doubling() {
        let mut p = ScrollPacer::new();
        assert_eq!(p.clicks(), 1);
        p.observe(moved(40), 1000); // 40 px per click; ideal 12
        assert_eq!(p.clicks(), 2);
        p.observe(moved(80), 1000);
        assert_eq!(p.clicks(), 4);
        p.observe(moved(160), 1000);
        assert_eq!(p.clicks(), 8);
        p.observe(moved(320), 1000);
        assert_eq!(p.clicks(), 12);
        p.observe(moved(480), 1000);
        assert_eq!(p.clicks(), 12, "steady at about half the band");
    }

    #[test]
    fn pacer_shrinks_after_a_big_step_and_clamps() {
        let mut p = ScrollPacer { clicks: 10 };
        p.observe(moved(900), 1000); // 90 px per click; ideal 5
        assert_eq!(p.clicks(), 5);
        p.observe(moved(900), 1000); // 180 px per click
        assert_eq!(p.clicks(), 2);
        p.observe(moved(900), 1000);
        assert_eq!(p.clicks(), 1, "never below one click");
        let mut p = ScrollPacer { clicks: 14 };
        p.observe(moved(14), 100_000);
        assert_eq!(p.clicks(), MAX_CLICKS);
    }

    #[test]
    fn pacer_ignores_steps_without_movement() {
        let mut p = ScrollPacer { clicks: 3 };
        for step in [Step::Still, Step::Lost, Step::End, Step::Full, moved(0)] {
            p.observe(step, 1000);
        }
        assert_eq!(p.clicks(), 3);
    }

    #[test]
    fn settle_speeds_up_when_calm_and_slows_down_when_animating() {
        let mut s = Settle::new();
        assert_eq!(s.wait(), Duration::from_millis(150));
        s.record(0);
        assert_eq!(s.wait(), Duration::from_millis(140));
        for _ in 0..20 {
            s.record(0);
        }
        assert_eq!(s.wait(), Duration::from_millis(u64::from(Settle::MIN_MS)));
        s.record(2);
        assert_eq!(s.wait(), Duration::from_millis(160));
        for _ in 0..20 {
            s.record(Settle::MAX_RECHECKS);
        }
        assert_eq!(s.wait(), Duration::from_millis(u64::from(Settle::MAX_MS)));
    }
}
```

In `crates/snapjaw-core/src/capture.rs`, inside `mod tests`, insert before `#[test]\n    fn grab_parallel_reports_errors_and_empty_input() {`:
```rust
    #[test]
    fn offset_in_needs_the_whole_area_on_the_monitor() {
        let monitor = Rect::new(-1440, 0, 1440, 900);
        assert_eq!(
            offset_in(Rect::new(-1400, 100, 200, 300), monitor),
            Some((40, 100))
        );
        assert_eq!(offset_in(monitor, monitor), Some((0, 0)));
        assert_eq!(offset_in(Rect::new(-100, 0, 200, 300), monitor), None);
        assert_eq!(offset_in(Rect::new(-1400, 100, 0, 300), monitor), None);
    }

```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p snapjaw-core --lib`
Expected: compile errors `cannot find type \`ScrollPacer\``, `cannot find function \`offset_in\``.

- [ ] **Step 3: Implement**

Insert above the `#[cfg(test)]` line of `crates/snapjaw-core/src/scroll_pace.rs`:
```rust
//! Pacing for scrolling capture: how far to scroll per step and how long to wait
//! for the page to redraw. Pure: the app measures, these decide.

use crate::stitch::Step;
use std::time::Duration;

/// Aim for the content to move this share of the scrolling band per step, so
/// consecutive frames overlap by about half.
const TARGET_SHARE: f64 = 0.5;
pub const MAX_CLICKS: u32 = 15;

/// Wheel clicks per step, adapted to how far one click moved the content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollPacer {
    clicks: u32,
}

impl Default for ScrollPacer {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollPacer {
    /// Starts with one click: the safest first step on any app.
    pub fn new() -> Self {
        Self { clicks: 1 }
    }

    pub fn clicks(&self) -> u32 {
        self.clicks
    }

    /// After a step of `self.clicks()` clicks: `band` is the height that scrolls
    /// (image pixels). Only `Moved` steps change the pace; it at most doubles
    /// per step.
    pub fn observe(&mut self, step: Step, band: u32) {
        let Step::Moved { offset, .. } = step else {
            return;
        };
        if offset == 0 {
            return;
        }
        let per_click = f64::from(offset) / f64::from(self.clicks);
        let ideal = (f64::from(band) * TARGET_SHARE / per_click).floor();
        let capped = ideal
            .min(f64::from(self.clicks * 2))
            .clamp(1.0, f64::from(MAX_CLICKS));
        self.clicks = capped as u32;
    }
}

/// How long to wait after a scroll before grabbing, adapted to the app: a page
/// still animating (two grabs differ) makes later waits longer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settle {
    wait_ms: u32,
}

impl Settle {
    pub const START_MS: u32 = 150;
    pub const MIN_MS: u32 = 80;
    pub const MAX_MS: u32 = 600;
    /// Pause between the two grabs that confirm the page stopped moving.
    pub const RECHECK: Duration = Duration::from_millis(50);
    /// Extra grabs before a still-moving page is taken as it is.
    pub const MAX_RECHECKS: u32 = 6;

    pub fn new() -> Self {
        Self {
            wait_ms: Self::START_MS,
        }
    }

    /// Wait after each scroll before the first grab.
    pub fn wait(&self) -> Duration {
        Duration::from_millis(u64::from(self.wait_ms))
    }

    /// `rechecks` extra grabs were needed before two grabs matched.
    pub fn record(&mut self, rechecks: u32) {
        self.wait_ms = if rechecks == 0 {
            self.wait_ms.saturating_sub(10).max(Self::MIN_MS)
        } else {
            (self.wait_ms + 40 * rechecks).min(Self::MAX_MS)
        };
    }
}

impl Default for Settle {
    fn default() -> Self {
        Self::new()
    }
}
```

In `crates/snapjaw-core/src/capture.rs`, insert directly above the line `/// Real OS capture through the \`xcap\` crate.`:
```rust
/// Offset of `area` inside `monitor` (both desktop units), or `None` when `area`
/// is empty or not completely inside.
pub fn offset_in(area: Rect, monitor: Rect) -> Option<(u32, u32)> {
    if area.is_empty() || area.intersect(&monitor) != Some(area) {
        return None;
    }
    Some(((area.x - monitor.x) as u32, (area.y - monitor.y) as u32))
}

```
and directly above `impl ScreenSource for XcapSource {`:
```rust
impl XcapSource {
    /// Grab `area` (desktop units, inside one monitor) at that monitor's native
    /// resolution. Scrolling capture grabs the same area after every step.
    pub fn grab_area(&self, area: Rect) -> Result<RgbaImage> {
        let cx = area.x + (area.width / 2) as i32;
        let cy = area.y + (area.height / 2) as i32;
        let monitor = xcap::Monitor::from_point(cx, cy).map_err(cap_err)?;
        let bounds = Rect::new(
            monitor.x().map_err(cap_err)?,
            monitor.y().map_err(cap_err)?,
            monitor.width().map_err(cap_err)?,
            monitor.height().map_err(cap_err)?,
        );
        let (x, y) = offset_in(area, bounds).ok_or(Error::OutsideScreens)?;
        monitor
            .capture_region(x, y, area.width, area.height)
            .map_err(cap_err)
    }
}

```

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p snapjaw-core --lib && cargo clippy -p snapjaw-core --all-targets -- -D warnings`
Expected: all core tests pass (4 new in `scroll_pace`, 1 new in `capture`); clippy clean.

- [ ] **Step 5: Commit**

Run the pre-commit suite, then:
```bash
git add crates/snapjaw-core/src/scroll_pace.rs crates/snapjaw-core/src/capture.rs crates/snapjaw-core/src/lib.rs
git commit -m "feat(core): Add scroll pacing and single-area grabs

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 3: `enigo`, Accessibility and Wayland checks (app)

**Files:**
- Modify: `app/Cargo.toml`, `Cargo.lock`, `app/src/permissions.rs`, `.github/workflows/ci.yml`

**Interfaces:**
- Produces (`crate::permissions`):
  - `pub fn ensure_scrolling(app: &AppHandle) -> bool` — macOS: `true` if `AXIsProcessTrusted`, else a blocking guided dialog ("Open System Settings" → lists SnapJaw in the Accessibility pane and opens it) and `false`. Linux: `false` + toast on a Wayland session. Windows: `true`. Call off the main thread.
  - `#[cfg(any(target_os = "linux", test))] pub fn is_wayland(session_type: Option<&str>, wayland_display: Option<&str>) -> bool` and `pub const WAYLAND_TEXT: &str`.
  - `open_pane(PermissionKind::Accessibility)` now also asks macOS to list SnapJaw (via `enigo::Enigo::new` with `open_prompt_to_get_permissions: true`, which calls `AXIsProcessTrustedWithOptions` with the prompt option) — the Settings → Permissions button gets this for free.
- Consumed by: Task 5 (`flow::start`).

- [ ] **Step 1: Add the dependency**

In `app/Cargo.toml`, after the `image = …` line under `[dependencies]`, add:
```toml
# Synthetic wheel events for scrolling capture (phase 3, approved 2026-11-26; MIT).
enigo = "0.6.1"
```

- [ ] **Step 2: Check what it brings in**

Run: `cargo tree -p enigo -e normal --target all --prefix none --format "{p} {l}" | sort -u`
Expected: `enigo v0.6.1 MIT` plus its dependencies; every license is MIT, Apache-2.0, BSD, Zlib, Unicode or a dual of these (e.g. `core-graphics`, `core-foundation`, `log`, `x11rb`, `xkbcommon`, `xkeysym`, `nom`, `windows`). If any other license appears, stop and report it to the controller (do not continue). Paste the list into the task report.

- [ ] **Step 3: Write the failing test**

In `app/src/permissions.rs`, inside `mod tests`, after the `panes_and_kinds` test add:
```rust

    #[test]
    fn wayland_is_detected_from_the_session() {
        assert!(is_wayland(Some("wayland"), None));
        assert!(is_wayland(Some("Wayland"), Some("")));
        assert!(!is_wayland(Some("x11"), Some("wayland-0")));
        assert!(is_wayland(None, Some("wayland-0")));
        assert!(is_wayland(Some(" "), Some("wayland-0")));
        assert!(!is_wayland(None, None));
        assert!(!is_wayland(None, Some("")));
        assert!(WAYLAND_TEXT.contains("X11"));
    }
```

Run: `pnpm build && cargo test -p snapjaw-app --lib permissions`
Expected: compile error `cannot find function \`is_wayland\``.

- [ ] **Step 4: Implement**

In `app/src/permissions.rs`:

1. Replace the first line `//! macOS Screen Recording permission. Other platforms need none.` with:
```rust
//! macOS Screen Recording and Accessibility permissions, and whether scrolling
//! capture can run on this system.
```

2. Insert directly above `/// What the settings and first-run windows show (spec §4 Permissions tab).`:
```rust
/// `true` when scrolling capture can run. On macOS without Accessibility
/// permission this shows a guided dialog (blocking; call off the main thread); on
/// a Linux Wayland session it shows a toast. Either way it returns `false`.
pub fn ensure_scrolling(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        if accessibility_trusted() {
            return true;
        }
        explain_accessibility_missing(app);
        false
    }
    #[cfg(target_os = "linux")]
    {
        let wayland = is_wayland(
            std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
            std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        );
        if wayland {
            tracing::info!("scrolling capture is not available on Wayland");
            crate::flow::toast(app, WAYLAND_TEXT);
        }
        !wayland
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = app;
        true
    }
}

#[cfg(any(target_os = "linux", test))]
pub const WAYLAND_TEXT: &str = "Scrolling capture needs an X11 session. On Wayland, apps cannot \
scroll other windows for you. Log in with an X11 (Xorg) session to use it.";

/// A Wayland session, where synthetic input cannot reach other apps' windows.
/// `XDG_SESSION_TYPE` decides; without it a set `WAYLAND_DISPLAY` does.
#[cfg(any(target_os = "linux", test))]
pub fn is_wayland(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    match session_type.map(str::trim).filter(|s| !s.is_empty()) {
        Some(kind) => kind.eq_ignore_ascii_case("wayland"),
        None => wayland_display.is_some_and(|d| !d.trim().is_empty()),
    }
}

#[cfg(target_os = "macos")]
fn explain_accessibility_missing(app: &AppHandle) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    tracing::info!("accessibility permission missing");
    let open = app
        .dialog()
        .message(
            "Scrolling capture needs Accessibility permission, so SnapJaw can scroll the \
             page for you.\n\n\
             Open System Settings → Privacy & Security → Accessibility, turn SnapJaw on, \
             then try again.",
        )
        .title("Accessibility permission")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Open System Settings".into(),
            "Cancel".into(),
        ))
        .blocking_show();
    if open {
        open_pane(PermissionKind::Accessibility);
    }
}

/// Lists SnapJaw in the Accessibility pane; the first time macOS also shows its
/// own prompt. `enigo` asks through `AXIsProcessTrustedWithOptions`.
#[cfg(target_os = "macos")]
fn request_accessibility() {
    let settings = enigo::Settings {
        open_prompt_to_get_permissions: true,
        ..enigo::Settings::default()
    };
    let _ = enigo::Enigo::new(&settings);
}
```

3. In `PermissionStatus`, change the doc line `/// Needed by scrolling capture (phase 3).` to `/// Needed by scrolling capture.`

4. In `open_pane`, replace
```rust
        if kind == PermissionKind::ScreenRecording {
            // Lists SnapJaw in the pane (the first time macOS also asks).
            let _ = objc2_core_graphics::CGRequestScreenCaptureAccess();
        }
```
with
```rust
        match kind {
            // Lists SnapJaw in the pane (the first time macOS also asks).
            PermissionKind::ScreenRecording => {
                let _ = objc2_core_graphics::CGRequestScreenCaptureAccess();
            }
            PermissionKind::Accessibility => request_accessibility(),
        }
```

In `.github/workflows/ci.yml`, in **both** "Linux system libraries" steps, change `build-essential curl wget file libssl-dev libxdo-dev \` to:
```yaml
            build-essential curl wget file libssl-dev libxdo-dev libxkbcommon-dev \
```
(`enigo`'s X11 backend links `libxkbcommon`; GTK's dev packages usually pull it in already, this makes it explicit.)

- [ ] **Step 5: Run the tests to see them pass**

Run: `cargo test -p snapjaw-app --lib permissions && cargo clippy --workspace --all-targets -- -D warnings`
Expected: `panes_and_kinds` and `wayland_is_detected_from_the_session` pass; clippy clean on macOS. (`is_wayland` only compiles on Linux and in tests; `ensure_scrolling` has a branch per OS — Windows and Linux are checked by CI.)

- [ ] **Step 6: Commit**

Run the pre-commit suite, then:
```bash
git add app/Cargo.toml Cargo.lock app/src/permissions.rs .github/workflows/ci.yml
git commit -m "feat(app): Check Accessibility and Wayland before scrolling capture

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 4: The scrolling capture loop, control state and commands (app)

**Files:**
- Create: `app/src/scrolling.rs`, `app/capabilities/scroll.json`
- Modify: `app/src/flow.rs`, `app/src/lib.rs`, `app/src/command_list.rs`, `app/src/acl_tests.rs`

**Interfaces:**
- Consumes: `Stitcher`, `Step`, `same_content`, `StitchOptions` (T1); `ScrollPacer`, `Settle`, `XcapSource::grab_area` (T2); `enigo` (T3); `overlay::place`, `Units`, `flow::{end, deliver_capture, toast}`, `session::{Composed, Selection}`.
- Produces (`crate::scrolling`):
  - `pub const LABEL: &str = "scroll-control"`, `pub const SIZE: (f64, f64) = (360.0, 52.0)` (logical), `pub const MIN_SIZE: u32 = 48`, `pub const LOST_TEXT: &str`
  - `pub enum Request { Run, Stop, Cancel }` (escalates only); `#[derive(Serialize)] pub struct Progress { frames: u32, height: u32, running: bool }` (camelCase JSON)
  - `#[derive(Default)] pub struct ScrollControl` (managed state): `begin()`, `request() -> Request`, `ask(Request)`, `progress() -> Progress`, `set_progress(Progress)`
  - `pub struct Job { area, monitor: Rect, settings: Settings, frontmost_app: Option<String>, started_at: DateTime<Local> }`, `Job::new(&Selection, monitors: &[Rect], Settings, Option<String>, DateTime<Local>) -> Result<Job, FlowError>`
  - `pub fn pick_area(&Selection, &[Rect]) -> Option<(Rect, Rect)>`, `pub fn control_position(area, monitor: Rect, size: (u32, u32), gap: i32) -> (i32, i32)`, `pub fn to_resolution(RgbaImage, area_width: u32, OutputResolution) -> RgbaImage`
  - `pub fn run(app: &AppHandle, job: Job) -> Result<(), FlowError>` — blocking, on the capture worker thread
  - IPC commands `scroll_progress() -> Progress`, `scroll_stop()`, `scroll_cancel()` (granted only to the `scroll-control` window)
  - Events to the control window: `scroll:start` (no payload), `scroll:progress` (`Progress`)
  - `flow::FlowError::Scrolling(&'static str)` (display: the text), `flow::FlowError::Input(String)` (display `scrolling failed: …`); `flow::end` and `flow::deliver_capture` become `pub(crate)`.
- Consumed by: Task 5 (`flow::finish`), Task 6 (UI).

**Behaviour of `run`:** reset `ScrollControl` → show the control (content-protected so it never appears in a grab; placed below/above the area, or over it at the bottom of the monitor when there is no room) → register a global `Esc` (→ Stop) → wait 150 ms for the overlay to leave → move the pointer to the area's centre (enigo absolute move on macOS/X11, which share xcap's desktop units; Tauri `set_cursor_position` relative to the control window on Windows, because enigo's absolute move only reaches the primary monitor there) → grab the first frame → loop while `Run`: scroll `pacer.clicks()` wheel clicks down, `settled_grab` (wait `settle.wait()`, then grab again every 50 ms until two grabs match, at most 6 rechecks), `stitcher.push`, `pacer.observe`, emit progress; break on `Lost` (toast `LOST_TEXT` later, keep what was stitched), `End`, `Full`, Stop or Cancel → release Esc, hide the control, `flow::end` (busy off) → Cancel: nothing delivered; otherwise scale to Standard 1× if that output resolution is set, then `flow::deliver_capture(…, HotkeyAction::ScrollingCapture, Composed { mode: CaptureMode::Scrolling, app: frontmost_app, … }, started_at)` (clipboard/save/history/editor exactly as other modes).

- [ ] **Step 1: Prepare `flow.rs`**

In `app/src/flow.rs`:
1. Replace
```rust
    #[error("window error: {0}")]
    Tauri(#[from] tauri::Error),
}
```
with
```rust
    #[error("window error: {0}")]
    Tauri(#[from] tauri::Error),
    /// Scrolling capture could not start; the text carries no paths or names.
    #[error("{0}")]
    Scrolling(&'static str),
    /// Synthetic scrolling (`enigo`) failed.
    #[error("scrolling failed: {0}")]
    Input(String),
}
```
2. Change `fn end(app: &AppHandle) {` to `pub(crate) fn end(app: &AppHandle) {`.
3. Change `fn deliver_capture(` to `pub(crate) fn deliver_capture(`.

- [ ] **Step 2: Write the failing tests**

In `app/src/lib.rs` add `pub mod scrolling;` after `pub mod reveal;`.

Create `app/src/scrolling.rs` with only the tests:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    const MAIN: Rect = Rect::new(0, 0, 1440, 900);
    const LEFT: Rect = Rect::new(-1920, 0, 1920, 1080);

    fn areas(rects: &[Rect]) -> Selection {
        Selection::Areas {
            rects: rects.to_vec(),
        }
    }

    #[test]
    fn pick_area_cuts_to_the_monitor_under_the_centre() {
        let monitors = [MAIN, LEFT];
        assert_eq!(
            pick_area(&areas(&[Rect::new(100, 100, 400, 600)]), &monitors),
            Some((Rect::new(100, 100, 400, 600), MAIN))
        );
        // Mostly on the left monitor: keep only that part.
        assert_eq!(
            pick_area(&areas(&[Rect::new(-500, 50, 600, 400)]), &monitors),
            Some((Rect::new(-500, 50, 500, 400), LEFT))
        );
        assert_eq!(
            pick_area(
                &areas(&[Rect::new(0, 0, 0, 0), Rect::new(10, 10, 100, 100)]),
                &monitors
            ),
            Some((Rect::new(10, 10, 100, 100), MAIN))
        );
    }

    #[test]
    fn pick_area_refuses_tiny_or_non_area_selections() {
        let monitors = [MAIN];
        assert_eq!(
            pick_area(&areas(&[Rect::new(0, 0, 400, 20)]), &monitors),
            None
        );
        assert_eq!(pick_area(&areas(&[]), &monitors), None);
        assert_eq!(pick_area(&Selection::Window { id: 3 }, &monitors), None);
        assert_eq!(
            pick_area(&areas(&[Rect::new(5000, 0, 400, 400)]), &monitors),
            None
        );
    }

    #[test]
    fn control_goes_below_then_above_then_inside() {
        let size = (360, 52);
        assert_eq!(
            control_position(Rect::new(100, 100, 600, 500), MAIN, size, 8),
            (340, 608)
        );
        assert_eq!(
            control_position(Rect::new(100, 300, 600, 590), MAIN, size, 8),
            (340, 240)
        );
        assert_eq!(control_position(MAIN, MAIN, size, 8), (1072, 840));
        // Kept on the monitor at its start edge.
        assert_eq!(
            control_position(Rect::new(-1900, 10, 100, 300), LEFT, size, 8),
            (-1912, 318)
        );
        // A monitor narrower than the control does not panic.
        assert_eq!(
            control_position(
                Rect::new(0, 0, 100, 100),
                Rect::new(0, 0, 200, 900),
                size,
                8
            ),
            (8, 108)
        );
    }

    #[test]
    fn standard_resolution_scales_down_to_desktop_units() {
        let native = RgbaImage::from_pixel(800, 3000, Rgba([1, 2, 3, 255]));
        let out = to_resolution(native.clone(), 400, OutputResolution::Standard);
        assert_eq!(out.dimensions(), (400, 1500));
        assert_eq!(
            to_resolution(native.clone(), 400, OutputResolution::Native).dimensions(),
            (800, 3000)
        );
        assert_eq!(
            to_resolution(native, 800, OutputResolution::Standard).dimensions(),
            (800, 3000)
        );
    }

    #[test]
    fn requests_only_escalate() {
        let c = ScrollControl::default();
        c.begin();
        assert_eq!(c.request(), Request::Run);
        assert!(c.progress().running);
        c.ask(Request::Stop);
        assert_eq!(c.request(), Request::Stop);
        c.ask(Request::Cancel);
        c.ask(Request::Stop);
        assert_eq!(c.request(), Request::Cancel);
        c.begin();
        assert_eq!(c.request(), Request::Run);
    }

    #[test]
    fn progress_serializes_for_the_control() {
        let json = serde_json::to_string(&Progress {
            frames: 3,
            height: 2400,
            running: true,
        })
        .unwrap();
        assert_eq!(json, r#"{"frames":3,"height":2400,"running":true}"#);
    }
}
```

Run: `pnpm build && cargo test -p snapjaw-app --lib scrolling`
Expected: compile errors `cannot find function \`pick_area\``, `cannot find type \`ScrollControl\``, ….

- [ ] **Step 3: Implement**

Insert above the `#[cfg(test)]` line of `app/src/scrolling.rs`:
```rust
//! Scrolling capture (spec §8, phase 3). After the user picks an area on the live
//! screen, SnapJaw scrolls it with synthetic wheel events (`enigo`), grabs the
//! area after each step and stitches the frames (`snapjaw_core::stitch`). A small
//! floating control shows progress; its Stop button or Esc ends the capture and
//! delivers what was stitched, Cancel discards it.

use crate::coords::Units;
use crate::flow::{self, FlowError};
use crate::overlay;
use crate::session::{Composed, Selection};
use crate::state::lock;
use chrono::{DateTime, Local};
use enigo::{Axis, Enigo, Mouse};
use image::RgbaImage;
use image::imageops::FilterType;
use serde::Serialize;
use snapjaw_core::capture::XcapSource;
use snapjaw_core::compose::OutputResolution;
use snapjaw_core::geometry::Rect;
use snapjaw_core::hotkeys::HotkeyAction;
use snapjaw_core::mode::CaptureMode;
use snapjaw_core::scroll_pace::{ScrollPacer, Settle};
use snapjaw_core::settings::Settings;
use snapjaw_core::stitch::{self, Step, StitchOptions, Stitcher};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

pub const LABEL: &str = "scroll-control";
/// Logical size of the floating control.
pub const SIZE: (f64, f64) = (360.0, 52.0);
/// Logical gap between the control and the area or the screen edge.
const GAP: f64 = 8.0;
/// Smallest area (desktop units) that can be stitched reliably.
pub const MIN_SIZE: u32 = 48;
/// Wait for the selection overlay to leave the screen before the first grab.
const OVERLAY_SETTLE: Duration = Duration::from_millis(150);

pub const LOST_TEXT: &str = "Scrolling capture stopped early: the content moved too far or \
changed between two frames. The part captured so far was kept.";

/// What the user asked the running capture to do. Later requests only escalate:
/// Run → Stop → Cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Request {
    Run = 0,
    Stop = 1,
    Cancel = 2,
}

/// Progress shown by the control window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub frames: u32,
    /// Height stitched so far, in image pixels.
    pub height: u32,
    pub running: bool,
}

/// Shared by the capture thread, the control window and the Esc shortcut.
#[derive(Default)]
pub struct ScrollControl {
    request: AtomicU8,
    progress: Mutex<Progress>,
}

impl ScrollControl {
    pub fn begin(&self) {
        self.request.store(Request::Run as u8, Ordering::SeqCst);
        *lock(&self.progress) = Progress {
            running: true,
            ..Progress::default()
        };
    }

    pub fn request(&self) -> Request {
        match self.request.load(Ordering::SeqCst) {
            0 => Request::Run,
            1 => Request::Stop,
            _ => Request::Cancel,
        }
    }

    /// Ask the capture to stop or cancel. Never downgrades a request.
    pub fn ask(&self, request: Request) {
        self.request.fetch_max(request as u8, Ordering::SeqCst);
    }

    pub fn progress(&self) -> Progress {
        *lock(&self.progress)
    }

    pub fn set_progress(&self, progress: Progress) {
        *lock(&self.progress) = progress;
    }
}

/// One scrolling capture, ready to run.
pub struct Job {
    /// The area to scroll and grab (desktop units, on one monitor).
    pub area: Rect,
    /// That monitor's bounds.
    pub monitor: Rect,
    pub settings: Settings,
    pub frontmost_app: Option<String>,
    pub started_at: DateTime<Local>,
}

impl Job {
    pub fn new(
        selection: &Selection,
        monitors: &[Rect],
        settings: Settings,
        frontmost_app: Option<String>,
        started_at: DateTime<Local>,
    ) -> Result<Job, FlowError> {
        let (area, monitor) = pick_area(selection, monitors)
            .ok_or(FlowError::Scrolling("the area is too small to scroll"))?;
        Ok(Job {
            area,
            monitor,
            settings,
            frontmost_app,
            started_at,
        })
    }
}

fn centre(r: Rect) -> (i32, i32) {
    (r.x + (r.width / 2) as i32, r.y + (r.height / 2) as i32)
}

/// The area to scroll: the first non-empty rectangle, cut to the monitor under
/// its centre, with that monitor. `None` when nothing usable is left.
pub fn pick_area(selection: &Selection, monitors: &[Rect]) -> Option<(Rect, Rect)> {
    let Selection::Areas { rects } = selection else {
        return None;
    };
    let area = rects.iter().copied().find(|r| !r.is_empty())?;
    let (cx, cy) = centre(area);
    let monitor = monitors
        .iter()
        .copied()
        .find(|m| m.contains_point(cx, cy))?;
    let cut = area.intersect(&monitor)?;
    (cut.width >= MIN_SIZE && cut.height >= MIN_SIZE).then_some((cut, monitor))
}

/// Top-left (desktop units) of a control of `size` for `area` on `monitor`:
/// below the area, else above it, else at the bottom of the monitor (over the
/// area; the control is excluded from screen captures). End-aligned with the area
/// and kept on the monitor.
pub fn control_position(area: Rect, monitor: Rect, size: (u32, u32), gap: i32) -> (i32, i32) {
    let (w, h) = (size.0 as i32, size.1 as i32);
    let min_x = monitor.x + gap;
    let max_x = (monitor.right() - w - gap).max(min_x);
    let x = (area.right() - w).clamp(min_x, max_x);
    let below = area.bottom() + gap;
    let above = area.y - gap - h;
    let y = if below + h + gap <= monitor.bottom() {
        below
    } else if above >= monitor.y + gap {
        above
    } else {
        (monitor.bottom() - h - gap).max(monitor.y)
    };
    (x, y)
}

/// "Standard 1×" output: scale the native image down to desktop units. Native
/// output, and images already at one pixel per unit, are returned unchanged.
pub fn to_resolution(image: RgbaImage, area_width: u32, resolution: OutputResolution) -> RgbaImage {
    if resolution == OutputResolution::Native || area_width == 0 || image.width() <= area_width {
        return image;
    }
    let scale = f64::from(image.width()) / f64::from(area_width);
    let height = (f64::from(image.height()) / scale).round().max(1.0) as u32;
    image::imageops::resize(&image, area_width, height, FilterType::Lanczos3)
}

enum Outcome {
    Done { image: RgbaImage, lost: bool },
    Cancelled,
}

/// Run the capture on this (worker) thread, then deliver it through the normal
/// after-capture path. Clears the busy flag before delivering.
pub fn run(app: &AppHandle, job: Job) -> Result<(), FlowError> {
    let control = app.state::<ScrollControl>();
    control.begin();
    let window = show_control(app, job.area, job.monitor)?;
    let esc = register_esc(app);
    let result = scroll_and_stitch(app, &window, &job);
    if let Some(esc) = esc
        && let Err(e) = app.global_shortcut().unregister(esc)
    {
        tracing::warn!(error = %e, "could not release Esc");
    }
    control.set_progress(Progress {
        running: false,
        ..control.progress()
    });
    if let Err(e) = window.hide() {
        tracing::warn!(error = %e, "could not hide the scrolling control");
    }
    flow::end(app);
    match result? {
        Outcome::Cancelled => {
            tracing::info!("scrolling capture cancelled");
            Ok(())
        }
        Outcome::Done { image, lost } => {
            if lost {
                flow::toast(app, LOST_TEXT);
            }
            let image = to_resolution(image, job.area.width, job.settings.output.resolution);
            let composed = Composed {
                image,
                mode: CaptureMode::Scrolling,
                app: job.frontmost_app.clone(),
            };
            flow::deliver_capture(
                app,
                &job.settings,
                HotkeyAction::ScrollingCapture,
                composed,
                job.started_at,
            )
        }
    }
}

fn scroll_and_stitch(
    app: &AppHandle,
    window: &WebviewWindow,
    job: &Job,
) -> Result<Outcome, FlowError> {
    let control = app.state::<ScrollControl>();
    let settings = enigo::Settings {
        // SnapJaw shows its own guided dialog (permissions::ensure_scrolling).
        open_prompt_to_get_permissions: false,
        ..enigo::Settings::default()
    };
    let mut enigo = Enigo::new(&settings).map_err(|e| FlowError::Input(e.to_string()))?;
    std::thread::sleep(OVERLAY_SETTLE);
    let (cx, cy) = centre(job.area);
    point_at(&mut enigo, window, cx, cy)?;

    let started = Instant::now();
    let mut stitcher = Stitcher::new(XcapSource.grab_area(job.area)?, StitchOptions::default());
    let mut pacer = ScrollPacer::new();
    let mut settle = Settle::new();
    let mut lost = false;
    publish(app, &stitcher);
    let mut last = Step::Still;
    while control.request() == Request::Run {
        enigo
            .scroll(pacer.clicks() as i32, Axis::Vertical)
            .map_err(|e| FlowError::Input(e.to_string()))?;
        let frame = settled_grab(job.area, &mut settle, &control)?;
        last = stitcher.push(frame);
        pacer.observe(last, stitcher.band_height());
        publish(app, &stitcher);
        if last == Step::Lost {
            lost = true;
            break;
        }
        if last.is_final() {
            break;
        }
    }
    let request = control.request();
    tracing::info!(
        frames = stitcher.frames(),
        height = stitcher.height(),
        ms = started.elapsed().as_millis() as u64,
        last = ?last,
        request = ?request,
        "scrolling capture finished"
    );
    if request == Request::Cancel {
        return Ok(Outcome::Cancelled);
    }
    Ok(Outcome::Done {
        image: stitcher.finish(),
        lost,
    })
}

/// Wait for the page to redraw, then grab until two grabs in a row match (a
/// smooth-scroll animation has ended) or the recheck budget is spent.
fn settled_grab(
    area: Rect,
    settle: &mut Settle,
    control: &ScrollControl,
) -> Result<RgbaImage, FlowError> {
    std::thread::sleep(settle.wait());
    let mut frame = XcapSource.grab_area(area)?;
    let mut rechecks = 0;
    while rechecks < Settle::MAX_RECHECKS && control.request() != Request::Cancel {
        std::thread::sleep(Settle::RECHECK);
        let next = XcapSource.grab_area(area)?;
        let same = stitch::same_content(&frame, &next, StitchOptions::default().tolerance);
        frame = next;
        if same {
            break;
        }
        rechecks += 1;
    }
    settle.record(rechecks);
    Ok(frame)
}

/// Put the pointer at desktop point (`x`, `y`) so wheel events reach the area.
fn point_at(enigo: &mut Enigo, window: &WebviewWindow, x: i32, y: i32) -> Result<(), FlowError> {
    #[cfg(windows)]
    {
        // enigo's absolute moves only reach the primary monitor on Windows; Tauri
        // moves the pointer relative to a window, on any monitor.
        let _ = enigo;
        let origin = window.inner_position()?;
        window.set_cursor_position(tauri::PhysicalPosition::new(x - origin.x, y - origin.y))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        enigo
            .move_mouse(x, y, enigo::Coordinate::Abs)
            .map_err(|e| FlowError::Input(e.to_string()))
    }
}

fn publish(app: &AppHandle, stitcher: &Stitcher) {
    let progress = Progress {
        frames: stitcher.frames(),
        height: stitcher.height(),
        running: true,
    };
    app.state::<ScrollControl>().set_progress(progress);
    let _ = app.emit_to(LABEL, "scroll:progress", progress);
}

/// Esc anywhere stops the capture while it runs (the control never takes focus,
/// so it cannot see the key itself).
fn register_esc(app: &AppHandle) -> Option<Shortcut> {
    let esc = Shortcut::new(None, Code::Escape);
    let registered = app.global_shortcut().on_shortcut(esc, |app, _, event| {
        if event.state() == ShortcutState::Pressed {
            app.state::<ScrollControl>().ask(Request::Stop);
        }
    });
    match registered {
        Ok(()) => Some(esc),
        Err(e) => {
            tracing::warn!(error = %e, "Esc could not be registered; the Stop button still works");
            None
        }
    }
}

fn show_control(app: &AppHandle, area: Rect, monitor: Rect) -> Result<WebviewWindow, FlowError> {
    let window = match app.get_webview_window(LABEL) {
        Some(w) => w,
        None => build_control(app)?,
    };
    let units = Units::current();
    let scale = match units {
        Units::Points => 1.0,
        Units::Physical => scale_at(app, area),
    };
    let size = (
        (SIZE.0 * scale).round() as u32,
        (SIZE.1 * scale).round() as u32,
    );
    let (x, y) = control_position(area, monitor, size, (GAP * scale).round() as i32);
    overlay::place(&window, Rect::new(x, y, size.0, size.1), units)?;
    // A page that is already loaded resets; a new one asks for progress on start.
    window.emit_to(LABEL, "scroll:start", ())?;
    window.show()?;
    Ok(window)
}

fn build_control(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("scroll.html".into()))
        .title("SnapJaw")
        .inner_size(SIZE.0, SIZE.1)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .accept_first_mouse(true)
        .focused(false)
        .visible(false)
        .shadow(true)
        // Never part of a grab, even when it has to sit over the area.
        .content_protected(true)
        .build()
}

/// Scale factor of the monitor under the area's centre (physical desktop units).
fn scale_at(app: &AppHandle, area: Rect) -> f64 {
    let (cx, cy) = centre(area);
    app.available_monitors()
        .ok()
        .and_then(|monitors| {
            monitors.into_iter().find(|m| {
                let (p, s) = (m.position(), m.size());
                Rect::new(p.x, p.y, s.width, s.height).contains_point(cx, cy)
            })
        })
        .map_or(1.0, |m| m.scale_factor())
}

/// Progress for a control window that (re)loaded.
#[tauri::command]
pub fn scroll_progress(control: State<'_, ScrollControl>) -> Progress {
    control.progress()
}

/// Stop scrolling and deliver what was stitched.
#[tauri::command]
pub fn scroll_stop(control: State<'_, ScrollControl>) {
    control.ask(Request::Stop);
}

/// Stop scrolling and discard the capture.
#[tauri::command]
pub fn scroll_cancel(control: State<'_, ScrollControl>) {
    control.ask(Request::Cancel);
}
```

- [ ] **Step 4: Register the commands, the state and the capability**

In `app/src/lib.rs`, inside `generate_handler![ … ]`, after `ocr::ocr_recognize,` add:
```rust
            scrolling::scroll_progress,
            scrolling::scroll_stop,
            scrolling::scroll_cancel,
```
and in `setup`, after `app.manage(preview::Preview::default());` add:
```rust
    app.manage(scrolling::ScrollControl::default());
```

In `app/src/command_list.rs`, after `"open_settings",` add:
```rust
    "scroll_progress",
    "scroll_stop",
    "scroll_cancel",
```

Create `app/capabilities/scroll.json`:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "scroll",
  "description": "Scrolling capture control: progress events, settings for theme, and its stop/cancel commands.",
  "windows": ["scroll-control"],
  "permissions": [
    "core:event:default",
    "allow-get-settings",
    "allow-scroll-progress",
    "allow-scroll-stop",
    "allow-scroll-cancel"
  ]
}
```

In `app/src/acl_tests.rs`, after the `("welcome", …)` entry of `CAPABILITIES` add:
```rust
    ("scroll", include_str!("../capabilities/scroll.json")),
```

- [ ] **Step 5: Run the tests to see them pass**

Run: `cargo test -p snapjaw-app --lib && cargo clippy --workspace --all-targets -- -D warnings`
Expected: the 6 `scrolling::tests` pass, `acl_tests` pass (every new command granted exactly once), clippy clean. Nothing calls `scrolling::run` yet (Task 5).

- [ ] **Step 6: Commit**

Run the pre-commit suite, then:
```bash
git add app/src/scrolling.rs app/capabilities/scroll.json app/src/flow.rs app/src/lib.rs app/src/command_list.rs app/src/acl_tests.rs
git commit -m "feat(app): Add the scrolling capture loop, control state and commands

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 5: Route the ScrollingCapture action (hotkey, tray, CLI)

**Files:**
- Modify: `app/src/flow.rs`, `app/src/session.rs`, `app/src/registration.rs`, `app/src/tray.rs`, `app/src/cli.rs`

**Interfaces:**
- Consumes: `permissions::ensure_scrolling` (T3), `scrolling::{Job, run}` (T4).
- Produces: `registration::implemented(ScrollingCapture) == true` (the Settings → Hotkeys row loses "Coming in a later version" and registers when bound); tray item id `capture_scrolling` ("Scrolling Capture"); CLI `snapjaw capture scrolling` (alias `scroll`); `OverlayInit.scrolling: bool` (JSON `scrolling`), and `multi` is always `false` for scrolling capture.
- Consumed by: Task 6 (overlay hint).

- [ ] **Step 1: Write the failing tests**

`app/src/session.rs`, in `mod tests`, insert before `#[test]\n    fn frame_urls_round_trip() {`:
```rust
    #[test]
    fn scrolling_overlay_picks_one_live_area() {
        let cap = CaptureSettings {
            multi_capture: true,
            ..CaptureSettings::default()
        };
        let mut s = session(OverlayMode::Region, false);
        s.action = HotkeyAction::ScrollingCapture;
        let init = s.overlay_init(0, &cap, Units::Points, false).unwrap();
        assert!(init.scrolling);
        assert!(!init.multi, "scrolling capture takes a single area");
        assert_eq!(init.frame_url, None);
        assert!(
            serde_json::to_string(&init)
                .unwrap()
                .contains("\"scrolling\":true")
        );
        let region = session(OverlayMode::Region, false)
            .overlay_init(0, &cap, Units::Points, false)
            .unwrap();
        assert!(!region.scrolling);
    }

```

`app/src/registration.rs`, in `mod tests`, insert before `#[test]\n    fn open_last_registers_when_bound() {`:
```rust
    #[test]
    fn scrolling_capture_registers_when_bound() {
        assert!(implemented(HotkeyAction::ScrollingCapture));
        let s = Settings {
            hotkeys: vec![HotkeyBinding::new(
                HotkeyAction::ScrollingCapture,
                Some("Alt+Shift+5"),
            )],
            ..Settings::default()
        };
        let (reg, status) = plan(&s, Platform::Other);
        assert_eq!(
            reg,
            vec![(HotkeyAction::ScrollingCapture, "Alt+Shift+5".to_string())]
        );
        assert!(!status.contains_key(&HotkeyAction::ScrollingCapture));
    }

```

`app/src/tray.rs`, in `menu_ids_map_to_actions`, before `assert_eq!(action_for("open_history"), …);` add:
```rust
        assert_eq!(
            action_for("capture_scrolling"),
            Some(HotkeyAction::ScrollingCapture)
        );
```

`app/src/cli.rs`, at the end of `capture_modes` (after the `"all"` assertion) add:
```rust
        assert_eq!(
            p(&["capture", "scrolling"]),
            Cli::Capture(HotkeyAction::ScrollingCapture)
        );
        assert_eq!(
            p(&["capture", "scroll"]),
            Cli::Capture(HotkeyAction::ScrollingCapture)
        );
```

Run: `cargo test -p snapjaw-app --lib`
Expected: compile error `no field \`scrolling\` on type \`OverlayInit\``; after that is fixed the registration, tray and CLI tests fail on their new assertions.

- [ ] **Step 2: Implement**

`app/src/session.rs` — in `OverlayInit`, after `pub magnifier_zoom: u8,` add:
```rust
    /// Scrolling capture: one live area; the overlay shows a hint.
    pub scrolling: bool,
```
and in `Session::overlay_init` replace
```rust
            multi: capture.multi_capture && self.overlay == OverlayMode::Region,
            magnifier_zoom: capture.magnifier_zoom,
```
with
```rust
            multi: capture.multi_capture
                && self.overlay == OverlayMode::Region
                && self.action != HotkeyAction::ScrollingCapture,
            magnifier_zoom: capture.magnifier_zoom,
            scrolling: self.action == HotkeyAction::ScrollingCapture,
```

`app/src/flow.rs`:
1. Add `use crate::scrolling;` after `use crate::registration;`.
2. In `start`, right after the `ensure_screen_capture` block (`end(app); return Ok(()); }`), add:
```rust
    if action == HotkeyAction::ScrollingCapture && !permissions::ensure_scrolling(app) {
        end(app);
        return Ok(());
    }
```
(The existing code then applies the per-hotkey delay, grabs the monitors for the overlay geometry and opens the Region overlay with `frozen: settings.effective_freeze(action)`, which is `false` for scrolling.)
3. In `finish`, right after the `} = session;` line that destructures the session, add:
```rust
    if action == HotkeyAction::ScrollingCapture {
        // Scrolling capture grabs the live area itself, many times.
        let monitors: Vec<_> = frames.frames.iter().map(|f| f.bounds).collect();
        let result =
            scrolling::Job::new(&selection, &monitors, settings, frontmost_app, started_at)
                .and_then(|job| scrolling::run(app, job));
        if let Err(e) = result {
            fail(app, &e);
        }
        return;
    }
```
(`finish` already runs on its own thread — `overlay_finish` spawns it — so the loop never blocks the UI or IPC threads. `busy` stays set until `scrolling::run` calls `flow::end`, so other hotkeys are ignored meanwhile.)

`app/src/registration.rs` — replace the doc comment and the first match arm of `implemented`:
```rust
/// Actions this build can run. Phase 2 (OCR, pin, colour picker, ruler) adds
/// theirs here.
pub fn implemented(action: HotkeyAction) -> bool {
    match action {
        HotkeyAction::CaptureRegion
        | HotkeyAction::CaptureWindow
        | HotkeyAction::CaptureScreen
        | HotkeyAction::CaptureAllScreens
        | HotkeyAction::ScrollingCapture
        | HotkeyAction::OpenLast => true,
```

`app/src/tray.rs` — change `const CAPTURES: [(&str, &str, HotkeyAction); 4] = [` to `…; 5] = [` and add after the `"capture_all"` entry:
```rust
    (
        "capture_scrolling",
        "Scrolling Capture",
        HotkeyAction::ScrollingCapture,
    ),
```

`app/src/cli.rs` — in `USAGE` after the `capture all-screens` line add:
```text
  capture scrolling     Drag over an area; SnapJaw scrolls it into one tall image
```
and in `capture_action` after the `"all-screens" | "all"` arm add:
```rust
        "scrolling" | "scroll" => HotkeyAction::ScrollingCapture,
```

- [ ] **Step 3: Run the tests to see them pass**

Run: `cargo fmt --all && cargo test -p snapjaw-app --lib && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all app tests pass (62 on the branch at the time of writing, including the 4 new ones and the 6 from Task 4); clippy clean.

- [ ] **Step 4: Commit**

Run the pre-commit suite, then:
```bash
git add app/src/flow.rs app/src/session.rs app/src/registration.rs app/src/tray.rs app/src/cli.rs
git commit -m "feat(app): Enable scrolling capture from hotkey, tray and CLI

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 6: Control window, overlay hint and settings (UI)

**Files:**
- Create: `ui/scroll.html`, `ui/src/scroll/main.ts`, `ui/src/scroll/api.ts`, `ui/src/scroll/progress.ts`, `ui/src/scroll/progress.test.ts`, `ui/src/scroll/ScrollControl.svelte`, `ui/src/lib/i18n/scroll.en.ts`
- Modify: `ui/src/lib/i18n/index.ts`, `ui/src/lib/i18n/settings.en.ts`, `ui/src/lib/logical-css.test.ts`, `ui/src/overlay/types.ts`, `ui/src/overlay/Overlay.svelte`, `ui/src/settings/hotkeys.ts`, `ui/src/settings/hotkeys.test.ts`, `ui/src/settings/Hotkeys.svelte`, `vite.config.ts`

**Interfaces:**
- Consumes: `scroll_progress`, `scroll_stop`, `scroll_cancel`, events `scroll:start`, `scroll:progress` (T4); `OverlayInit.scrolling` (T5); `get_settings` (page boot, already granted in `scroll.json`).
- Produces: `progress.ts` `interface Progress`, `grouped(n) -> string`, `progressText(p) -> string`; `hotkeys.ts` `freezeApplies(action) -> boolean`; i18n keys `scroll.*`, `settings.hotkeys.freezeLive`.

- [ ] **Step 1: Write the failing tests**

Create `ui/src/scroll/progress.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { grouped, progressText } from './progress';

describe('scrolling progress', () => {
  it('groups pixel heights', () => {
    expect(grouped(0)).toBe('0');
    expect(grouped(999)).toBe('999');
    expect(grouped(12345)).toBe('12,345');
    expect(grouped(1234567.4)).toBe('1,234,567');
    expect(grouped(-5)).toBe('0');
  });

  it('describes each phase', () => {
    expect(progressText({ frames: 0, height: 0, running: true })).toBe('Starting…');
    expect(progressText({ frames: 1, height: 900, running: true })).toBe('Starting…');
    expect(progressText({ frames: 7, height: 5400, running: true })).toBe('7 frames · 5,400 px');
    expect(progressText({ frames: 7, height: 5400, running: false })).toBe('Finishing…');
  });
});
```

In `ui/src/settings/hotkeys.test.ts` add `freezeApplies,` to the import list from `./hotkeys` (after `flagsFor,`), and append at the end of the file:
```ts

describe('freeze column', () => {
  it('is fixed for scrolling capture and absent for non-captures', () => {
    expect(freezeApplies('capture_region')).toBe(true);
    expect(freezeApplies('scrolling_capture')).toBe(false);
    expect(freezeApplies('open_history')).toBe(false);
    expect(isCaptureAction('scrolling_capture')).toBe(true);
  });
});
```

In `ui/src/lib/logical-css.test.ts` change `const CHECKED = ['lib', 'editor', 'history', 'settings', 'preview', 'welcome'];` to:
```ts
const CHECKED = ['lib', 'editor', 'history', 'settings', 'preview', 'welcome', 'scroll'];
```

Run: `pnpm test`
Expected: FAIL — `Failed to resolve import "./progress"` and `freezeApplies is not a function`.

- [ ] **Step 2: Strings, progress text and the freeze helper**

Create `ui/src/lib/i18n/scroll.en.ts`:
```ts
export const scroll = {
  'scroll.overlayHint': 'Drag over the area to scroll. SnapJaw scrolls it for you; keep the pointer still.',
  'scroll.starting': 'Starting…',
  'scroll.progress': '{frames} frames · {height} px',
  'scroll.finishing': 'Finishing…',
  'scroll.escHint': 'Esc or Stop keeps what is captured',
  'scroll.stop': 'Stop',
} as const;
```

In `ui/src/lib/i18n/index.ts` add `import { scroll } from './scroll.en';` after the `preview` import, and change the `en` line to:
```ts
const en = { ...common, ...editor, ...preview, ...scroll, ...settings, ...welcome } as const;
```

In `ui/src/lib/i18n/settings.en.ts`:
- replace `'settings.permissions.accessibilityHint': 'Needed later for scrolling capture.',` with
```ts
  'settings.permissions.accessibilityHint': 'Needed for scrolling capture: SnapJaw scrolls the page for you.',
```
- after `'settings.hotkeys.flag.not_available': 'Coming in a later version',` add
```ts
  'settings.hotkeys.freezeLive': 'Off (live screen)',
```

Create `ui/src/scroll/progress.ts`:
```ts
import { t } from '../lib/i18n';

/** Mirrors `scrolling::Progress`. `height` is in image pixels. */
export interface Progress {
  frames: number;
  height: number;
  running: boolean;
}

/** 12345 → "12,345" (fixed grouping: the UI is English-only for now). */
export const grouped = (n: number): string => String(Math.max(0, Math.round(n))).replace(/\B(?=(\d{3})+(?!\d))/g, ',');

export function progressText(p: Progress): string {
  if (!p.running) return t('scroll.finishing');
  if (p.frames <= 1) return t('scroll.starting');
  return t('scroll.progress', { frames: p.frames, height: grouped(p.height) });
}
```

In `ui/src/settings/hotkeys.ts`, insert directly above `export type Override = 'default' | 'on' | 'off';`:
```ts
/** Scrolling capture always uses the live screen, so its freeze setting is fixed. */
export const freezeApplies = (action: HotkeyAction): boolean => isCaptureAction(action) && action !== 'scrolling_capture';

```

Run: `pnpm test`
Expected: PASS (all files, including `progress.test.ts`, the new hotkeys test and the CSS guard, which finds no `scroll` folder styles yet).

- [ ] **Step 3: The control window**

Create `ui/scroll.html`:
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>SnapJaw</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/scroll/main.ts"></script>
  </body>
</html>
```

Create `ui/src/scroll/main.ts`:
```ts
import { boot } from '../lib/page';
import ScrollControl from './ScrollControl.svelte';

void boot(ScrollControl);
```

Create `ui/src/scroll/api.ts`:
```ts
// The scrolling capture control's IPC (see app/src/scrolling.rs).

import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import type { Progress } from './progress';

export const progress = () => invoke<Progress>('scroll_progress');
export const stop = () => invoke<void>('scroll_stop');
export const cancel = () => invoke<void>('scroll_cancel');

export function onProgress(handler: (p: Progress) => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen<Progress>('scroll:progress', (e) => handler(e.payload));
}

/** A new capture started: the control is shown again. */
export function onStart(handler: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen('scroll:start', () => handler());
}
```

Create `ui/src/scroll/ScrollControl.svelte`:
```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from '../lib/i18n';
  import * as api from './api';
  import { progressText, type Progress } from './progress';

  let progress = $state<Progress>({ frames: 0, height: 0, running: true });
  let asked = $state(false);

  async function refresh() {
    asked = false;
    progress = await api.progress().catch(() => progress);
  }

  function stop() {
    asked = true;
    void api.stop();
  }

  function cancel() {
    asked = true;
    void api.cancel();
  }

  onMount(() => {
    void refresh();
    const unlisten = [api.onProgress((p) => (progress = p)), api.onStart(() => void refresh())];
    return () => unlisten.forEach((u) => void u.then((f) => f()));
  });
</script>

<div class="control">
  <span class="dot" class:running={progress.running && !asked} aria-hidden="true"></span>
  <div class="text">
    <span role="status" aria-live="polite">{progressText(progress)}</span>
    <span class="hint">{t('scroll.escHint')}</span>
  </div>
  <button class="primary" disabled={asked} onclick={stop}>{t('scroll.stop')}</button>
  <button class="ghost" disabled={asked} onclick={cancel}>{t('common.cancel')}</button>
</div>

<style>
  .control {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 10px;
    block-size: 100vh;
    box-sizing: border-box;
    padding-inline: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    user-select: none;
  }

  .dot {
    inline-size: 10px;
    block-size: 10px;
    border-radius: 50%;
    background: var(--text-muted);
  }

  .dot.running {
    background: var(--danger);
    animation: pulse 1s ease-in-out infinite;
  }

  .text {
    display: grid;
    min-inline-size: 0;
    line-height: 1.25;
  }

  .text span {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .hint {
    font-size: 11px;
    color: var(--text-muted);
  }

  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
</style>
```

In `vite.config.ts` change the pages line to:
```ts
const pages = ['overlay', 'editor', 'preview', 'settings', 'welcome', 'scroll'];
```

- [ ] **Step 4: Overlay hint and Hotkeys freeze cell**

`ui/src/overlay/types.ts` — in `OverlayInit`, after `magnifierZoom: number;` add:
```ts
  /** Scrolling capture: one live area, with a hint until the drag starts. */
  scrolling: boolean;
```

`ui/src/overlay/Overlay.svelte`:
- directly above `import type { OverlayInit, Rect, Selection } from './types';` add:
```ts
  import { t } from '../lib/i18n';
```
- in `draw()`, replace
```ts
    const last = rects.at(-1);
    if (init.mode === 'region' && last) {
```
with
```ts
    const last = rects.at(-1);
    if (init.scrolling && !last) {
      ctx.font = '12px system-ui, sans-serif';
      const hint = t('scroll.overlayHint');
      drawLabel(ctx, hint, Math.max(0, (w - ctx.measureText(hint).width - 12) / 2), 24);
    }
    if (init.mode === 'region' && last) {
```

`ui/src/settings/Hotkeys.svelte`:
- add `freezeApplies,` to the import list from `./hotkeys` (after `flagsFor,`);
- in the freeze cell, change its opening `{#if capture}` (the one directly before `<select value={freezeToOverride(binding.freeze)}`) to `{#if freezeApplies(binding.action)}`, and replace that cell's closing
```svelte
                <option value="off">{t('settings.hotkeys.freezeOff')}</option>
              </select>
            {:else}—{/if}
```
with
```svelte
                <option value="off">{t('settings.hotkeys.freezeOff')}</option>
              </select>
            {:else if capture}
              <span class="muted">{t('settings.hotkeys.freezeLive')}</span>
            {:else}—{/if}
```

- [ ] **Step 5: Verify**

Run: `pnpm check && pnpm test && pnpm build`
Expected: tsc clean; all vitest files pass (17 files at the time of writing); `ui/dist/scroll.html` exists. Then `cargo test --workspace` (the ACL test still passes; nothing changed on the Rust side).

- [ ] **Step 6: Commit**

Run the pre-commit suite, then:
```bash
git add ui/scroll.html ui/src/scroll ui/src/lib/i18n/scroll.en.ts ui/src/lib/i18n/index.ts ui/src/lib/i18n/settings.en.ts ui/src/lib/logical-css.test.ts ui/src/overlay/types.ts ui/src/overlay/Overlay.svelte ui/src/settings/hotkeys.ts ui/src/settings/hotkeys.test.ts ui/src/settings/Hotkeys.svelte vite.config.ts
git commit -m "feat(ui): Add the scrolling capture control, overlay hint and settings wiring

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 7: README notes and live verification

**Files:**
- Modify: `README.md`

- [ ] **Step 1: README**

In `README.md` replace the line
```text
CLI (forwards to the running app): `snapjaw capture region|window|screen|all-screens`.
```
with
```text
CLI (forwards to the running app): `snapjaw capture region|window|screen|all-screens|scrolling`.

### Scrolling capture

Drag over the part of a window that scrolls (for example a web page). SnapJaw
scrolls it for you, stitches the frames into one tall image and stops at the end,
at 30 000 px, or when you press Stop or Esc. Keep the pointer still while it runs.

- macOS: needs Accessibility permission (System Settings → Privacy & Security →
  Accessibility) in addition to Screen Recording. SnapJaw asks the first time.
- Windows: no permission needed.
- Linux: works on X11. On Wayland, apps cannot scroll other windows, so SnapJaw
  shows a message instead; log in with an X11 (Xorg) session to use it.
- Bind a shortcut in Settings → Hotkeys (it has none by default), or use the tray
  menu or `snapjaw capture scrolling`.
```

Commit:
```bash
git add README.md
git commit -m "docs: Describe scrolling capture and its platform limits

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 2: Pre-flight (implementer)**

Run the full pre-commit suite once more on the final tree and report the counts. Do not launch the app.

- [ ] **Step 3: OWNER RUN — scrolling capture on macOS**

Ask the owner to run, from the repo root:
```bash
scripts/dev-bundle.sh --open
```
and check, reporting pass/fail per item:
1. **Permission:** if SnapJaw is not yet allowed under Accessibility, tray → **Scrolling Capture** shows the "Accessibility permission" dialog; **Open System Settings** opens Privacy & Security → Accessibility with SnapJaw listed (macOS may also show its own prompt). Turn it on. Settings → Permissions shows Accessibility "Allowed" after returning to the window, with the hint "Needed for scrolling capture…". (If SnapJaw already had the permission, toggle it off first to see the dialog, then back on.)
2. **Hotkeys row:** Settings → Hotkeys → "Scrolling capture" no longer says "Coming in a later version"; its freeze cell reads "Off (live screen)". Bind **Alt+Shift+5** and Save.
3. **Basic run:** open a long web page in Safari or Chrome (e.g. a long Wikipedia article) scrolled to the top. Press **Alt+Shift+5**: the screen is *not* frozen, a hint "Drag over the area to scroll…" is shown at the top; drag over the article text (not the whole window). Expected: the overlay disappears, the pointer jumps to the middle of the area, a small control appears just below (or above) the area with a pulsing dot and "N frames · H px" counting up, the page scrolls by itself in steps, and when it reaches the bottom the control disappears and the editor opens with one tall image.
4. **Stitch quality:** in the editor, scroll through the image: no repeated or missing lines of text at the joins; a sticky site header (if the page has one inside the area) appears once at the top, not every screen; the result is sharp (Retina: twice the point size). Report the page used and any join that looks wrong (a screenshot of it helps).
5. **Stop / Esc:** start again on a very long page; after a few frames press **Esc**: scrolling stops and the editor opens with what was captured so far. Repeat and click **Stop** in the control instead: same result. Repeat and click **Cancel**: nothing opens, no history entry, no clipboard change.
6. **Height cap:** on an endless page (e.g. a long social feed), let it run: it stops by itself at 30 000 px tall image (Retina: 15 000 points of content) — note how long it took.
7. **Output path:** set this hotkey's after-capture action to "Copy and save at once" (Settings → Hotkeys, Save) and run it again: the tall image is copied (paste into Preview: File → New from Clipboard) and saved to the save folder as `<app>_<stamp>_<rand>.png` (`<app>` = the browser); tray → **Open Last Capture** opens that same tall image in the editor (it is in history).
8. **The control is never in the image:** select an area that fills the whole screen height so the control has to sit over it: the control is not visible in the result.
9. **Busy:** while a scrolling capture runs, **Alt+Shift+1** does nothing; after it ends, region capture works normally.
10. **Edge cases:** an area that does not scroll (e.g. a desktop wallpaper): it ends after two frames with that single frame; an area 30 points tall: toast "Capture failed: the area is too small to scroll".
11. **Logs:** Settings → General → **Show log file**; the newest log has a "scrolling capture finished" line with frames/height/ms and no titles, app names, paths or pixels.

- [ ] **Step 4: OWNER RUN (optional) — Windows**

On the Windows machine: `pnpm install && pnpm build && pnpm tauri dev`, then repeat items 2–5, 7 and 8 of Step 3 in Edge or Chrome, once on the primary monitor and once on a second monitor if there is one (the pointer must jump into the area on either monitor). No permission dialog is expected.

- [ ] **Step 5: Record the results**

Append the owner's results (pass/fail per item, pages used, timings) to the "Known limitations" section below in a "Results (YYYY-MM-DD)" list and commit:
```bash
git add docs/superpowers/plans/2026-11-26-snapjaw-3-scrolling-capture.md
git commit -m "docs: Record scrolling capture verification results

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```
Fixes for failed items are separate tasks the controller adds after this one.

---
## Platform notes

| Platform | Scrolling | Pointer move | Grab | Status |
|---|---|---|---|---|
| macOS 14+ | `enigo` CGEvent line-scroll (needs Accessibility) | `enigo` absolute (global points = xcap units) | `xcap` `capture_region` (points in, native pixels out) | Owner-tested (Task 7) |
| Windows 10 1809+ | `enigo` `SendInput` wheel (no permission) | Tauri `set_cursor_position` relative to the control window (enigo's absolute move maps to the primary monitor only) | `xcap` (physical pixels) | Owner-tested if a Windows run is done; CI builds |
| Linux X11 | `enigo` x11rb/XTest wheel buttons | `enigo` absolute (root coordinates) | `xcap` | CI builds only ("community-tested") |
| Linux Wayland | not supported: toast `WAYLAND_TEXT` | — | — | By design for now |

The control window uses `content_protected(true)` (macOS `NSWindowSharingNone`, Windows `WDA_EXCLUDEFROMCAPTURE`, ignored on Linux) and is placed outside the area whenever the monitor has room, so it never ends up in a frame.

## Known limitations

- Vertical scrolling only; the page must scroll under the pointer (most browsers, editors, lists). Apps that ignore synthetic wheel events (some games, remote-desktop viewers) end after two frames with one frame.
- Headers that appear or change size only after scrolling starts (shrinking site headers), parallax backgrounds, videos and lazily loaded content that changes layout can make a join fail; the capture then ends early with `LOST_TEXT` and keeps what was stitched.
- If the user moves the pointer out of the area while it runs, wheel events go elsewhere and the capture ends after two still frames.
- A 30 000 px tall Retina capture of a wide area is large (e.g. 2 880 × 30 000 RGBA ≈ 345 MB in memory while it is encoded and copied); clipboard copy and PNG encoding of such images take a few seconds.
- The global Esc shortcut is registered only while a scrolling capture runs. If the Settings window re-applies hotkeys during a run (Save on the Hotkeys tab), Esc is released early; the Stop button still works.
- macOS may need SnapJaw restarted after granting Accessibility before the check passes.

## Deferrals (not in this plan)

- Scrolling settings in Settings → Capture (max height, speed, "scroll back to top first"): the constants live in `StitchOptions::default()` / `scroll_pace`.
- Recovery after a lost join (scroll back and retry with a smaller step).
- Horizontal scrolling capture.
- Wayland support through the RemoteDesktop portal / libei (`enigo` features `libei_*` would need new approvals for `ashpd`, `tokio`/`async-std`, `reis`).
- A default shortcut for scrolling capture (kept unbound, as the core defaults test asserts).
