//! One capture from freeze to result: the frozen frames, the window list taken at
//! the same moment, what each overlay needs to draw, and turning the user's
//! selection into an image.

use crate::coords::Units;
use chrono::{DateTime, Local};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use snapjaw_core::capture::{WindowInfo, window_at};
use snapjaw_core::color::ColorFormat;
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
    /// Select an area; its text is copied (phase 2).
    Ocr,
    /// Click a pixel; its colour is copied (phase 2).
    ColorPicker,
    /// Drag to measure; nothing is captured (phase 2).
    Ruler,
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
    /// When the hotkey (or tray/CLI) fired, for latency logs.
    pub triggered: std::time::Instant,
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
    /// Where a single area or window was on the desktop (desktop units), so a pin
    /// can open in place. `None` for multi-area, screen and all-screens captures.
    pub source: Option<Rect>,
    /// Output pixels per desktop unit (sizes it when added to another capture).
    pub scale: f64,
}

/// Pixels per desktop unit of a capture of `rects`: the highest density they
/// touch (`Native`, like `crop`), or 1 (`Standard`).
pub fn output_scale(frames: &FrozenFrames, rects: &[Rect], resolution: OutputResolution) -> f64 {
    match resolution {
        OutputResolution::Standard => 1.0,
        OutputResolution::Native => rects
            .iter()
            .filter_map(|r| frames.max_scale_for(r))
            .reduce(f64::max)
            .unwrap_or(1.0),
    }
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
                    source: Some(*one),
                    scale: output_scale(frames, &[*one], resolution),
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
                    source: None,
                    scale: output_scale(frames, many, resolution),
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
                source: Some(w.bounds),
                scale: output_scale(frames, &[w.bounds], resolution),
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
                source: None,
                scale: output_scale(frames, &[f.bounds], resolution),
            })
        }
        Selection::AllScreens => {
            let all = frames.desktop_bounds().ok_or(Error::OutsideScreens)?;
            Ok(Composed {
                image: crop(frames, all, capture.gap_fill, resolution)?,
                mode: CaptureMode::AllScreens,
                app: front,
                source: None,
                scale: output_scale(frames, &[all], resolution),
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
    /// What a colour-picker click copies (Shift+click: the other format).
    pub color_format: ColorFormat,
    /// Scrolling capture: one live area; the overlay shows a hint.
    pub scrolling: bool,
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
            multi: capture.multi_capture
                && self.overlay == OverlayMode::Region
                && self.action != HotkeyAction::ScrollingCapture,
            magnifier_zoom: capture.magnifier_zoom,
            color_format: capture.color_format,
            scrolling: self.action == HotkeyAction::ScrollingCapture,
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
        assert_eq!(c.source, Some(Rect::new(0, 0, 10, 10)));
        let c = run(Selection::Areas {
            rects: vec![Rect::new(0, 0, 10, 10), Rect::new(20, 0, 10, 10)],
        })
        .unwrap();
        assert_eq!(c.mode, CaptureMode::Multi);
        assert_eq!(c.source, None);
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
        assert_eq!(c.source, Some(Rect::new(10, 10, 20, 10)));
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
    fn composed_captures_carry_their_pixel_density() {
        let area = |x| Selection::Areas {
            rects: vec![Rect::new(x, 0, 10, 10)],
        };
        assert_eq!(run(area(0)).unwrap().scale, 2.0);
        assert_eq!(run(area(120)).unwrap().scale, 1.0);
        // Across both monitors: the highest density.
        assert_eq!(run(area(95)).unwrap().scale, 2.0);
        assert_eq!(run(Selection::Screen { monitor_id: 2 }).unwrap().scale, 1.0);
        assert_eq!(run(Selection::AllScreens).unwrap().scale, 2.0);
        assert_eq!(run(Selection::Window { id: 9 }).unwrap().scale, 2.0);
        let standard = compose(
            &frames(),
            &[],
            None,
            &area(0),
            &CaptureSettings::default(),
            OutputResolution::Standard,
        )
        .unwrap();
        assert_eq!(standard.scale, 1.0);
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
            triggered: std::time::Instant::now(),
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
        assert_eq!(init.color_format, ColorFormat::Hex);
        let json = serde_json::to_string(&init).unwrap();
        assert!(!json.contains("Safari") && !json.contains("private"));
        assert!(json.contains("\"sessionId\":42"));
        assert!(json.contains("\"colorFormat\":\"hex\""));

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
        for mode in [
            OverlayMode::Ocr,
            OverlayMode::ColorPicker,
            OverlayMode::Ruler,
        ] {
            let init = session(mode, true)
                .overlay_init(0, &cap, Units::Points, false)
                .unwrap();
            assert!(!init.multi, "{mode:?}");
            assert!(init.windows.is_empty());
        }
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
