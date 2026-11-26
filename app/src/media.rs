//! Paths served over the `snapjaw://` scheme (see `frames.rs`). Frames and doc
//! pixels are raw RGBA (the page knows the size); thumbnails and history files are
//! PNG. Ids only: no file names or folders appear in these URLs.

use crate::session::{FRAME_SCHEME, parse_frame_path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Image,
    Thumb,
}

impl Part {
    fn as_str(self) -> &'static str {
        match self {
            Part::Image => "image",
            Part::Thumb => "thumb",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaPath {
    Frame { session: u64, monitor: u32 },
    Doc { id: u64, part: Part },
    History { id: i64, part: Part },
}

pub fn parse(path: &str) -> Option<MediaPath> {
    if let Some((session, monitor)) = parse_frame_path(path) {
        return Some(MediaPath::Frame { session, monitor });
    }
    let mut parts = path.trim_start_matches('/').split('/');
    let (kind, id, part) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let part = match part {
        "image" => Part::Image,
        "thumb" => Part::Thumb,
        _ => return None,
    };
    match kind {
        "doc" => Some(MediaPath::Doc {
            id: id.parse().ok()?,
            part,
        }),
        "history" => Some(MediaPath::History {
            id: id.parse().ok()?,
            part,
        }),
        _ => None,
    }
}

pub fn doc_path(id: u64, part: Part) -> String {
    format!("/doc/{id}/{}", part.as_str())
}

pub fn history_path(id: i64, part: Part) -> String {
    format!("/history/{id}/{}", part.as_str())
}

/// Windows' WebView2 serves custom schemes as `http://<scheme>.localhost/`.
pub fn url(windows_os: bool, path: &str) -> String {
    if windows_os {
        format!("http://{FRAME_SCHEME}.localhost{path}")
    } else {
        format!("{FRAME_SCHEME}://localhost{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_media_path() {
        assert_eq!(
            parse("/frame/3/7"),
            Some(MediaPath::Frame {
                session: 3,
                monitor: 7
            })
        );
        assert_eq!(
            parse("/doc/5/image"),
            Some(MediaPath::Doc {
                id: 5,
                part: Part::Image
            })
        );
        assert_eq!(
            parse("/history/12/thumb"),
            Some(MediaPath::History {
                id: 12,
                part: Part::Thumb
            })
        );
        for bad in [
            "",
            "/doc/5",
            "/doc/x/image",
            "/history/1/raw",
            "/history/1/thumb/x",
            "/other/1/image",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn urls_use_the_platform_form() {
        assert_eq!(doc_path(4, Part::Thumb), "/doc/4/thumb");
        assert_eq!(history_path(9, Part::Image), "/history/9/image");
        assert_eq!(
            url(false, "/doc/1/image"),
            "snapjaw://localhost/doc/1/image"
        );
        assert_eq!(
            url(true, "/doc/1/image"),
            "http://snapjaw.localhost/doc/1/image"
        );
    }
}
