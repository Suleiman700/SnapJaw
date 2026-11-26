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
