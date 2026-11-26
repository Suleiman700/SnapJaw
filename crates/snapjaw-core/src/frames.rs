use crate::geometry::{Rect, union_all};
use image::RgbaImage;

/// One monitor's pixels, frozen at capture time.
#[derive(Debug, Clone)]
pub struct MonitorFrame {
    pub monitor_id: u32,
    /// Monitor bounds in desktop coordinates (points on macOS, physical pixels on
    /// Windows/X11; see `capture::XcapSource`).
    pub bounds: Rect,
    /// Full-resolution pixels; larger than `bounds` on HiDPI screens.
    pub image: RgbaImage,
}

impl MonitorFrame {
    /// Image pixels per desktop unit (2.0 on a typical Retina display).
    /// Returns 1.0 for a zero-width monitor.
    pub fn scale(&self) -> f64 {
        if self.bounds.width == 0 {
            return 1.0;
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn frame(id: u32, bounds: Rect, img_w: u32, img_h: u32) -> MonitorFrame {
        MonitorFrame {
            monitor_id: id,
            bounds,
            image: RgbaImage::from_pixel(img_w, img_h, Rgba([1, 2, 3, 255])),
        }
    }

    #[test]
    fn scale_is_pixels_per_desktop_unit() {
        assert_eq!(frame(1, Rect::new(0, 0, 100, 50), 200, 100).scale(), 2.0);
    }

    #[test]
    fn scale_of_zero_width_monitor_is_one() {
        assert_eq!(frame(1, Rect::new(0, 0, 0, 50), 200, 100).scale(), 1.0);
    }

    #[test]
    fn desktop_bounds_and_lookup() {
        let frames = FrozenFrames {
            frames: vec![
                frame(1, Rect::new(0, 0, 100, 100), 100, 100),
                frame(2, Rect::new(-50, 0, 50, 50), 100, 100),
            ],
        };
        assert_eq!(frames.desktop_bounds(), Some(Rect::new(-50, 0, 150, 100)));
        assert_eq!(frames.monitor_at(-10, 10).map(|f| f.monitor_id), Some(2));
        assert!(frames.monitor_at(500, 500).is_none());
    }

    #[test]
    fn max_scale_only_counts_overlapping_monitors() {
        let frames = FrozenFrames {
            frames: vec![
                frame(1, Rect::new(0, 0, 100, 100), 100, 100),
                frame(2, Rect::new(100, 0, 100, 100), 200, 200),
            ],
        };
        assert_eq!(frames.max_scale_for(&Rect::new(10, 10, 10, 10)), Some(1.0));
        assert_eq!(frames.max_scale_for(&Rect::new(90, 10, 20, 10)), Some(2.0));
        assert_eq!(frames.max_scale_for(&Rect::new(900, 900, 5, 5)), None);
    }
}
