//! SnapJaw's regular windows (editor, history, settings, first run): one window
//! per label; opening one that is already open brings it to the front.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub struct Spec {
    pub page: &'static str,
    pub title: &'static str,
    /// Logical size.
    pub size: (f64, f64),
    pub min_size: (f64, f64),
}

pub const EDITOR: Spec = Spec {
    page: "editor.html",
    title: "SnapJaw Editor",
    size: (1100.0, 760.0),
    min_size: (640.0, 420.0),
};
pub const HISTORY: Spec = Spec {
    page: "history.html",
    title: "SnapJaw History",
    size: (980.0, 700.0),
    min_size: (560.0, 400.0),
};
pub const SETTINGS: Spec = Spec {
    page: "settings.html",
    title: "SnapJaw Settings",
    size: (860.0, 660.0),
    min_size: (680.0, 500.0),
};
pub const WELCOME: Spec = Spec {
    page: "welcome.html",
    title: "Welcome to SnapJaw",
    size: (560.0, 560.0),
    min_size: (480.0, 460.0),
};

pub const HISTORY_LABEL: &str = "history";
pub const SETTINGS_LABEL: &str = "settings";
pub const WELCOME_LABEL: &str = "welcome";

pub fn focus(window: &WebviewWindow) -> tauri::Result<()> {
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

/// Open (or focus) the window `label`. The flag is `true` when it was created now,
/// so the caller can attach its event handlers once.
pub fn open(app: &AppHandle, label: &str, spec: &Spec) -> tauri::Result<(WebviewWindow, bool)> {
    if let Some(window) = app.get_webview_window(label) {
        focus(&window)?;
        return Ok((window, false));
    }
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App(spec.page.into()))
        .title(spec.title)
        .inner_size(spec.size.0, spec.size.1)
        .min_inner_size(spec.min_size.0, spec.min_size.1)
        .center()
        .resizable(true)
        .focused(true)
        .build()?;
    focus(&window)?;
    Ok((window, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_point_at_their_pages() {
        for (spec, page) in [
            (&EDITOR, "editor.html"),
            (&HISTORY, "history.html"),
            (&SETTINGS, "settings.html"),
            (&WELCOME, "welcome.html"),
        ] {
            assert_eq!(spec.page, page);
            assert!(spec.size.0 >= spec.min_size.0 && spec.size.1 >= spec.min_size.1);
        }
    }
}
