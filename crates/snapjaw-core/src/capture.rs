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
    /// Desktop coordinates, in the units `XcapSource` reports: logical points on macOS,
    /// physical pixels on Windows (DPI-aware) and X11.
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

/// Real OS capture through the `xcap` crate.
///
/// Monitor and window bounds are reported in the units xcap uses: logical points on
/// macOS, physical pixels on Windows (DPI-aware) and X11. Only macOS is verified; no
/// conversion is applied, so callers must map overlay coordinates into these units.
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
}
