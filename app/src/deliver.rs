//! Turning a composed image into files: the saved file and the history entry share
//! one expanded name. No Tauri types, so it is tested with temp folders.

use chrono::{DateTime, Local};
use image::RgbaImage;
use snapjaw_core::error::Result;
use snapjaw_core::filename::{NameContext, expand_pattern};
use snapjaw_core::history::{CaptureRecord, HistoryStore, NewCapture};
use snapjaw_core::mode::CaptureMode;
use snapjaw_core::output::{EncodeOptions, ImageFormat, encode, thumbnail, write_new_file};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Longest side of history thumbnails, in pixels.
pub const THUMB_SIDE: u32 = 320;

pub struct Captured {
    pub image: Arc<RgbaImage>,
    pub mode: CaptureMode,
    /// Raw app name for `{app}` and the history entry.
    pub app: Option<String>,
    pub at: DateTime<Local>,
}

/// File name (no extension) for this capture; `n` is the session counter and
/// `rand` the `{rand}` digits.
pub fn file_stem(pattern: &str, cap: &Captured, n: u32, rand: &str) -> String {
    expand_pattern(
        pattern,
        &NameContext {
            at: cap.at.naive_local(),
            mode: cap.mode,
            n,
            app: cap.app.as_deref(),
            rand,
        },
    )
}

/// Encode with the output settings and write `dir/<stem>.<ext>` without
/// overwriting anything.
pub fn save_file(
    dir: &Path,
    stem: &str,
    image: &RgbaImage,
    opts: &EncodeOptions,
) -> Result<PathBuf> {
    let bytes = encode(image, opts)?;
    write_new_file(dir, stem, opts.format.extension(), &bytes)
}

/// History always stores PNG (lossless) at the user's PNG level, plus a thumbnail.
pub fn add_to_history(
    store: &mut HistoryStore,
    cap: &Captured,
    stem: &str,
    png_level: u8,
) -> Result<CaptureRecord> {
    let png = EncodeOptions {
        format: ImageFormat::Png,
        png_level,
        ..EncodeOptions::default()
    };
    let image_png = encode(&cap.image, &png)?;
    let thumb_png = encode(&thumbnail(&cap.image, THUMB_SIDE), &png)?;
    store.insert(NewCapture {
        created_at: cap.at.timestamp_millis(),
        mode: cap.mode,
        width: cap.image.width(),
        height: cap.image.height(),
        image_png: &image_png,
        thumb_png: &thumb_png,
        file_stem: stem,
        app: cap.app.as_deref(),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use image::Rgba;

    fn captured() -> Captured {
        Captured {
            image: Arc::new(RgbaImage::from_pixel(640, 320, Rgba([10, 20, 30, 255]))),
            mode: CaptureMode::Region,
            app: Some("Google Chrome".into()),
            at: Local.with_ymd_and_hms(2026, 11, 26, 14, 30, 5).unwrap(),
        }
    }

    #[test]
    fn stem_uses_pattern_app_time_and_rand() {
        let stem = file_stem("{app}_{stamp}_{rand}", &captured(), 1, "482913");
        assert_eq!(stem, "google-chrome_261126143005_482913");
    }

    #[test]
    fn saved_file_and_history_share_the_name() {
        let dir = tempfile::tempdir().unwrap();
        let cap = captured();
        let saved = save_file(dir.path(), "shot", &cap.image, &EncodeOptions::default()).unwrap();
        assert_eq!(saved, dir.path().join("shot.png"));
        let again = save_file(dir.path(), "shot", &cap.image, &EncodeOptions::default()).unwrap();
        assert_eq!(again, dir.path().join("shot (2).png"));
        let back = image::open(&saved).unwrap().to_rgba8();
        assert_eq!(back.dimensions(), (640, 320));

        let mut store = HistoryStore::open(&dir.path().join("history")).unwrap();
        let rec = add_to_history(&mut store, &cap, "shot", 6).unwrap();
        assert_eq!(rec.image_path.file_name().unwrap(), "shot.png");
        assert_eq!(rec.app.as_deref(), Some("Google Chrome"));
        let thumb = image::open(&rec.thumb_path).unwrap();
        assert_eq!((thumb.width(), thumb.height()), (320, 160));
    }

    #[test]
    fn jpeg_gets_jpg_extension() {
        let dir = tempfile::tempdir().unwrap();
        let opts = EncodeOptions {
            format: ImageFormat::Jpeg,
            ..EncodeOptions::default()
        };
        let p = save_file(dir.path(), "shot", &captured().image, &opts).unwrap();
        assert_eq!(p, dir.path().join("shot.jpg"));
    }
}
