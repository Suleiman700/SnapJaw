/// All errors returned by `snapjaw-core`.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("selection is empty")]
    EmptySelection,
    #[error("selection does not overlap any screen")]
    OutsideScreens,
    #[error("image error: {0}")]
    Image(#[from] image::ImageError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid hotkey `{0}`: {1}")]
    InvalidAccelerator(String, &'static str),
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("capture {0} not found")]
    NotFound(i64),
    #[error("invalid timestamp {0}")]
    InvalidTimestamp(i64),
    #[error("screen capture failed: {0}")]
    Capture(String),
    #[error("history database version {0} is newer than this app supports")]
    HistoryTooNew(i32),
    #[error("history move failed: {0}")]
    Relocate(&'static str),
    /// The engine cannot run here; the text tells the user what to do.
    #[error("{0}")]
    OcrUnavailable(&'static str),
    /// Engine failure. Never carries recognised text.
    #[error("text recognition failed: {0}")]
    Ocr(String),
    /// Media control cannot run here; the text tells the user what to do.
    #[error("{0}")]
    MediaUnavailable(&'static str),
    #[error("media control failed: {0}")]
    Media(String),
}

pub type Result<T> = std::result::Result<T, Error>;
