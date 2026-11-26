//! macOS Screen Recording and Accessibility permissions, and whether scrolling
//! capture can run on this system.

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

/// `true` when scrolling capture can run. On macOS without Accessibility
/// permission this shows a guided dialog (blocking; call off the main thread); on
/// a Linux Wayland session it shows a toast. Either way it returns `false`.
pub fn ensure_scrolling(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        if accessibility_trusted() {
            return true;
        }
        explain_accessibility_missing(app);
        false
    }
    #[cfg(target_os = "linux")]
    {
        let wayland = is_wayland(
            std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
            std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        );
        if wayland {
            tracing::info!("scrolling capture is not available on Wayland");
            crate::flow::toast(app, WAYLAND_TEXT);
        }
        !wayland
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = app;
        true
    }
}

#[cfg(any(target_os = "linux", test))]
pub const WAYLAND_TEXT: &str = "Scrolling capture needs an X11 session. On Wayland, apps cannot \
scroll other windows for you. Log in with an X11 (Xorg) session to use it.";

/// A Wayland session, where synthetic input cannot reach other apps' windows.
/// `XDG_SESSION_TYPE` decides; without it a set `WAYLAND_DISPLAY` does.
#[cfg(any(target_os = "linux", test))]
pub fn is_wayland(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    match session_type.map(str::trim).filter(|s| !s.is_empty()) {
        Some(kind) => kind.eq_ignore_ascii_case("wayland"),
        None => wayland_display.is_some_and(|d| !d.trim().is_empty()),
    }
}

#[cfg(target_os = "macos")]
fn explain_accessibility_missing(app: &AppHandle) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    tracing::info!("accessibility permission missing");
    let open = app
        .dialog()
        .message(
            "Scrolling capture needs Accessibility permission, so SnapJaw can scroll the \
             page for you.\n\n\
             Open System Settings → Privacy & Security → Accessibility, turn SnapJaw on, \
             then try again.",
        )
        .title("Accessibility permission")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Open System Settings".into(),
            "Cancel".into(),
        ))
        .blocking_show();
    if open {
        open_pane(PermissionKind::Accessibility);
    }
}

/// Lists SnapJaw in the Accessibility pane; the first time macOS also shows its
/// own prompt. `enigo` asks through `AXIsProcessTrustedWithOptions`.
#[cfg(target_os = "macos")]
fn request_accessibility() {
    let settings = enigo::Settings {
        open_prompt_to_get_permissions: true,
        ..enigo::Settings::default()
    };
    let _ = enigo::Enigo::new(&settings);
}

/// What the settings and first-run windows show (spec §4 Permissions tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionStatus {
    /// `false` on Windows and Linux: nothing to grant.
    pub required: bool,
    pub screen_recording: bool,
    /// Needed by scrolling capture.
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
        match kind {
            // Lists SnapJaw in the pane (the first time macOS also asks).
            PermissionKind::ScreenRecording => {
                let _ = objc2_core_graphics::CGRequestScreenCaptureAccess();
            }
            PermissionKind::Accessibility => request_accessibility(),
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

    #[test]
    fn wayland_is_detected_from_the_session() {
        assert!(is_wayland(Some("wayland"), None));
        assert!(is_wayland(Some("Wayland"), Some("")));
        assert!(!is_wayland(Some("x11"), Some("wayland-0")));
        assert!(is_wayland(None, Some("wayland-0")));
        assert!(is_wayland(Some(" "), Some("wayland-0")));
        assert!(!is_wayland(None, None));
        assert!(!is_wayland(None, Some("")));
        assert!(WAYLAND_TEXT.contains("X11"));
    }
}
