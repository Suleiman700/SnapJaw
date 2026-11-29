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
            let scale = f64::from(image.width()) / f64::from(job.area.width.max(1));
            let composed = Composed {
                image,
                mode: CaptureMode::Scrolling,
                app: job.frontmost_app.clone(),
                source: None,
                scale,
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
