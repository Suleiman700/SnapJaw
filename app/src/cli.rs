//! `snapjaw capture <mode>`: the app binary is also the CLI. A second launch is
//! forwarded to the running app by the single-instance plugin; with no app running,
//! this process starts the app and then runs the command.

use snapjaw_core::hotkeys::HotkeyAction;

pub const USAGE: &str = "\
Usage: snapjaw [command]

Commands:
  capture region        Drag to select an area
  capture window        Click a window
  capture screen        The screen under the cursor
  capture all-screens   Every screen in one image
  capture scrolling     Drag over an area; SnapJaw scrolls it into one tall image
  capture ocr           Select an area and copy its text
  capture color         Click a pixel and copy its colour
  capture ruler         Measure on screen
  help                  Show this help
  version               Show the version

With no command, SnapJaw starts in the tray.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cli {
    /// Start (or keep running) with no command.
    Start,
    Capture(HotkeyAction),
    /// Print this text and exit without starting the app.
    Print(String),
    /// Print this error and the usage, then exit with status 2.
    Fail(String),
}

/// `args` excludes the program name. macOS `-psn_*` launch arguments are ignored.
pub fn parse(args: &[String]) -> Cli {
    let args: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| !a.starts_with("-psn_"))
        .collect();
    match args.as_slice() {
        [] => Cli::Start,
        ["help" | "--help" | "-h"] => Cli::Print(USAGE.to_string()),
        ["version" | "--version" | "-V"] => {
            Cli::Print(format!("snapjaw {}", env!("CARGO_PKG_VERSION")))
        }
        ["capture", mode] => match capture_action(mode) {
            Some(action) => Cli::Capture(action),
            None => Cli::Fail(format!("unknown capture mode: {mode}")),
        },
        ["capture"] => Cli::Fail("capture needs a mode".into()),
        [other, ..] => Cli::Fail(format!("unknown command: {other}")),
    }
}

fn capture_action(mode: &str) -> Option<HotkeyAction> {
    Some(match mode {
        "region" => HotkeyAction::CaptureRegion,
        "window" => HotkeyAction::CaptureWindow,
        "screen" => HotkeyAction::CaptureScreen,
        "all-screens" | "all" => HotkeyAction::CaptureAllScreens,
        "scrolling" | "scroll" => HotkeyAction::ScrollingCapture,
        "ocr" | "text" => HotkeyAction::Ocr,
        "color" | "color-picker" | "colour" => HotkeyAction::ColorPicker,
        "ruler" => HotkeyAction::Ruler,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Cli {
        parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn capture_modes() {
        assert_eq!(
            p(&["capture", "region"]),
            Cli::Capture(HotkeyAction::CaptureRegion)
        );
        assert_eq!(
            p(&["capture", "window"]),
            Cli::Capture(HotkeyAction::CaptureWindow)
        );
        assert_eq!(
            p(&["capture", "screen"]),
            Cli::Capture(HotkeyAction::CaptureScreen)
        );
        assert_eq!(
            p(&["capture", "all-screens"]),
            Cli::Capture(HotkeyAction::CaptureAllScreens)
        );
        assert_eq!(
            p(&["capture", "all"]),
            Cli::Capture(HotkeyAction::CaptureAllScreens)
        );
        assert_eq!(
            p(&["capture", "scrolling"]),
            Cli::Capture(HotkeyAction::ScrollingCapture)
        );
        assert_eq!(
            p(&["capture", "scroll"]),
            Cli::Capture(HotkeyAction::ScrollingCapture)
        );
        assert_eq!(p(&["capture", "ocr"]), Cli::Capture(HotkeyAction::Ocr));
        assert_eq!(
            p(&["capture", "color"]),
            Cli::Capture(HotkeyAction::ColorPicker)
        );
        assert_eq!(p(&["capture", "ruler"]), Cli::Capture(HotkeyAction::Ruler));
    }

    #[test]
    fn start_help_version_and_errors() {
        assert_eq!(p(&[]), Cli::Start);
        assert_eq!(p(&["-psn_0_12345"]), Cli::Start);
        assert_eq!(p(&["--help"]), Cli::Print(USAGE.into()));
        assert!(matches!(p(&["version"]), Cli::Print(v) if v.starts_with("snapjaw ")));
        assert!(matches!(p(&["capture", "nope"]), Cli::Fail(_)));
        assert!(matches!(p(&["capture"]), Cli::Fail(_)));
        assert!(matches!(p(&["frobnicate"]), Cli::Fail(_)));
        assert!(matches!(p(&["capture", "region", "extra"]), Cli::Fail(_)));
    }
}
