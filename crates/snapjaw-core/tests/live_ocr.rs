//! Live OCR checks against the real engine of this machine (macOS Vision,
//! Windows.Media.Ocr, or `tesseract`). Ignored by default:
//! `cargo test -p snapjaw-core --test live_ocr -- --ignored --nocapture`

use image::{Rgba, RgbaImage};
use snapjaw_core::ocr::{Availability, OcrEngine, platform_engine, tesseract::TesseractEngine};

/// 5×7 bitmap glyphs (one byte per row, low 5 bits, MSB = left).
fn glyph(c: char) -> [u8; 7] {
    match c {
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        _ => [0; 7],
    }
}

/// Black text on white, `scale` pixels per glyph dot, one line per entry.
fn render(lines: &[&str], scale: u32) -> RgbaImage {
    let cols = lines.iter().map(|l| l.len()).max().unwrap_or(0) as u32;
    let (cell_w, cell_h) = (6 * scale, 10 * scale);
    let mut img = RgbaImage::from_pixel(
        cols * cell_w + 4 * scale,
        lines.len() as u32 * cell_h + 4 * scale,
        Rgba([255, 255, 255, 255]),
    );
    for (row, line) in lines.iter().enumerate() {
        for (col, c) in line.chars().enumerate() {
            for (gy, bits) in glyph(c).iter().enumerate() {
                for gx in 0..5u32 {
                    if bits & (0x10 >> gx) == 0 {
                        continue;
                    }
                    let x0 = 2 * scale + col as u32 * cell_w + gx * scale;
                    let y0 = 2 * scale + row as u32 * cell_h + gy as u32 * scale;
                    for y in y0..y0 + scale {
                        for x in x0..x0 + scale {
                            img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
                        }
                    }
                }
            }
        }
    }
    img
}

fn check(engine: &dyn OcrEngine) {
    if let Availability::Missing(hint) = engine.availability() {
        panic!("engine unavailable: {hint}");
    }
    // Blocky letters are sometimes misread; the digits and the line order are reliable.
    let img = render(&["SNAP 42", "CROP 24"], 8);
    let started = std::time::Instant::now();
    let text = engine.recognize(&img).expect("recognize");
    // A test fixture, not user content, so printing it is fine.
    println!("{} ms: {text:?}", started.elapsed().as_millis());
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 2, "got {text:?}");
    assert!(lines[0].trim_end().ends_with("42"), "got {text:?}");
    assert!(lines[1].trim_end().ends_with("24"), "got {text:?}");
    let blank = RgbaImage::from_pixel(200, 100, Rgba([255, 255, 255, 255]));
    assert_eq!(engine.recognize(&blank).expect("blank").trim(), "");
}

#[test]
#[ignore = "needs the platform OCR engine"]
fn platform_engine_reads_rendered_text() {
    check(platform_engine().as_ref());
}

#[test]
#[ignore = "needs tesseract installed"]
fn tesseract_reads_rendered_text() {
    check(&TesseractEngine::new());
}
