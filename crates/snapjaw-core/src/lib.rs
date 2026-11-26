//! SnapJaw core: capture, composition, settings and history. No UI code.

pub mod capture;
pub mod color;
pub mod compose;
pub mod error;
pub mod filename;
pub mod frames;
pub mod geometry;
pub mod history;
pub mod hotkeys;
pub mod media;
pub mod mode;
pub mod ocr;
pub mod output;
pub mod scroll_pace;
pub mod settings;
pub mod stitch;

pub use capture::{ScreenSource, WindowInfo, XcapSource};
pub use compose::{GapFill, MultiLayout, OutputResolution};
pub use error::{Error, Result};
pub use filename::NameContext;
pub use frames::{FrozenFrames, MonitorFrame};
pub use geometry::Rect;
pub use history::{
    CaptureRecord, HistoryStats, HistoryStore, ListFilter, NewCapture, PurgePolicy, PurgeReport,
    Relocation,
};
pub use hotkeys::{AfterCapture, HotkeyAction, HotkeyBinding};
pub use mode::CaptureMode;
pub use output::{EncodeOptions, ImageFormat};
pub use settings::{Settings, SettingsStore};
pub use stitch::{StitchOptions, Stitcher};
