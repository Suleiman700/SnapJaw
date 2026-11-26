//! macOS Screen Recording permission. Other platforms need none.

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
