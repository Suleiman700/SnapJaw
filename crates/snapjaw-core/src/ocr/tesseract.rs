//! The `tesseract` command-line program (spec §9: user-installed, not bundled).
//! The image goes in on stdin and the text comes back on stdout, so nothing is
//! written to disk. Selected on Linux; compiled everywhere so it can be tested.

use super::{Availability, OcrEngine, PixelBox, RecognizedLine, clean_text};
use crate::error::{Error, Result};
use crate::output::{EncodeOptions, encode};
use image::RgbaImage;
use image::imageops::{self, FilterType};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const INSTALL_HINT: &str = "Text recognition needs Tesseract. Install it with your package manager (for example: sudo apt install tesseract-ocr), then try again.";

/// Tesseract reads screen-sized text better at twice the size.
const UPSCALE_BELOW: u32 = 2000;

/// Folders searched after `PATH` (desktop launchers often start apps with a short `PATH`).
const EXTRA_DIRS: [&str; 4] = [
    "/usr/bin",
    "/usr/local/bin",
    "/opt/homebrew/bin",
    "/snap/bin",
];

pub struct TesseractEngine {
    program: PathBuf,
}

impl TesseractEngine {
    /// Finds `tesseract` on `PATH` or in the usual folders.
    pub fn new() -> Self {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let dirs: Vec<PathBuf> = std::env::split_paths(&path)
            .chain(EXTRA_DIRS.iter().map(PathBuf::from))
            .collect();
        Self {
            program: find_program(&dirs).unwrap_or_else(|| PathBuf::from("tesseract")),
        }
    }

    pub fn with_program(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }
}

impl Default for TesseractEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// The first `tesseract` executable in `dirs`.
pub fn find_program(dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter()
        .map(|d| d.join(program_name()))
        .find(|p| p.is_file())
}

fn program_name() -> &'static str {
    if cfg!(windows) {
        "tesseract.exe"
    } else {
        "tesseract"
    }
}

/// The image tesseract reads: doubled when it is small.
pub fn prepare(image: &RgbaImage) -> RgbaImage {
    let (w, h) = image.dimensions();
    if w.max(h) >= UPSCALE_BELOW {
        return image.clone();
    }
    imageops::resize(image, w * 2, h * 2, FilterType::Triangle)
}

/// Lines and words from `tesseract … tsv` output (levels 4 and 5), with boxes
/// divided by `scale` (how much the image was enlarged for tesseract). Lines
/// without a word are left out; malformed rows are skipped.
pub fn parse_tsv(tsv: &str, scale: f64) -> Vec<RecognizedLine> {
    let mut lines: Vec<([u32; 4], RecognizedLine)> = Vec::new();
    for row in tsv.lines() {
        let cells: Vec<&str> = row.trim_end_matches('\r').split('\t').collect();
        if cells.len() < 12 {
            continue;
        }
        let nums: Option<Vec<u32>> = cells[..6].iter().map(|c| c.parse().ok()).collect();
        let geometry: Option<Vec<f64>> = cells[6..10].iter().map(|c| c.parse().ok()).collect();
        let (Some(nums), Some(g)) = (nums, geometry) else {
            continue;
        };
        let key = [nums[1], nums[2], nums[3], nums[4]];
        let bounds = PixelBox {
            x: g[0],
            y: g[1],
            width: g[2],
            height: g[3],
        }
        .scaled(1.0 / scale);
        match nums[0] {
            4 => lines.push((
                key,
                RecognizedLine {
                    bounds,
                    words: Vec::new(),
                    text: String::new(),
                },
            )),
            5 => {
                let word = cells[11..].join("\t");
                let word = word.trim();
                if word.is_empty() {
                    continue;
                }
                let Some((_, line)) = lines.iter_mut().rev().find(|(k, _)| *k == key) else {
                    continue;
                };
                line.words.push(bounds);
                if !line.text.is_empty() {
                    line.text.push(' ');
                }
                line.text.push_str(word);
            }
            _ => {}
        }
    }
    lines
        .into_iter()
        .map(|(_, line)| line)
        .filter(|line| !line.words.is_empty())
        .collect()
}

fn run(program: &Path, png: Vec<u8>, extra: &[&str]) -> Result<Vec<u8>> {
    let mut child = Command::new(program)
        .args(["stdin", "stdout"])
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied => {
                Error::OcrUnavailable(INSTALL_HINT)
            }
            _ => Error::Io(e),
        })?;
    let mut stdin = child.stdin.take().ok_or(Error::Ocr("no stdin".into()))?;
    // Write from another thread so a full stdout pipe cannot deadlock us.
    let writer = std::thread::spawn(move || stdin.write_all(&png));
    let output = child.wait_with_output()?;
    let _ = writer.join();
    if !output.status.success() {
        return Err(Error::Ocr(format!(
            "tesseract exited with {}",
            output.status
        )));
    }
    Ok(output.stdout)
}

impl OcrEngine for TesseractEngine {
    fn availability(&self) -> Availability {
        let ok = Command::new(&self.program)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            Availability::Ready
        } else {
            Availability::Missing(INSTALL_HINT)
        }
    }

    fn recognize(&self, image: &RgbaImage) -> Result<String> {
        let fast = EncodeOptions {
            png_level: 1,
            ..EncodeOptions::default()
        };
        let png = encode(&prepare(image), &fast)?;
        let stdout = run(&self.program, png, &[])?;
        Ok(clean_text(&String::from_utf8_lossy(&stdout)))
    }

    fn recognize_lines(&self, image: &RgbaImage) -> Result<Vec<RecognizedLine>> {
        let fast = EncodeOptions {
            png_level: 1,
            ..EncodeOptions::default()
        };
        let prepared = prepare(image);
        let scale = f64::from(prepared.width()) / f64::from(image.width().max(1));
        let png = encode(&prepared, &fast)?;
        let stdout = run(&self.program, png, &["tsv"])?;
        Ok(parse_tsv(&String::from_utf8_lossy(&stdout), scale))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn missing_program_is_unavailable_with_the_install_hint() {
        let engine = TesseractEngine::with_program("/nonexistent/snapjaw-no-tesseract");
        assert_eq!(engine.availability(), Availability::Missing(INSTALL_HINT));
        let img = RgbaImage::from_pixel(4, 4, Rgba([255, 255, 255, 255]));
        assert!(matches!(
            engine.recognize(&img),
            Err(Error::OcrUnavailable(INSTALL_HINT))
        ));
    }

    #[test]
    fn find_program_looks_in_the_given_folders() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(find_program(&[dir.path().to_path_buf()]), None);
        let exe = dir.path().join(program_name());
        std::fs::write(&exe, b"").unwrap();
        assert_eq!(
            find_program(&[PathBuf::from("/nonexistent"), dir.path().to_path_buf()]),
            Some(exe)
        );
    }

    /// `tesseract stdin stdout tsv` output for two lines (tabs; empty text cells kept).
    const TSV: &str = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
1\t1\t0\t0\t0\t0\t0\t0\t600\t200\t-1\t\n\
2\t1\t1\t0\t0\t0\t20\t30\t400\t100\t-1\t\n\
3\t1\t1\t1\t0\t0\t20\t30\t400\t100\t-1\t\n\
4\t1\t1\t1\t1\t0\t20\t30\t400\t40\t-1\t\n\
5\t1\t1\t1\t1\t1\t20\t30\t180\t40\t96.5\tSNAP\n\
5\t1\t1\t1\t1\t2\t220\t30\t200\t40\t95.1\t42\n\
4\t1\t1\t1\t2\t0\t20\t90\t400\t40\t-1\t\n\
5\t1\t1\t1\t2\t1\t20\t90\t180\t40\t93.0\tCROP\n\
5\t1\t1\t1\t2\t2\t220\t90\t200\t40\t-1\t  \n\
4\t1\t2\t1\t1\t0\t20\t150\t100\t20\t-1\t\n\
5\t1\t2\t1\t1\t1\t20\t150\t100\t20\t-1\t\n";

    fn bx(x: f64, y: f64, width: f64, height: f64) -> PixelBox {
        PixelBox {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn tsv_gives_lines_with_words_in_original_pixels() {
        // The image was doubled for tesseract: boxes come back halved.
        let lines = parse_tsv(TSV, 2.0);
        assert_eq!(lines.len(), 2, "the line without words is dropped");
        assert_eq!(lines[0].bounds, bx(10.0, 15.0, 200.0, 20.0));
        assert_eq!(
            lines[0].words,
            vec![bx(10.0, 15.0, 90.0, 20.0), bx(110.0, 15.0, 100.0, 20.0)]
        );
        assert_eq!(lines[0].text, "SNAP 42");
        assert_eq!(lines[1].bounds, bx(10.0, 45.0, 200.0, 20.0));
        assert_eq!(lines[1].words, vec![bx(10.0, 45.0, 90.0, 20.0)]);
        assert_eq!(lines[1].text, "CROP");
    }

    #[test]
    fn tsv_tolerates_junk() {
        assert!(parse_tsv("", 1.0).is_empty());
        assert!(parse_tsv("level\tpage_num\n", 1.0).is_empty());
        // A word without its line row, a short row and a bad number are skipped.
        let junk =
            "5\t1\t1\t1\t1\t1\t0\t0\t5\t5\t90\tx\n4\t1\n4\t1\t1\t1\t1\t0\tz\t0\t5\t5\t-1\t\n";
        assert!(parse_tsv(junk, 1.0).is_empty());
        // Windows line ends.
        let crlf = "4\t1\t1\t1\t1\t0\t0\t0\t9\t9\t-1\t\r\n5\t1\t1\t1\t1\t1\t1\t1\t4\t4\t90\tok\r\n";
        let lines = parse_tsv(crlf, 1.0);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "ok");
    }

    #[test]
    fn missing_program_has_no_boxes_either() {
        let engine = TesseractEngine::with_program("/nonexistent/snapjaw-no-tesseract");
        let img = RgbaImage::from_pixel(4, 4, Rgba([255, 255, 255, 255]));
        assert!(matches!(
            engine.recognize_lines(&img),
            Err(Error::OcrUnavailable(INSTALL_HINT))
        ));
    }

    #[test]
    fn small_images_are_doubled() {
        let small = RgbaImage::new(300, 100);
        assert_eq!(prepare(&small).dimensions(), (600, 200));
        let big = RgbaImage::new(2400, 100);
        assert_eq!(prepare(&big).dimensions(), (2400, 100));
    }
}
