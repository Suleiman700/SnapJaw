//! macOS: the Vision framework's text recogniser (`VNRecognizeTextRequest`).

use super::{
    Availability, OcrEngine, RecognizedLine, TextLine, from_normalized_bottom_left, reading_order,
};
use crate::error::{Error, Result};
use image::RgbaImage;
use objc2::AnyThread;
use objc2::rc::autoreleasepool;
use objc2_core_foundation::{CFData, CFRetained};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo,
};
use objc2_foundation::{NSArray, NSDictionary};
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};

pub struct VisionEngine;

impl OcrEngine for VisionEngine {
    fn availability(&self) -> Availability {
        // Vision ships with macOS 10.15+; SnapJaw needs 14.
        Availability::Ready
    }

    fn recognize(&self, image: &RgbaImage) -> Result<String> {
        let found = autoreleasepool(|_| observe(image))?;
        // Vision boxes are normalised with the origin at the bottom left.
        let lines = found
            .into_iter()
            .map(|(b, text)| TextLine {
                x: b.x,
                y: 1.0 - (b.y + b.height),
                width: b.width,
                height: b.height,
                text,
            })
            .collect();
        Ok(reading_order(lines))
    }

    fn recognize_lines(&self, image: &RgbaImage) -> Result<Vec<RecognizedLine>> {
        let found = autoreleasepool(|_| observe(image))?;
        let (w, h) = image.dimensions();
        // Vision reports line boxes only (no words on this path).
        Ok(found
            .into_iter()
            .filter(|(_, text)| !text.trim().is_empty())
            .map(|(b, text)| RecognizedLine {
                bounds: from_normalized_bottom_left(b.x, b.y, b.width, b.height, w, h),
                words: Vec::new(),
                text,
            })
            .collect())
    }
}

/// A Vision box: normalised, origin at the bottom left.
struct Normalized {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Wrap the RGBA pixels in a `CGImage` (alpha ignored: captures are opaque).
fn cg_image(image: &RgbaImage) -> Option<CFRetained<CGImage>> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    let data = CFData::from_bytes(image.as_raw());
    let provider = CGDataProvider::with_cf_data(Some(&data))?;
    let space = CGColorSpace::new_device_rgb()?;
    // SAFETY: `provider` holds w*h*4 bytes laid out as 8-bit RGBX rows of w*4
    // bytes; a null `decode` array means "no remapping".
    unsafe {
        CGImage::new(
            w,
            h,
            8,
            32,
            w * 4,
            Some(&space),
            CGBitmapInfo(CGImageAlphaInfo::NoneSkipLast.0),
            Some(&provider),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}

/// Every text observation's box and best reading.
fn observe(image: &RgbaImage) -> Result<Vec<(Normalized, String)>> {
    let cg = cg_image(image).ok_or_else(|| Error::Ocr("could not prepare the image".into()))?;
    let request = VNRecognizeTextRequest::new();
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    request.setUsesLanguageCorrection(true);
    request.setAutomaticallyDetectsLanguage(true);
    let options = NSDictionary::new();
    // SAFETY: a valid CGImage and an empty options dictionary of the right type.
    let handler = unsafe {
        VNImageRequestHandler::initWithCGImage_options(
            VNImageRequestHandler::alloc(),
            &cg,
            &options,
        )
    };
    let as_request: &VNRequest = &request;
    let requests = NSArray::from_slice(&[as_request]);
    handler
        .performRequests_error(&requests)
        .map_err(|e| Error::Ocr(e.localizedDescription().to_string()))?;
    let Some(results) = request.results() else {
        return Ok(Vec::new());
    };
    let mut lines = Vec::new();
    for observation in results.iter() {
        let candidates = observation.topCandidates(1);
        let Some(best) = candidates.firstObject() else {
            continue;
        };
        // SAFETY: plain getter on a live observation.
        let b = unsafe { observation.boundingBox() };
        lines.push((
            Normalized {
                x: b.origin.x,
                y: b.origin.y,
                width: b.size.width,
                height: b.size.height,
            },
            best.string().to_string(),
        ));
    }
    Ok(lines)
}
