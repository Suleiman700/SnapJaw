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
