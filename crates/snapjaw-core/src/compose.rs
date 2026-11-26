use crate::error::{Error, Result};
use crate::frames::FrozenFrames;
use crate::geometry::{Rect, union_all};
use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

/// What fills output pixels that no monitor covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapFill {
    #[default]
    Black,
    Transparent,
    White,
}

impl GapFill {
    pub fn rgba(self) -> Rgba<u8> {
        match self {
            GapFill::Black => Rgba([0, 0, 0, 255]),
            GapFill::Transparent => Rgba([0, 0, 0, 0]),
            GapFill::White => Rgba([255, 255, 255, 255]),
        }
    }
}

/// Output pixel density.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputResolution {
    /// Highest density among the monitors a selection touches (sharpest).
    #[default]
    Native,
    /// One output pixel per desktop unit (smaller files; points on macOS).
    Standard,
}

/// Crop `area` (desktop coordinates) out of the frozen frames, at the highest
/// pixel density of the monitors it touches (`Native`) or 1 px per desktop
/// unit (`Standard`).
pub fn crop(
    frames: &FrozenFrames,
    area: Rect,
    fill: GapFill,
    resolution: OutputResolution,
) -> Result<RgbaImage> {
    if area.is_empty() {
        return Err(Error::EmptySelection);
    }
    let native = frames.max_scale_for(&area).ok_or(Error::OutsideScreens)?;
    let scale = match resolution {
        OutputResolution::Native => native,
        OutputResolution::Standard => 1.0,
    };
    Ok(crop_at(frames, area, fill, scale))
}

/// Crop `area` at an explicit output `scale`. `area` must be non-empty.
///
/// Every edge is rounded on its own (`span`), so pieces from adjacent monitors
/// share an edge at fractional scales instead of leaving a 1 px seam.
pub(crate) fn crop_at(frames: &FrozenFrames, area: Rect, fill: GapFill, scale: f64) -> RgbaImage {
    let mut out = RgbaImage::from_pixel(
        to_px(area.width, scale),
        to_px(area.height, scale),
        fill.rgba(),
    );
    for frame in &frames.frames {
        let Some(part) = frame.bounds.intersect(&area) else {
            continue;
        };
        let (iw, ih) = frame.image.dimensions();
        if iw == 0 || ih == 0 {
            continue;
        }
        let fs = frame.scale();
        let (sx, sw) = span(part.x - frame.bounds.x, part.width, fs);
        let (sy, sh) = span(part.y - frame.bounds.y, part.height, fs);
        let (sx, sy) = (sx.min(iw - 1), sy.min(ih - 1));
        let (sw, sh) = (sw.min(iw - sx), sh.min(ih - sy));
        let (dx, dw) = span(part.x - area.x, part.width, scale);
        let (dy, dh) = span(part.y - area.y, part.height, scale);
        // Same size, or a whole-number upscale (1x monitor in a 2x capture): plain
        // row copies, no intermediate images.
        let k = dw / sw;
        let whole = k >= 1
            && (dw, dh) == (sw * k, sh * k)
            && (k == 1 || resize_filter(scale / fs) == FilterType::Nearest);
        if whole && blit_scaled(&mut out, &frame.image, (sx, sy, sw, sh), (dx, dy), k) {
            continue;
        }
        let src = imageops::crop_imm(&frame.image, sx, sy, sw, sh).to_image();
        let piece = if (sw, sh) == (dw, dh) {
            src
        } else {
            imageops::resize(&src, dw, dh, resize_filter(scale / fs))
        };
        imageops::replace(&mut out, &piece, i64::from(dx), i64::from(dy));
    }
    out
}

/// Copy the `(x, y, width, height)` rectangle of `src` into `out` at `(dx, dy)`,
/// each pixel repeated `k` x `k` times (nearest-neighbour upscale by a whole
/// number; `k = 1` is a plain copy). Writes nothing and returns `false` when the
/// rectangle does not fit.
fn blit_scaled(
    out: &mut RgbaImage,
    src: &RgbaImage,
    (sx, sy, sw, sh): (u32, u32, u32, u32),
    (dx, dy): (u32, u32),
    k: u32,
) -> bool {
    let (ow, oh) = out.dimensions();
    let fits =
        |start: u32, len: u32, limit: u32| start.checked_add(len).is_some_and(|e| e <= limit);
    if k == 0
        || !fits(sx, sw, src.width())
        || !fits(sy, sh, src.height())
        || !fits(dx, sw.saturating_mul(k), ow)
        || !fits(dy, sh.saturating_mul(k), oh)
    {
        return false;
    }
    let (k, sw) = (k as usize, sw as usize);
    let src_stride = src.width() as usize * 4;
    let out_stride = ow as usize * 4;
    let src_raw = src.as_raw();
    let out_raw: &mut [u8] = out;
    let mut wide = vec![0u8; if k == 1 { 0 } else { sw * k * 4 }];
    for y in 0..sh as usize {
        let start = (sy as usize + y) * src_stride + sx as usize * 4;
        let row = &src_raw[start..start + sw * 4];
        let line: &[u8] = if k == 1 {
            row
        } else {
            let (dst, _) = wide.as_chunks_mut::<4>();
            for (px, run) in row.as_chunks::<4>().0.iter().zip(dst.chunks_exact_mut(k)) {
                run.fill(*px);
            }
            &wide
        };
        for r in 0..k {
            let at = (dy as usize + y * k + r) * out_stride + dx as usize * 4;
            out_raw[at..at + line.len()].copy_from_slice(line);
        }
    }
    true
}

/// Pixel span `(start, len)` of the desktop span `[offset, offset + len)` at `scale`.
/// Both edges are rounded, so adjacent spans meet exactly. `len` is at least 1.
pub(crate) fn span(offset: i32, len: u32, scale: f64) -> (u32, u32) {
    let start = (f64::from(offset) * scale).round().max(0.0) as u32;
    let end = ((f64::from(offset) + f64::from(len)) * scale)
        .round()
        .max(0.0) as u32;
    (start, end.saturating_sub(start).max(1))
}

/// Whole-number upscales (1x → 2x) repeat pixels, which keeps text and UI edges
/// crisp; any other ratio (including downscales) uses Lanczos3.
fn resize_filter(ratio: f64) -> FilterType {
    let whole = ratio.round();
    if whole >= 1.0 && (ratio - whole).abs() < 1e-9 {
        FilterType::Nearest
    } else {
        FilterType::Lanczos3
    }
}

/// Desktop length → pixel length at `scale` (at least 1 px).
pub(crate) fn to_px(len: u32, scale: f64) -> u32 {
    (f64::from(len) * scale).round().max(1.0) as u32
}

/// Non-negative desktop offset → pixel offset at `scale`.
pub(crate) fn offset_px(offset: i32, scale: f64) -> u32 {
    (f64::from(offset) * scale).round().max(0.0) as u32
}

/// How several selected areas are combined into one image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MultiLayout {
    /// Keep the areas' real relative positions; gaps get `GapFill`.
    #[default]
    KeepPositions,
    /// One column, top to bottom, in selection order.
    StackVertical,
    /// Row-major grid with ceil(sqrt(n)) columns.
    StackGrid,
}

/// Compose several areas into one image at a single scale: the highest needed
/// (`Native`) or 1.0 (`Standard`).
pub fn compose_areas(
    frames: &FrozenFrames,
    areas: &[Rect],
    layout: MultiLayout,
    fill: GapFill,
    padding: u32,
    resolution: OutputResolution,
) -> Result<RgbaImage> {
    let areas: Vec<Rect> = areas.iter().copied().filter(|a| !a.is_empty()).collect();
    if areas.is_empty() {
        return Err(Error::EmptySelection);
    }
    let native = areas
        .iter()
        .filter_map(|a| frames.max_scale_for(a))
        .reduce(f64::max)
        .ok_or(Error::OutsideScreens)?;
    let scale = match resolution {
        OutputResolution::Native => native,
        OutputResolution::Standard => 1.0,
    };
    Ok(match layout {
        MultiLayout::KeepPositions => keep_positions(frames, &areas, fill, scale),
        MultiLayout::StackVertical => {
            stack(&crop_each(frames, &areas, fill, scale), 1, fill, padding)
        }
        MultiLayout::StackGrid => {
            let cols = (areas.len() as f64).sqrt().ceil() as usize;
            stack(&crop_each(frames, &areas, fill, scale), cols, fill, padding)
        }
    })
}

fn crop_each(frames: &FrozenFrames, areas: &[Rect], fill: GapFill, scale: f64) -> Vec<RgbaImage> {
    areas
        .iter()
        .map(|a| crop_at(frames, *a, fill, scale))
        .collect()
}

fn keep_positions(frames: &FrozenFrames, areas: &[Rect], fill: GapFill, scale: f64) -> RgbaImage {
    let bbox = union_all(areas).expect("areas is non-empty");
    let mut out = RgbaImage::from_pixel(
        to_px(bbox.width, scale),
        to_px(bbox.height, scale),
        fill.rgba(),
    );
    for area in areas {
        let piece = crop_at(frames, *area, fill, scale);
        let dx = offset_px(area.x - bbox.x, scale);
        let dy = offset_px(area.y - bbox.y, scale);
        imageops::replace(&mut out, &piece, i64::from(dx), i64::from(dy));
    }
    out
}

/// Lay pieces out row-major in `cols` columns; each cell is top-left aligned.
fn stack(pieces: &[RgbaImage], cols: usize, fill: GapFill, padding: u32) -> RgbaImage {
    let rows = pieces.len().div_ceil(cols);
    let mut col_w = vec![0u32; cols];
    let mut row_h = vec![0u32; rows];
    for (i, p) in pieces.iter().enumerate() {
        col_w[i % cols] = col_w[i % cols].max(p.width());
        row_h[i / cols] = row_h[i / cols].max(p.height());
    }
    let width = col_w.iter().sum::<u32>() + padding * (cols as u32 - 1);
    let height = row_h.iter().sum::<u32>() + padding * (rows as u32 - 1);
    let mut out = RgbaImage::from_pixel(width, height, fill.rgba());
    for (i, p) in pieces.iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        let x = col_w[..c].iter().sum::<u32>() + padding * c as u32;
        let y = row_h[..r].iter().sum::<u32>() + padding * r as u32;
        imageops::replace(&mut out, p, i64::from(x), i64::from(y));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frames::MonitorFrame;
    use image::{Rgba, RgbaImage};

    const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
    const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);

    fn mon(id: u32, bounds: Rect, scale: u32, color: Rgba<u8>) -> MonitorFrame {
        MonitorFrame {
            monitor_id: id,
            bounds,
            image: RgbaImage::from_pixel(bounds.width * scale, bounds.height * scale, color),
        }
    }

    fn close(a: Rgba<u8>, b: Rgba<u8>) -> bool {
        a.0.iter().zip(b.0.iter()).all(|(x, y)| x.abs_diff(*y) <= 2)
    }

    #[test]
    fn crop_single_monitor_exact_pixels() {
        let mut m = mon(1, Rect::new(0, 0, 100, 100), 1, BLUE);
        m.image.put_pixel(10, 20, RED);
        let frames = FrozenFrames { frames: vec![m] };
        let out = crop(
            &frames,
            Rect::new(10, 20, 5, 5),
            GapFill::Black,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (5, 5));
        assert_eq!(*out.get_pixel(0, 0), RED);
        assert_eq!(*out.get_pixel(1, 1), BLUE);
    }

    #[test]
    fn crop_hidpi_keeps_native_resolution() {
        let frames = FrozenFrames {
            frames: vec![mon(1, Rect::new(0, 0, 100, 50), 2, BLUE)],
        };
        let out = crop(
            &frames,
            Rect::new(10, 10, 20, 10),
            GapFill::Black,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (40, 20));
    }

    #[test]
    fn crop_across_mixed_dpi_monitors_uses_highest_scale() {
        let frames = FrozenFrames {
            frames: vec![
                mon(1, Rect::new(0, 0, 100, 100), 1, RED),
                mon(2, Rect::new(100, 0, 100, 100), 2, BLUE),
            ],
        };
        let out = crop(
            &frames,
            Rect::new(90, 0, 20, 10),
            GapFill::Black,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (40, 20));
        assert!(close(*out.get_pixel(5, 5), RED));
        assert!(close(*out.get_pixel(30, 5), BLUE));
    }

    #[test]
    fn crop_fills_gaps_between_monitors() {
        let frames = FrozenFrames {
            frames: vec![
                mon(1, Rect::new(0, 0, 100, 100), 1, RED),
                mon(2, Rect::new(200, 0, 100, 100), 1, BLUE),
            ],
        };
        let out = crop(
            &frames,
            Rect::new(50, 0, 200, 10),
            GapFill::Transparent,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (200, 10));
        assert_eq!(*out.get_pixel(10, 5), RED);
        assert_eq!(out.get_pixel(100, 5).0[3], 0);
        assert_eq!(*out.get_pixel(190, 5), BLUE);
    }

    #[test]
    fn crop_rejects_empty_and_offscreen() {
        let frames = FrozenFrames {
            frames: vec![mon(1, Rect::new(0, 0, 10, 10), 1, RED)],
        };
        assert!(matches!(
            crop(
                &frames,
                Rect::new(0, 0, 0, 5),
                GapFill::Black,
                OutputResolution::Native
            ),
            Err(Error::EmptySelection)
        ));
        assert!(matches!(
            crop(
                &frames,
                Rect::new(50, 50, 5, 5),
                GapFill::Black,
                OutputResolution::Native
            ),
            Err(Error::OutsideScreens)
        ));
    }

    #[test]
    fn gap_fill_colors() {
        assert_eq!(GapFill::Black.rgba(), Rgba([0, 0, 0, 255]));
        assert_eq!(GapFill::Transparent.rgba().0[3], 0);
        assert_eq!(GapFill::White.rgba(), Rgba([255, 255, 255, 255]));
        assert_eq!(
            serde_json::to_string(&GapFill::Transparent).unwrap(),
            "\"transparent\""
        );
    }

    #[test]
    fn standard_on_hidpi_gives_desktop_units() {
        let frames = FrozenFrames {
            frames: vec![mon(1, Rect::new(0, 0, 100, 50), 2, BLUE)],
        };
        let out = crop(
            &frames,
            Rect::new(10, 10, 20, 10),
            GapFill::Black,
            OutputResolution::Standard,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (20, 10));
        assert!(close(*out.get_pixel(5, 5), BLUE));
    }

    #[test]
    fn standard_across_mixed_dpi_places_marker_exactly() {
        // Monitor 1 is 1x; marker at image (95, 4) is desktop (95, 4).
        let mut m1 = mon(1, Rect::new(0, 0, 100, 100), 1, RED);
        m1.image.put_pixel(95, 4, GREEN);
        let frames = FrozenFrames {
            frames: vec![m1, mon(2, Rect::new(100, 0, 100, 100), 2, BLUE)],
        };
        let out = crop(
            &frames,
            Rect::new(90, 0, 20, 10),
            GapFill::Black,
            OutputResolution::Standard,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (20, 10));
        // Desktop (95, 4) -> output (5, 4).
        assert_eq!(*out.get_pixel(5, 4), GREEN);
        assert_eq!(*out.get_pixel(4, 4), RED);
        assert_eq!(*out.get_pixel(6, 4), RED);
        assert!(close(*out.get_pixel(15, 5), BLUE));
    }

    const GREEN: Rgba<u8> = Rgba([0, 255, 0, 255]);

    #[test]
    fn mixed_dpi_marker_lands_at_exact_offsets() {
        // Monitor 2 is 2x: a marker at image (20, 30) is desktop (110, 15).
        let mut m2 = mon(2, Rect::new(100, 0, 100, 100), 2, BLUE);
        m2.image.put_pixel(20, 30, GREEN);
        let frames = FrozenFrames {
            frames: vec![mon(1, Rect::new(0, 0, 100, 100), 1, RED), m2],
        };
        let out = crop(
            &frames,
            Rect::new(90, 0, 40, 30),
            GapFill::Black,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (80, 60));
        // Desktop (110, 15) -> output ((110 - 90) * 2, 15 * 2) = (40, 30).
        assert_eq!(*out.get_pixel(40, 30), GREEN);
        assert_eq!(*out.get_pixel(39, 30), BLUE);
        assert_eq!(*out.get_pixel(41, 30), BLUE);
        assert_eq!(*out.get_pixel(40, 29), BLUE);
        assert_eq!(*out.get_pixel(40, 31), BLUE);
        // Left-monitor part occupies output columns 0..20 (desktop 90..100).
        assert!(close(*out.get_pixel(5, 5), RED));
    }

    #[test]
    fn partly_offscreen_negative_origin_places_content_and_gap() {
        // Monitor at x=-50, 2x. Marker at image (10, 20) is desktop (-45, 10).
        let mut m = mon(1, Rect::new(-50, 0, 100, 100), 2, BLUE);
        m.image.put_pixel(10, 20, GREEN);
        let frames = FrozenFrames { frames: vec![m] };
        // Area x -60..-20, y 5..25: only x -50..-20 is on-screen.
        let out = crop(
            &frames,
            Rect::new(-60, 5, 40, 20),
            GapFill::Transparent,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (80, 40));
        // Off-screen gap: output columns 0..20 (desktop -60..-50).
        assert_eq!(out.get_pixel(0, 0).0[3], 0);
        assert_eq!(out.get_pixel(19, 39).0[3], 0);
        // On-screen content starts at output column 20.
        assert_eq!(*out.get_pixel(20, 0), BLUE);
        // Marker: desktop (-45, 10) -> output ((-45 + 60) * 2, (10 - 5) * 2) = (30, 10).
        assert_eq!(*out.get_pixel(30, 10), GREEN);
        assert_eq!(*out.get_pixel(29, 10), BLUE);
        assert_eq!(*out.get_pixel(31, 10), BLUE);
        assert_eq!(*out.get_pixel(30, 9), BLUE);
        assert_eq!(*out.get_pixel(30, 11), BLUE);
    }

    #[test]
    fn integer_upscale_repeats_pixels_exactly() {
        // 1x monitor with a checkerboard; a 2x monitor next to it makes Native 2.0.
        let mut m1 = mon(1, Rect::new(0, 0, 4, 4), 1, RED);
        for (x, y, p) in m1.image.enumerate_pixels_mut() {
            if (x + y) % 2 == 0 {
                *p = BLUE;
            }
        }
        let frames = FrozenFrames {
            frames: vec![m1, mon(2, Rect::new(4, 0, 4, 4), 2, GREEN)],
        };
        let out = crop(
            &frames,
            Rect::new(0, 0, 8, 4),
            GapFill::Black,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (16, 8));
        for y in 0..8 {
            for x in 0..8 {
                let want = if (x / 2 + y / 2) % 2 == 0 { BLUE } else { RED };
                assert_eq!(*out.get_pixel(x, y), want, "pixel ({x}, {y})");
            }
        }
    }

    /// The row-copy path gives exactly what `imageops` gave before it.
    #[test]
    fn blit_matches_imageops_copy_and_nearest_upscale() {
        let src = RgbaImage::from_fn(37, 23, |x, y| {
            Rgba([
                (x * 7) as u8,
                (y * 11) as u8,
                (x * y) as u8,
                200 + (x % 50) as u8,
            ])
        });
        for k in 1..=3u32 {
            let (sx, sy, sw, sh) = (5, 3, 20, 13);
            let mut fast = RgbaImage::from_pixel(80, 50, BLUE);
            assert!(blit_scaled(&mut fast, &src, (sx, sy, sw, sh), (4, 6), k));
            let mut slow = RgbaImage::from_pixel(80, 50, BLUE);
            let piece = imageops::crop_imm(&src, sx, sy, sw, sh).to_image();
            let piece = imageops::resize(&piece, sw * k, sh * k, FilterType::Nearest);
            imageops::replace(&mut slow, &piece, 4, 6);
            assert!(fast == slow, "k = {k}");
        }
        let mut out = RgbaImage::new(10, 10);
        assert!(!blit_scaled(&mut out, &src, (0, 0, 6, 6), (0, 0), 2));
        assert!(!blit_scaled(&mut out, &src, (30, 0, 10, 1), (0, 0), 1));
        assert!(out.pixels().all(|p| p.0 == [0, 0, 0, 0]), "nothing written");
    }

    #[test]
    fn resize_filter_choice() {
        assert_eq!(resize_filter(2.0), FilterType::Nearest);
        assert_eq!(resize_filter(3.0), FilterType::Nearest);
        assert_eq!(resize_filter(1.5), FilterType::Lanczos3);
        assert_eq!(resize_filter(0.5), FilterType::Lanczos3);
    }

    #[test]
    fn spans_share_edges_at_fractional_scales() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5] {
            for offset in 0..40 {
                for len in 1..40 {
                    let (a_start, a_len) = span(offset, len, scale);
                    let (b_start, _) = span(offset + len as i32, 1, scale);
                    assert_eq!(
                        a_start + a_len,
                        b_start,
                        "scale {scale} offset {offset} len {len}"
                    );
                }
            }
        }
    }

    #[test]
    fn no_seam_between_monitors_at_fractional_scale() {
        // Three 1x monitors side by side; a 1.25x monitor below makes Native 1.25.
        // Old per-piece rounding left output column 2 unfilled.
        let frames = FrozenFrames {
            frames: vec![
                mon(1, Rect::new(0, 0, 1, 8), 1, RED),
                mon(2, Rect::new(1, 0, 1, 8), 1, RED),
                mon(3, Rect::new(2, 0, 6, 8), 1, RED),
                MonitorFrame {
                    monitor_id: 4,
                    bounds: Rect::new(0, 8, 8, 8),
                    image: RgbaImage::from_pixel(10, 10, RED),
                },
            ],
        };
        let out = crop(
            &frames,
            Rect::new(0, 0, 8, 16),
            GapFill::Transparent,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (10, 20));
        for (x, y, p) in out.enumerate_pixels() {
            assert_eq!(p.0[3], 255, "gap pixel at ({x}, {y})");
        }
    }

    fn single_red_screen() -> FrozenFrames {
        FrozenFrames {
            frames: vec![mon(1, Rect::new(0, 0, 100, 100), 1, RED)],
        }
    }

    #[test]
    fn keep_positions_preserves_layout_and_fills_gaps() {
        let frames = single_red_screen();
        let areas = [Rect::new(0, 0, 10, 10), Rect::new(30, 0, 10, 10)];
        let out = compose_areas(
            &frames,
            &areas,
            MultiLayout::KeepPositions,
            GapFill::White,
            0,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (40, 10));
        assert_eq!(*out.get_pixel(5, 5), RED);
        assert_eq!(*out.get_pixel(15, 5), GapFill::White.rgba());
        assert_eq!(*out.get_pixel(35, 5), RED);
    }

    #[test]
    fn stack_vertical_sizes_and_padding() {
        let frames = single_red_screen();
        let areas = [Rect::new(0, 0, 10, 10), Rect::new(20, 20, 20, 5)];
        let out = compose_areas(
            &frames,
            &areas,
            MultiLayout::StackVertical,
            GapFill::Black,
            4,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (20, 19));
        assert_eq!(*out.get_pixel(15, 5), GapFill::Black.rgba());
        assert_eq!(*out.get_pixel(0, 12), GapFill::Black.rgba());
        assert_eq!(*out.get_pixel(0, 14), RED);
    }

    #[test]
    fn stack_grid_uses_square_ish_columns() {
        let frames = single_red_screen();
        let areas = [
            Rect::new(0, 0, 10, 10),
            Rect::new(20, 0, 10, 10),
            Rect::new(40, 0, 10, 10),
        ];
        let out = compose_areas(
            &frames,
            &areas,
            MultiLayout::StackGrid,
            GapFill::Black,
            2,
            OutputResolution::Native,
        )
        .unwrap();
        assert_eq!(out.dimensions(), (22, 22));
        assert_eq!(*out.get_pixel(15, 15), GapFill::Black.rgba());
    }

    #[test]
    fn single_area_matches_crop() {
        let frames = single_red_screen();
        let area = Rect::new(5, 5, 20, 10);
        let a = compose_areas(
            &frames,
            &[area],
            MultiLayout::KeepPositions,
            GapFill::Black,
            0,
            OutputResolution::Native,
        )
        .unwrap();
        let b = crop(&frames, area, GapFill::Black, OutputResolution::Native).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn compose_rejects_empty_and_offscreen() {
        let frames = single_red_screen();
        assert!(matches!(
            compose_areas(
                &frames,
                &[Rect::new(0, 0, 0, 0)],
                MultiLayout::KeepPositions,
                GapFill::Black,
                0,
                OutputResolution::Native,
            ),
            Err(Error::EmptySelection)
        ));
        assert!(matches!(
            compose_areas(
                &frames,
                &[Rect::new(500, 500, 5, 5)],
                MultiLayout::StackVertical,
                GapFill::Black,
                0,
                OutputResolution::Native,
            ),
            Err(Error::OutsideScreens)
        ));
    }
}
