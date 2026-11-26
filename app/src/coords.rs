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
