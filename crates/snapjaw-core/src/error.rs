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
}

pub type Result<T> = std::result::Result<T, Error>;
