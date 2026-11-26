//! SnapJaw core: capture, composition, settings and history. No UI code.

pub mod compose;
pub mod error;
pub mod frames;
pub mod geometry;

pub use error::{Error, Result};
