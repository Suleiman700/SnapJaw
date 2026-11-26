//! SnapJaw core: capture, composition, settings and history. No UI code.

pub mod capture;
pub mod compose;
pub mod error;
pub mod filename;
pub mod frames;
pub mod geometry;
pub mod history;
pub mod hotkeys;
pub mod mode;
pub mod output;
pub mod settings;

pub use error::{Error, Result};
