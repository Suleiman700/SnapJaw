//! The `tesseract` command-line program (spec §9: user-installed, not bundled).
//! The image goes in on stdin and the text comes back on stdout, so nothing is
//! written to disk. Selected on Linux; compiled everywhere so it can be tested.

use super::{Availability, OcrEngine, clean_text};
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

fn run(program: &Path, png: Vec<u8>) -> Result<Vec<u8>> {
    let mut child = Command::new(program)
        .args(["stdin", "stdout"])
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
        let stdout = run(&self.program, png)?;
        Ok(clean_text(&String::from_utf8_lossy(&stdout)))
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

    #[test]
    fn small_images_are_doubled() {
        let small = RgbaImage::new(300, 100);
        assert_eq!(prepare(&small).dimensions(), (600, 200));
        let big = RgbaImage::new(2400, 100);
        assert_eq!(prepare(&big).dimensions(), (2400, 100));
    }
}
