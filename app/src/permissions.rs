//! macOS Screen Recording permission. Other platforms need none.

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

/// `true` when capture may proceed. On macOS without permission this shows a
/// guided dialog (blocking; call off the main thread) and returns `false`.
pub fn ensure_screen_capture(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        if objc2_core_graphics::CGPreflightScreenCaptureAccess() {
            return true;
        }
        explain_missing(app);
        false
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        true
    }
}

#[cfg(target_os = "macos")]
fn explain_missing(app: &AppHandle) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    tracing::info!("screen recording permission missing");
    let open = app
        .dialog()
        .message(
            "SnapJaw needs Screen Recording permission to take screenshots.\n\n\
             Open System Settings → Privacy & Security → Screen Recording, turn SnapJaw on, \
             then try again. macOS may ask you to reopen SnapJaw.",
        )
        .title("Screen Recording permission")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Open System Settings".into(),
            "Cancel".into(),
        ))
        .blocking_show();
    if open {
        // Lists SnapJaw in the pane (the first time macOS also shows its own prompt).
        let _ = objc2_core_graphics::CGRequestScreenCaptureAccess();
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
            .spawn();
    }
}

/// What the settings and first-run windows show (spec §4 Permissions tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionStatus {
    /// `false` on Windows and Linux: nothing to grant.
    pub required: bool,
    pub screen_recording: bool,
    /// Needed by scrolling capture (phase 3).
    pub accessibility: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionKind {
    ScreenRecording,
    Accessibility,
}

pub fn status() -> PermissionStatus {
    #[cfg(target_os = "macos")]
    {
        PermissionStatus {
            required: true,
            screen_recording: objc2_core_graphics::CGPreflightScreenCaptureAccess(),
            accessibility: accessibility_trusted(),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        PermissionStatus {
            required: false,
            screen_recording: true,
            accessibility: true,
        }
    }
}

#[cfg(any(target_os = "macos", test))]
pub fn pane_url(kind: PermissionKind) -> &'static str {
    match kind {
        PermissionKind::ScreenRecording => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
        }
        PermissionKind::Accessibility => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
    }
}

/// Open the System Settings pane for `kind` (macOS only).
pub fn open_pane(kind: PermissionKind) {
    #[cfg(target_os = "macos")]
    {
        if kind == PermissionKind::ScreenRecording {
            // Lists SnapJaw in the pane (the first time macOS also asks).
            let _ = objc2_core_graphics::CGRequestScreenCaptureAccess();
        }
        let target = crate::reveal::Target::Url(pane_url(kind).to_string());
        if let Err(e) = crate::reveal::run(&target) {
            tracing::warn!(error = %e, "System Settings could not be opened");
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = kind;
    }
}

#[cfg(target_os = "macos")]
fn accessibility_trusted() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> u8;
    }
    // SAFETY: takes no arguments and only reads this process's trust state.
    unsafe { AXIsProcessTrusted() != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panes_and_kinds() {
        assert!(pane_url(PermissionKind::ScreenRecording).ends_with("Privacy_ScreenCapture"));
        assert!(pane_url(PermissionKind::Accessibility).ends_with("Privacy_Accessibility"));
        assert_eq!(
            serde_json::from_str::<PermissionKind>(r#""screen_recording""#).unwrap(),
            PermissionKind::ScreenRecording
        );
        #[cfg(not(target_os = "macos"))]
        assert!(!status().required);
    }
}
