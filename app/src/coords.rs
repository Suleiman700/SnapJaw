//! Desktop units: what `xcap` (and so `snapjaw-core`) reports. Logical points on
//! macOS; physical pixels on Windows (per-monitor DPI aware) and X11.
//!
//! Overlay windows are placed with the frame bounds in these units: as Tauri
//! *logical* coordinates on macOS (Tauri's logical unit is the point there) and
//! *physical* coordinates elsewhere. Inside an overlay one CSS pixel is one point on
//! macOS and `devicePixelRatio` physical pixels elsewhere; the overlay UI converts
//! with `units_per_css` (see `ui/src/overlay/coords.ts`).

use serde::Serialize;
use snapjaw_core::geometry::Rect;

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
/// One of the two window calls that put a window on a monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceStep {
    Position,
    Size,
}

/// Order of the calls that make a window cover `bounds` exactly.
///
/// macOS (`Points`): `setContentSize:` keeps the window's Cocoa origin, its
/// *bottom*-left corner, so resizing after positioning moves the top edge by the
/// height change (a fresh 800x600 overlay sized to 1920x1080 ends 480 pt too high
/// and covers only the top of its monitor). Size first, then the top-left point.
/// Elsewhere: position first; moving onto a monitor with another DPI may resize
/// the window, so the size comes last.
pub fn place_order(units: Units) -> [PlaceStep; 2] {
    match units {
        Units::Points => [PlaceStep::Size, PlaceStep::Position],
        Units::Physical => [PlaceStep::Position, PlaceStep::Size],
    }
}

/// `true` when a window read back at `(x, y, width, height)` (desktop units,
/// rounded) covers exactly `bounds`.
pub fn covers_exactly(bounds: Rect, x: f64, y: f64, width: f64, height: f64) -> bool {
    let same = |a: f64, b: f64| (a - b).abs() < 0.5;
    same(x, f64::from(bounds.x))
        && same(y, f64::from(bounds.y))
        && same(width, f64::from(bounds.width))
        && same(height, f64::from(bounds.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The owner's desk (xcap, points): Retina primary between two 1080p screens
    /// whose tops sit 37 pt lower.
    const LEFT: Rect = Rect::new(-1920, 37, 1920, 1080);
    const BUILT_IN: Rect = Rect::new(0, 0, 1728, 1117);
    const RIGHT: Rect = Rect::new(1728, 37, 1920, 1080);
    /// Tauri's default window size: what the overlays have when pre-created at startup.
    const FRESH: Rect = Rect::new(0, 0, 800, 600);

    /// AppKit's rules, in top-left desktop coordinates: `setFrameTopLeftPoint:`
    /// (tao `set_outer_position`) keeps the size; `setContentSize:` (tao
    /// `set_inner_size`) keeps the frame origin, which is the *bottom*-left corner
    /// in Cocoa's flipped coordinates, so the top edge moves.
    fn appkit_place(start: Rect, target: Rect, order: [PlaceStep; 2]) -> Rect {
        let mut w = start;
        for step in order {
            match step {
                PlaceStep::Position => {
                    w.x = target.x;
                    w.y = target.y;
                }
                PlaceStep::Size => {
                    let bottom = w.y + w.height as i32;
                    w.width = target.width;
                    w.height = target.height;
                    w.y = bottom - w.height as i32;
                }
            }
        }
        w
    }

    #[test]
    fn macos_overlays_cover_each_owner_monitor_from_any_previous_frame() {
        let monitors = [LEFT, BUILT_IN, RIGHT];
        for target in monitors {
            for start in [FRESH, LEFT, BUILT_IN, RIGHT] {
                let got = appkit_place(start, target, place_order(Units::Points));
                assert_eq!(got, target, "from {start:?}");
            }
        }
    }

    #[test]
    fn old_order_reproduces_the_half_screen_overlay() {
        // Position then size on a fresh 800x600 window: the right monitor's overlay
        // ends at y = 37 + 600, so only its top 600 of 1080 pt are covered.
        let got = appkit_place(FRESH, RIGHT, [PlaceStep::Position, PlaceStep::Size]);
        assert_eq!(got, Rect::new(1728, 37 + 600 - 1080, 1920, 1080));
    }

    #[test]
    fn physical_units_keep_position_then_size() {
        assert_eq!(
            place_order(Units::Physical),
            [PlaceStep::Position, PlaceStep::Size]
        );
    }

    #[test]
    fn covers_exactly_tolerates_rounding_only() {
        assert!(covers_exactly(RIGHT, 1728.0, 37.0, 1920.0, 1080.0));
        assert!(covers_exactly(RIGHT, 1728.2, 36.9, 1920.0, 1080.4));
        assert!(!covers_exactly(RIGHT, 1728.0, -443.0, 1920.0, 1080.0));
        assert!(!covers_exactly(BUILT_IN, 0.0, 0.0, 800.0, 600.0));
    }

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
