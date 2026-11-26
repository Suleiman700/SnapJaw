//! "Also pause media" (spec §2, default off): pause playback while a capture
//! overlay is open and resume it afterwards.
//!
//! - **Windows:** the system media sessions (`Windows.Media.Control`): only
//!   sessions that are playing are paused, and only those are resumed.
//! - **Linux:** MPRIS through the `playerctl` program (user-installed): same
//!   precision as Windows.
//! - **macOS:** there is no public API to ask what is playing, so SnapJaw presses
//!   the system play/pause key (a synthetic `NX_KEYTYPE_PLAY` event through the
//!   public AppKit and Quartz APIs) at the start and again at the end. That needs
//!   Accessibility permission and, if nothing was playing, may start playback.
//!
//! Player names and app ids are not logged.

#[cfg(target_os = "macos")]
mod macos;
pub mod playerctl;
#[cfg(windows)]
mod winrt;

use crate::error::Result;

/// What `pause` did, so `resume` can undo exactly that.
#[derive(Clone, PartialEq, Eq, Default)]
pub enum Paused {
    #[default]
    Nothing,
    /// The play/pause key was pressed once (macOS).
    Toggled,
    /// These players or sessions were playing and are now paused.
    Players(Vec<String>),
}

// Player names can identify apps: `Debug` shows the count only.
impl std::fmt::Debug for Paused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Paused::Nothing => f.write_str("Nothing"),
            Paused::Toggled => f.write_str("Toggled"),
            Paused::Players(p) => write!(f, "Players({})", p.len()),
        }
    }
}

pub trait MediaControl: Send + Sync {
    /// Pause what is playing. Blocks briefly (process spawn or system call).
    fn pause(&self) -> Result<Paused>;
    /// Undo a `pause`.
    fn resume(&self, paused: Paused) -> Result<()>;
}

/// The media control for this platform.
pub fn platform_media() -> Box<dyn MediaControl> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MediaKey)
    }
    #[cfg(windows)]
    {
        Box::new(winrt::MediaSessions)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Box::new(playerctl::Playerctl::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_player_names() {
        let p = Paused::Players(vec!["spotify".into(), "firefox.instance_1".into()]);
        assert_eq!(format!("{p:?}"), "Players(2)");
        assert_eq!(format!("{:?}", Paused::default()), "Nothing");
    }
}
