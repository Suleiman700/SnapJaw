//! Text recognition (spec §3 `ocr/`): one engine per platform behind
//! `OcrEngine` — macOS Vision, Windows.Media.Ocr, and the user-installed
//! `tesseract` CLI on Linux. Engines are synchronous; callers run them off the UI
//! thread. Recognised text is user content: never log it (log lengths and
//! durations only).

#[cfg(target_os = "macos")]
mod macos;
pub mod tesseract;
#[cfg(windows)]
mod winrt;

use crate::error::{Error, Result};
use crate::geometry::Rect;
use image::RgbaImage;
use image::imageops;

/// Whether an engine can run on this machine right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Ready,
    /// Not usable; the text tells the user what to do (no paths, no content).
    Missing(&'static str),
}

pub trait OcrEngine: Send + Sync {
    fn availability(&self) -> Availability;
    /// Recognise every line of text in `image`, in reading order, lines joined
    /// with `\n`. An image without text gives an empty string.
    fn recognize(&self, image: &RgbaImage) -> Result<String>;
    /// Every recognised line with its box (and its words' boxes where the engine
    /// gives them) in pixels of `image`. No text gives an empty list.
    fn recognize_lines(&self, image: &RgbaImage) -> Result<Vec<RecognizedLine>>;
}

/// The engine for this platform.
pub fn platform_engine() -> Box<dyn OcrEngine> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::VisionEngine)
    }
    #[cfg(windows)]
    {
        Box::new(winrt::WindowsEngine)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Box::new(tesseract::TesseractEngine::new())
    }
}

/// The part of a `image_width` × `image_height` image covered by a box in image
/// pixels (fractions allowed, any sign), rounded outwards and clamped. `None` when
/// nothing is left.
pub fn pixel_area(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    image_width: u32,
    image_height: u32,
) -> Option<Rect> {
    if ![x, y, width, height].iter().all(|v| v.is_finite()) {
        return None;
    }
    let (x0, x1) = (x.min(x + width), x.max(x + width));
    let (y0, y1) = (y.min(y + height), y.max(y + height));
    let left = x0.floor().clamp(0.0, f64::from(image_width)) as u32;
    let top = y0.floor().clamp(0.0, f64::from(image_height)) as u32;
    let right = x1.ceil().clamp(0.0, f64::from(image_width)) as u32;
    let bottom = y1.ceil().clamp(0.0, f64::from(image_height)) as u32;
    (right > left && bottom > top)
        .then(|| Rect::new(left as i32, top as i32, right - left, bottom - top))
}

/// `area` of `image` (image pixels), or the whole image for `None`.
pub fn crop_area(image: &RgbaImage, area: Option<Rect>) -> Result<RgbaImage> {
    let Some(area) = area else {
        return Ok(image.clone());
    };
    let full = Rect::new(0, 0, image.width(), image.height());
    let r = area.intersect(&full).ok_or(Error::EmptySelection)?;
    Ok(imageops::crop_imm(image, r.x as u32, r.y as u32, r.width, r.height).to_image())
}

/// One recognised line. Box in any unit with a top-left origin.
#[derive(Clone, PartialEq)]
pub struct TextLine {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub text: String,
}

// Recognised text is private: `Debug` shows the geometry only.
impl std::fmt::Debug for TextLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextLine")
            .field("x", &self.x)
            .field("y", &self.y)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("chars", &self.text.chars().count())
            .finish()
    }
}

/// A box in image pixels, origin at the top left (fractions allowed).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PixelBox {
    /// Every coordinate times `k` (e.g. back from a resized image).
    pub fn scaled(self, k: f64) -> Self {
        Self {
            x: self.x * k,
            y: self.y * k,
            width: self.width * k,
            height: self.height * k,
        }
    }

    pub fn offset(self, dx: f64, dy: f64) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }

    /// The smallest box holding both.
    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self {
            x,
            y,
            width: (self.x + self.width).max(other.x + other.width) - x,
            height: (self.y + self.height).max(other.y + other.height) - y,
        }
    }
}

/// A normalised box with the origin at the bottom left (Vision) in pixels of an
/// `image_width` × `image_height` image.
pub fn from_normalized_bottom_left(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    image_width: u32,
    image_height: u32,
) -> PixelBox {
    let (w, h) = (f64::from(image_width), f64::from(image_height));
    PixelBox {
        x: x * w,
        y: (1.0 - (y + height)) * h,
        width: width * w,
        height: height * h,
    }
}

/// One recognised line with its geometry in image pixels.
#[derive(Clone, PartialEq)]
pub struct RecognizedLine {
    pub bounds: PixelBox,
    /// Word boxes, when the engine reports them (empty otherwise).
    pub words: Vec<PixelBox>,
    pub text: String,
}

// Recognised text is private: `Debug` shows the geometry only.
impl std::fmt::Debug for RecognizedLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecognizedLine")
            .field("bounds", &self.bounds)
            .field("words", &self.words)
            .field("chars", &self.text.chars().count())
            .finish()
    }
}

/// The box around a line's words (`None` without words).
pub fn line_from_words(words: &[PixelBox]) -> Option<PixelBox> {
    words.iter().copied().reduce(PixelBox::union)
}

/// The boxes covering the text: each line's words, or the whole line when the
/// engine gave no words for it.
pub fn text_boxes(lines: &[RecognizedLine]) -> Vec<PixelBox> {
    lines
        .iter()
        .flat_map(|l| {
            if l.words.is_empty() {
                vec![l.bounds]
            } else {
                l.words.clone()
            }
        })
        .collect()
}

/// Join lines top to bottom. Lines whose vertical centres lie within half a line
/// height of each other form one row (left to right, joined by a space).
pub fn reading_order(mut lines: Vec<TextLine>) -> String {
    lines.retain(|l| !l.text.trim().is_empty());
    lines.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut rows: Vec<Vec<TextLine>> = Vec::new();
    for line in lines {
        let centre = line.y + line.height / 2.0;
        let same_row = rows.last().is_some_and(|row| {
            let first = &row[0];
            let first_centre = first.y + first.height / 2.0;
            (centre - first_centre).abs() <= first.height.min(line.height) / 2.0
        });
        match rows.last_mut() {
            Some(row) if same_row => row.push(line),
            _ => rows.push(vec![line]),
        }
    }
    rows.into_iter()
        .map(|mut row| {
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            row.iter()
                .map(|l| l.text.trim())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Normalise engine output: `\n` line ends, no trailing spaces, no form feeds, no
/// leading or trailing blank lines.
pub fn clean_text(raw: &str) -> String {
    let lines: Vec<&str> = raw
        .split('\n')
        .map(|l| l.trim_end_matches(['\r', ' ', '\t', '\u{c}']))
        .collect();
    lines.join("\n").trim_matches('\n').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn line(x: f64, y: f64, text: &str) -> TextLine {
        TextLine {
            x,
            y,
            width: 50.0,
            height: 10.0,
            text: text.into(),
        }
    }

    #[test]
    fn reading_order_is_rows_then_columns() {
        let text = reading_order(vec![
            line(60.0, 31.0, "right"),
            line(0.0, 0.0, "Title"),
            line(0.0, 30.0, "left"),
            line(0.0, 60.0, "  last  "),
            line(0.0, 90.0, "   "),
        ]);
        assert_eq!(text, "Title\nleft right\nlast");
        assert_eq!(reading_order(Vec::new()), "");
    }

    #[test]
    fn text_line_debug_hides_the_text() {
        let dbg = format!("{:?}", line(0.0, 0.0, "secret invoice"));
        assert!(!dbg.contains("secret"));
        assert!(dbg.contains("chars: 14"));
    }

    #[test]
    fn clean_text_normalises_engine_output() {
        assert_eq!(clean_text("\nHello  \r\nWorld\t\n\n\u{c}"), "Hello\nWorld");
        assert_eq!(clean_text("a\n\nb"), "a\n\nb");
        assert_eq!(clean_text(" \n\u{c}"), "");
    }

    #[test]
    fn pixel_area_rounds_outwards_and_clamps() {
        assert_eq!(
            pixel_area(1.5, 2.2, 3.0, 4.0, 100, 100),
            Some(Rect::new(1, 2, 4, 5))
        );
        assert_eq!(
            pixel_area(90.0, 90.0, -10.0, -20.0, 100, 100),
            Some(Rect::new(80, 70, 10, 20))
        );
        assert_eq!(
            pixel_area(-5.0, -5.0, 500.0, 500.0, 40, 30),
            Some(Rect::new(0, 0, 40, 30))
        );
        assert_eq!(pixel_area(200.0, 0.0, 5.0, 5.0, 100, 100), None);
        assert_eq!(pixel_area(1.0, 1.0, 0.0, 5.0, 100, 100), None);
        assert_eq!(pixel_area(f64::NAN, 1.0, 5.0, 5.0, 100, 100), None);
    }

    fn bx(x: f64, y: f64, width: f64, height: f64) -> PixelBox {
        PixelBox {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn normalized_bottom_left_boxes_become_pixels() {
        // Vision: origin bottom left, 0..1. A box at the top-left quarter of 200×100.
        assert_eq!(
            from_normalized_bottom_left(0.0, 0.5, 0.5, 0.5, 200, 100),
            bx(0.0, 0.0, 100.0, 50.0)
        );
        // Bottom-right strip: y = 0 is the image's last row.
        assert_eq!(
            from_normalized_bottom_left(0.75, 0.0, 0.25, 0.1, 200, 100),
            bx(150.0, 90.0, 50.0, 10.0)
        );
    }

    #[test]
    fn pixel_boxes_scale_move_and_join() {
        assert_eq!(
            bx(10.0, 20.0, 30.0, 40.0).scaled(0.5),
            bx(5.0, 10.0, 15.0, 20.0)
        );
        assert_eq!(
            bx(1.0, 2.0, 3.0, 4.0).offset(10.0, 20.0),
            bx(11.0, 22.0, 3.0, 4.0)
        );
        assert_eq!(
            bx(0.0, 5.0, 10.0, 5.0).union(bx(20.0, 0.0, 5.0, 5.0)),
            bx(0.0, 0.0, 25.0, 10.0)
        );
    }

    #[test]
    fn line_box_is_the_union_of_its_words() {
        // Windows reports word boxes only, in pixels of a possibly shrunk image.
        let words = [bx(10.0, 4.0, 20.0, 8.0), bx(40.0, 2.0, 10.0, 12.0)];
        assert_eq!(line_from_words(&words), Some(bx(10.0, 2.0, 40.0, 12.0)));
        assert_eq!(line_from_words(&[]), None);
        // Shrunk to half for the engine: scale by 2 to get back to the image.
        assert_eq!(words[0].scaled(2.0), bx(20.0, 8.0, 40.0, 16.0));
    }

    #[test]
    fn text_boxes_prefer_words_over_lines() {
        let lines = vec![
            RecognizedLine {
                bounds: bx(0.0, 0.0, 100.0, 10.0),
                words: vec![bx(0.0, 0.0, 40.0, 10.0), bx(50.0, 0.0, 50.0, 10.0)],
                text: "two words".into(),
            },
            RecognizedLine {
                bounds: bx(0.0, 20.0, 60.0, 10.0),
                words: Vec::new(),
                text: "line".into(),
            },
        ];
        assert_eq!(
            text_boxes(&lines),
            vec![
                bx(0.0, 0.0, 40.0, 10.0),
                bx(50.0, 0.0, 50.0, 10.0),
                bx(0.0, 20.0, 60.0, 10.0)
            ]
        );
    }

    #[test]
    fn recognized_line_debug_hides_the_text() {
        let line = RecognizedLine {
            bounds: bx(0.0, 0.0, 1.0, 1.0),
            words: Vec::new(),
            text: "secret invoice".into(),
        };
        let dbg = format!("{line:?}");
        assert!(!dbg.contains("secret"));
        assert!(dbg.contains("chars: 14"));
    }

    #[test]
    fn crop_area_cuts_or_keeps_the_image() {
        let mut img = RgbaImage::from_pixel(10, 8, Rgba([0, 0, 0, 255]));
        img.put_pixel(3, 2, Rgba([255, 0, 0, 255]));
        assert_eq!(crop_area(&img, None).unwrap().dimensions(), (10, 8));
        let part = crop_area(&img, Some(Rect::new(3, 2, 4, 3))).unwrap();
        assert_eq!(part.dimensions(), (4, 3));
        assert_eq!(part.get_pixel(0, 0), &Rgba([255, 0, 0, 255]));
        let clipped = crop_area(&img, Some(Rect::new(8, 6, 10, 10))).unwrap();
        assert_eq!(clipped.dimensions(), (2, 2));
        assert!(matches!(
            crop_area(&img, Some(Rect::new(20, 20, 5, 5))),
            Err(Error::EmptySelection)
        ));
    }
}
