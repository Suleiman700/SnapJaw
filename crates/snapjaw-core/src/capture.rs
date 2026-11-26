//! Grabbing monitors and listing windows via `xcap`.

use crate::error::{Error, Result};
use crate::frames::{FrozenFrames, MonitorFrame};
use crate::geometry::Rect;
use image::RgbaImage;

#[cfg(target_os = "macos")]
pub mod macos;

#[derive(Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub id: u32,
    pub pid: u32,
    pub app_name: String,
    pub title: String,
    /// Desktop coordinates, in the units `XcapSource` reports: logical points on macOS,
    /// physical pixels on Windows (DPI-aware) and X11.
    pub bounds: Rect,
    /// Higher = closer to the front.
    pub z: i32,
    pub minimized: bool,
}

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
        .filter(|w| {
            !w.minimized
                && w.bounds.width >= 2
                && w.bounds.height >= 2
                && Some(w.pid) != exclude_pid
        })
        .collect();
    out.sort_by_key(|w| std::cmp::Reverse(w.z));
    out
}

/// Frontmost window containing the point. `windows` must be front to back.
pub fn window_at(windows: &[WindowInfo], x: i32, y: i32) -> Option<&WindowInfo> {
    windows.iter().find(|w| w.bounds.contains_point(x, y))
}

/// Offset of `area` inside `monitor` (both desktop units), or `None` when `area`
/// is empty or not completely inside.
pub fn offset_in(area: Rect, monitor: Rect) -> Option<(u32, u32)> {
    if area.is_empty() || area.intersect(&monitor) != Some(area) {
        return None;
    }
    Some(((area.x - monitor.x) as u32, (area.y - monitor.y) as u32))
}

/// Real OS capture through the `xcap` crate.
///
/// Monitor and window bounds are reported in the units xcap uses: logical points on
/// macOS, physical pixels on Windows (DPI-aware) and X11. Only macOS is verified; no
/// conversion is applied, so callers must map overlay coordinates into these units.
pub struct XcapSource;

fn cap_err(e: xcap::XCapError) -> Error {
    Error::Capture(e.to_string())
}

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

impl ScreenSource for XcapSource {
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
            let t = std::time::Instant::now();
            let b = meta.bounds;
            let monitor =
                xcap::Monitor::from_point(b.x + (b.width / 2) as i32, b.y + (b.height / 2) as i32)
                    .map_err(cap_err)?;
            let image = monitor.capture_image().map_err(cap_err)?;
            tracing::info!(
                ms = t.elapsed().as_millis() as u64,
                width = image.width(),
                height = image.height(),
                "monitor grabbed"
            );
            Ok(image)
        })
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    fn win(id: u32, pid: u32, bounds: Rect, z: i32, minimized: bool) -> WindowInfo {
        WindowInfo {
            id,
            pid,
            app_name: format!("app{id}"),
            title: String::new(),
            bounds,
            z,
            minimized,
        }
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
        let ids: Vec<u32> = pickable_windows(list, Some(99))
            .iter()
            .map(|w| w.id)
            .collect();
        assert_eq!(ids, vec![2, 1]);
    }

    #[test]
    fn window_at_returns_frontmost_hit() {
        let list = pickable_windows(
            vec![
                win(1, 1, Rect::new(0, 0, 100, 100), 1, false),
                win(2, 1, Rect::new(50, 50, 100, 100), 2, false),
            ],
            None,
        );
        assert_eq!(window_at(&list, 60, 60).map(|w| w.id), Some(2));
        assert_eq!(window_at(&list, 10, 10).map(|w| w.id), Some(1));
        assert!(window_at(&list, 500, 500).is_none());
    }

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
}
