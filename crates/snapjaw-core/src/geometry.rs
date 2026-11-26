use serde::{Deserialize, Serialize};

/// Axis-aligned rectangle in desktop coordinates.
///
/// Desktop coordinates are whatever `capture::XcapSource` reports: logical points on
/// macOS, physical pixels on Windows (DPI-aware) and X11. No conversion is done here;
/// callers (e.g. the overlay in plan 1b) must map their own coordinates (Tauri) into
/// these units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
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
