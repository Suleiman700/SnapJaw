//! Windows 10+: Windows.Media.Ocr with the languages of the user's profile.
//! (Compile-unverified on Windows when this plan was written; see the task notes.)

use super::{Availability, OcrEngine, clean_text};
use crate::error::{Error, Result};
use crate::output::thumbnail;
use image::RgbaImage;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine as WinOcrEngine;
use windows::Storage::Streams::DataWriter;

pub const NO_LANGUAGE: &str = "Windows has no text-recognition language installed. In Settings → Time & language → Language & region, add a language that includes \"Optical character recognition\", then try again.";

pub struct WindowsEngine;

/// HRESULT only: Windows error messages can be localised but never carry the text.
fn win(e: windows::core::Error) -> Error {
    Error::Ocr(format!("HRESULT {:#010x}", e.code().0))
}

fn engine() -> Option<WinOcrEngine> {
    // Fails (null engine) when no installed language supports OCR.
    WinOcrEngine::TryCreateFromUserProfileLanguages().ok()
}

impl OcrEngine for WindowsEngine {
    fn availability(&self) -> Availability {
        if engine().is_some() {
            Availability::Ready
        } else {
            Availability::Missing(NO_LANGUAGE)
        }
    }

    fn recognize(&self, image: &RgbaImage) -> Result<String> {
        let engine = engine().ok_or(Error::OcrUnavailable(NO_LANGUAGE))?;
        // Larger images are rejected by the engine; scale them down to fit.
        let max = WinOcrEngine::MaxImageDimension().map_err(win)?;
        let image = if image.width().max(image.height()) > max {
            thumbnail(image, max)
        } else {
            image.clone()
        };
        let (w, h) = image.dimensions();
        let mut bgra = image.into_raw();
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        let writer = DataWriter::new().map_err(win)?;
        writer.WriteBytes(&bgra).map_err(win)?;
        let buffer = writer.DetachBuffer().map_err(win)?;
        let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            w as i32,
            h as i32,
            BitmapAlphaMode::Premultiplied,
        )
        .map_err(win)?;
        let result = engine
            .RecognizeAsync(&bitmap)
            .map_err(win)?
            .join()
            .map_err(win)?;
        let mut lines = Vec::new();
        for line in &result.Lines().map_err(win)? {
            lines.push(line.Text().map_err(win)?.to_string_lossy());
        }
        Ok(clean_text(&lines.join("\n")))
    }
}
