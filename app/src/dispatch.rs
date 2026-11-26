//! What happens after a capture. 1b only has the Instant route; plan 1c plugs in
//! the editor and preview windows by registering handlers (see
//! `state::AfterCaptureHandlers`), which flips the matching capability on.

use snapjaw_core::hotkeys::AfterCapture;
use snapjaw_core::settings::OutputSettings;

/// Windows available to receive a capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub editor: bool,
    pub preview: bool,
    pub pin: bool,
}

/// The after-capture action that will actually run. A requested window that is not
/// available yet falls back to `Instant`.
pub fn route(requested: AfterCapture, caps: Capabilities) -> AfterCapture {
    let available = match requested {
        AfterCapture::OpenEditor => caps.editor,
        AfterCapture::CopyWithPreview => caps.preview,
        AfterCapture::Pin => caps.pin,
        AfterCapture::Instant => true,
    };
    if available {
        requested
    } else {
        AfterCapture::Instant
    }
}

/// Output steps the shell runs itself before handing over to a route's window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Steps {
    pub copy: bool,
    pub save: bool,
    pub history: bool,
    pub toast: bool,
}

pub fn steps(route: AfterCapture, output: &OutputSettings, history_enabled: bool) -> Steps {
    match route {
        AfterCapture::Instant => Steps {
            copy: output.copy_to_clipboard,
            save: output.save_to_file,
            history: history_enabled,
            toast: true,
        },
        AfterCapture::CopyWithPreview => Steps {
            copy: true,
            save: false,
            history: history_enabled,
            toast: false,
        },
        AfterCapture::OpenEditor | AfterCapture::Pin => Steps {
            copy: false,
            save: false,
            history: history_enabled,
            toast: false,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SaveOutcome {
    #[default]
    NotRequested,
    Saved,
    /// No save folder is set and the user cancelled the folder picker.
    NoFolder,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Outcome {
    pub copied: bool,
    pub copy_failed: bool,
    pub save: SaveOutcome,
    pub history_failed: bool,
}

/// Toast text for an outcome; `None` when nothing happened worth reporting.
/// Never includes file names or paths.
pub fn toast_text(o: &Outcome) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    match (o.copied, o.save) {
        (true, SaveOutcome::Saved) => parts.push("Copied to clipboard and saved."),
        (true, _) => parts.push("Copied to clipboard."),
        (false, SaveOutcome::Saved) => parts.push("Saved."),
        _ => {}
    }
    if o.copy_failed {
        parts.push("Could not copy to the clipboard.");
    }
    match o.save {
        SaveOutcome::NoFolder => parts.push("Not saved: no folder chosen."),
        SaveOutcome::Failed => parts.push("Could not save the file."),
        _ => {}
    }
    if o.history_failed {
        parts.push("History could not be updated.");
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_windows_fall_back_to_instant() {
        let none = Capabilities::default();
        for a in [
            AfterCapture::OpenEditor,
            AfterCapture::CopyWithPreview,
            AfterCapture::Pin,
        ] {
            assert_eq!(route(a, none), AfterCapture::Instant);
        }
        let editor = Capabilities {
            editor: true,
            ..Capabilities::default()
        };
        assert_eq!(
            route(AfterCapture::OpenEditor, editor),
            AfterCapture::OpenEditor
        );
        assert_eq!(route(AfterCapture::Pin, editor), AfterCapture::Instant);
    }

    #[test]
    fn instant_follows_output_settings() {
        let mut out = OutputSettings::default();
        let s = steps(AfterCapture::Instant, &out, true);
        assert_eq!(
            s,
            Steps {
                copy: true,
                save: true,
                history: true,
                toast: true
            }
        );
        out.copy_to_clipboard = false;
        out.save_to_file = false;
        let s = steps(AfterCapture::Instant, &out, false);
        assert!(!s.copy && !s.save && !s.history && s.toast);
        let e = steps(AfterCapture::OpenEditor, &OutputSettings::default(), true);
        assert!(!e.copy && !e.save && e.history && !e.toast);
    }

    #[test]
    fn toast_texts() {
        let t = |o: Outcome| toast_text(&o);
        assert_eq!(t(Outcome::default()), None);
        assert_eq!(
            t(Outcome {
                copied: true,
                save: SaveOutcome::Saved,
                ..Outcome::default()
            })
            .as_deref(),
            Some("Copied to clipboard and saved.")
        );
        assert_eq!(
            t(Outcome {
                copied: true,
                save: SaveOutcome::NoFolder,
                ..Outcome::default()
            })
            .as_deref(),
            Some("Copied to clipboard. Not saved: no folder chosen.")
        );
        assert_eq!(
            t(Outcome {
                save: SaveOutcome::Saved,
                history_failed: true,
                ..Outcome::default()
            })
            .as_deref(),
            Some("Saved. History could not be updated.")
        );
        assert_eq!(
            t(Outcome {
                copy_failed: true,
                save: SaveOutcome::Failed,
                ..Outcome::default()
            })
            .as_deref(),
            Some("Could not copy to the clipboard. Could not save the file.")
        );
    }
}
