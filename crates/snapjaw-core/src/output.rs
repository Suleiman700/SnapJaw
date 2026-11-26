use crate::error::{Error, Result};
use image::codecs::png::{CompressionType, FilterType as PngFilter};
use image::codecs::{jpeg::JpegEncoder, png::PngEncoder, webp::WebPEncoder};
use image::{ExtendedColorType, ImageEncoder, Rgb, RgbImage, RgbaImage, imageops};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Highest `(N)` suffix tried before giving up.
const MAX_NAME_ATTEMPTS: u32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    #[default]
    Png,
    Jpeg,
    Webp,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Webp => "webp",
        }
    }
}

/// How `encode` compresses an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodeOptions {
    pub format: ImageFormat,
    /// PNG zlib level 1 (fastest) ..= 9 (smallest). Clamped.
    pub png_level: u8,
    /// JPEG quality 1 ..= 100. Clamped.
    pub jpeg_quality: u8,
}

impl Default for EncodeOptions {
    fn default() -> Self {
        Self {
            format: ImageFormat::Png,
            png_level: 6,
            jpeg_quality: 85,
        }
    }
}

/// Encode an image for saving or the clipboard. JPEG has no alpha, so
/// transparent pixels are composited onto white first.
pub fn encode(img: &RgbaImage, opts: &EncodeOptions) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    match opts.format {
        ImageFormat::Png => {
            PngEncoder::new_with_quality(
                &mut buf,
                CompressionType::Level(opts.png_level.clamp(1, 9)),
                PngFilter::Adaptive,
            )
            .write_image(
                img.as_raw(),
                img.width(),
                img.height(),
                ExtendedColorType::Rgba8,
            )?;
        }
        ImageFormat::Jpeg => {
            let rgb = flatten_on_white(img);
            JpegEncoder::new_with_quality(&mut buf, opts.jpeg_quality.clamp(1, 100)).write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                ExtendedColorType::Rgb8,
            )?;
        }
        ImageFormat::Webp => {
            WebPEncoder::new_lossless(&mut buf).write_image(
                img.as_raw(),
                img.width(),
                img.height(),
                ExtendedColorType::Rgba8,
            )?;
        }
    }
    Ok(buf)
}

fn flatten_on_white(img: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0;
        let a = u32::from(a);
        let blend = |c: u8| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
        Rgb([blend(r), blend(g), blend(b)])
    })
}

/// Shrink so the longest side is at most `max_side`; never upscale.
pub fn thumbnail(img: &RgbaImage, max_side: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let longest = w.max(h);
    if longest <= max_side {
        return img.clone();
    }
    let ratio = f64::from(max_side) / f64::from(longest);
    let tw = ((f64::from(w) * ratio).round() as u32).max(1);
    let th = ((f64::from(h) * ratio).round() as u32).max(1);
    imageops::thumbnail(img, tw, th)
}

/// Write `bytes` to `dir/stem.ext`, or `dir/stem (N).ext` with the first free N ≥ 2,
/// and return the path. Files are opened with `create_new`, so an existing file is
/// never overwritten, even one that appears between attempts. The data is flushed
/// to disk; a partly written file is removed.
pub fn write_new_file(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf> {
    for i in 1..=MAX_NAME_ATTEMPTS {
        let path = if i == 1 {
            dir.join(format!("{stem}.{ext}"))
        } else {
            dir.join(format!("{stem} ({i}).{ext}"))
        };
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        };
        if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(e.into());
        }
        return Ok(path);
    }
    Err(Error::Io(std::io::Error::new(
        ErrorKind::AlreadyExists,
        "no free file name",
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn png_round_trip_is_lossless() {
        let mut img = RgbaImage::from_pixel(3, 2, Rgba([10, 20, 30, 255]));
        img.put_pixel(1, 1, Rgba([0, 0, 0, 0]));
        let bytes = encode(&img, &EncodeOptions::default()).unwrap();
        let back = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!(back, img);
    }

    #[test]
    fn jpeg_flattens_transparency_onto_white() {
        let img = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 0]));
        let bytes = encode(&img, &opts(ImageFormat::Jpeg)).unwrap();
        let back = image::load_from_memory(&bytes).unwrap().to_rgb8();
        assert_eq!(back.dimensions(), (8, 8));
        assert!(back.get_pixel(4, 4).0.iter().all(|c| *c >= 250));
    }

    #[test]
    fn thumbnail_keeps_aspect_and_never_upscales() {
        let big = RgbaImage::new(400, 200);
        assert_eq!(thumbnail(&big, 100).dimensions(), (100, 50));
        let small = RgbaImage::new(40, 20);
        assert_eq!(thumbnail(&small, 100).dimensions(), (40, 20));
    }

    fn opts(format: ImageFormat) -> EncodeOptions {
        EncodeOptions {
            format,
            ..EncodeOptions::default()
        }
    }

    #[test]
    fn webp_round_trip_is_lossless() {
        let mut img = RgbaImage::from_pixel(5, 4, Rgba([10, 20, 30, 255]));
        img.put_pixel(2, 1, Rgba([0, 0, 0, 0]));
        img.put_pixel(3, 2, Rgba([200, 100, 50, 128]));
        let bytes = encode(&img, &opts(ImageFormat::Webp)).unwrap();
        let back = image::load_from_memory_with_format(&bytes, image::ImageFormat::WebP)
            .unwrap()
            .to_rgba8();
        assert_eq!(back.get_pixel(0, 0), img.get_pixel(0, 0));
        assert_eq!(back.get_pixel(2, 1).0[3], 0);
        assert_eq!(back.get_pixel(3, 2), img.get_pixel(3, 2));
        assert_eq!(back.dimensions(), img.dimensions());
    }

    fn gradient() -> RgbaImage {
        RgbaImage::from_fn(512, 512, |x, y| {
            let y = y / 8 * 8;
            Rgba([(x / 2) as u8, (y / 2) as u8, ((x + y) % 251) as u8, 255])
        })
    }

    #[test]
    fn png_level_9_is_no_larger_than_level_1() {
        let img = gradient();
        let size = |level| {
            let o = EncodeOptions {
                png_level: level,
                ..EncodeOptions::default()
            };
            encode(&img, &o).unwrap().len()
        };
        assert!(size(9) <= size(1));
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let img = gradient();
        for level in [0, 20] {
            let o = EncodeOptions {
                png_level: level,
                ..EncodeOptions::default()
            };
            let back = image::load_from_memory(&encode(&img, &o).unwrap())
                .unwrap()
                .to_rgba8();
            assert_eq!(back, img);
        }
        let o = EncodeOptions {
            format: ImageFormat::Jpeg,
            jpeg_quality: 0,
            ..EncodeOptions::default()
        };
        assert!(!encode(&img, &o).unwrap().is_empty());
    }

    #[test]
    fn write_new_file_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let a = write_new_file(dir.path(), "shot", "png", b"one").unwrap();
        let b = write_new_file(dir.path(), "shot", "png", b"two").unwrap();
        assert_eq!(a, dir.path().join("shot.png"));
        assert_eq!(b, dir.path().join("shot (2).png"));
        assert_eq!(std::fs::read(&a).unwrap(), b"one");
        assert_eq!(std::fs::read(&b).unwrap(), b"two");
    }

    #[test]
    fn write_new_file_reports_missing_folder() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("gone");
        assert!(matches!(
            write_new_file(&missing, "shot", "png", b"x"),
            Err(Error::Io(_))
        ));
    }

    #[test]
    fn extensions() {
        assert_eq!(ImageFormat::Png.extension(), "png");
        assert_eq!(ImageFormat::Jpeg.extension(), "jpg");
        assert_eq!(ImageFormat::Webp.extension(), "webp");
    }

    #[test]
    fn webp_serde_name() {
        assert_eq!(
            serde_json::to_string(&ImageFormat::Webp).unwrap(),
            "\"webp\""
        );
    }
}
