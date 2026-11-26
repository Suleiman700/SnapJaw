//! Files written from the editor: decode the PNG the editor sends, pick the format
//! from a chosen file name, and replace files without a half-written state.

use image::RgbaImage;
use snapjaw_core::output::ImageFormat;
use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const FILTERS: [(ImageFormat, &str, &[&str]); 3] = [
    (ImageFormat::Png, "PNG", &["png"]),
    (ImageFormat::Jpeg, "JPEG", &["jpg", "jpeg"]),
    (ImageFormat::Webp, "WebP", &["webp"]),
];

pub fn decode_png(bytes: &[u8]) -> image::ImageResult<RgbaImage> {
    Ok(image::load_from_memory_with_format(bytes, image::ImageFormat::Png)?.to_rgba8())
}

/// The format a file name asks for; an unknown or missing extension gets
/// `fallback`'s extension appended.
pub fn format_for_path(path: &Path, fallback: ImageFormat) -> (PathBuf, ImageFormat) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("png") => (path.to_path_buf(), ImageFormat::Png),
        Some("jpg" | "jpeg") => (path.to_path_buf(), ImageFormat::Jpeg),
        Some("webp") => (path.to_path_buf(), ImageFormat::Webp),
        _ => {
            let mut s = path.as_os_str().to_owned();
            s.push(".");
            s.push(fallback.extension());
            (PathBuf::from(s), fallback)
        }
    }
}

/// Save-dialog filters, the default format first.
pub fn save_filters(default: ImageFormat) -> Vec<(&'static str, &'static [&'static str])> {
    let first = FILTERS.iter().filter(|(f, _, _)| *f == default);
    let rest = FILTERS.iter().filter(|(f, _, _)| *f != default);
    first.chain(rest).map(|(_, n, e)| (*n, *e)).collect()
}

/// Write `bytes` to `path`, replacing an existing file only once the new data is
/// fully on disk (temp file in the same folder, then rename).
pub fn replace_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "no file name"))?;
    let mut tmp_name = OsString::from(".");
    tmp_name.push(name);
    tmp_name.push(".snapjaw-tmp");
    let tmp = path.with_file_name(tmp_name);
    let result = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use snapjaw_core::output::{EncodeOptions, encode};

    #[test]
    fn decodes_what_encode_wrote() {
        let img = RgbaImage::from_pixel(5, 3, Rgba([9, 8, 7, 128]));
        let png = encode(&img, &EncodeOptions::default()).unwrap();
        assert_eq!(decode_png(&png).unwrap(), img);
        assert!(decode_png(b"not a png").is_err());
    }

    #[test]
    fn format_comes_from_the_extension() {
        let f = |p: &str| format_for_path(Path::new(p), ImageFormat::Png);
        assert_eq!(f("/a/x.PNG"), (PathBuf::from("/a/x.PNG"), ImageFormat::Png));
        assert_eq!(
            f("/a/x.jpeg"),
            (PathBuf::from("/a/x.jpeg"), ImageFormat::Jpeg)
        );
        assert_eq!(
            f("/a/x.jpg"),
            (PathBuf::from("/a/x.jpg"), ImageFormat::Jpeg)
        );
        assert_eq!(
            f("/a/x.webp"),
            (PathBuf::from("/a/x.webp"), ImageFormat::Webp)
        );
        assert_eq!(f("/a/x"), (PathBuf::from("/a/x.png"), ImageFormat::Png));
        assert_eq!(
            format_for_path(Path::new("/a/x.gif"), ImageFormat::Jpeg),
            (PathBuf::from("/a/x.gif.jpg"), ImageFormat::Jpeg)
        );
    }

    #[test]
    fn default_format_filter_comes_first() {
        let names = |f| {
            save_filters(f)
                .into_iter()
                .map(|(n, _)| n)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(ImageFormat::Png), ["PNG", "JPEG", "WebP"]);
        assert_eq!(names(ImageFormat::Webp), ["WebP", "PNG", "JPEG"]);
    }

    #[test]
    fn replace_file_overwrites_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.png");
        replace_file(&path, b"one").unwrap();
        replace_file(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
