//! One borderless, always-on-top overlay window per monitor. Created hidden at
//! startup; on each capture they are re-created or closed to match the monitor
//! count and moved onto their monitor, then shown once their frame is drawn.

use crate::coords::{self, PlaceStep, Units};
use snapjaw_core::geometry::Rect;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};

pub const LABEL_PREFIX: &str = "overlay-";

pub fn label(index: usize) -> String {
    format!("{LABEL_PREFIX}{index}")
}

pub fn index_of(label: &str) -> Option<usize> {
    label.strip_prefix(LABEL_PREFIX)?.parse().ok()
}

/// Exactly `count` overlay windows exist afterwards.
pub fn ensure(app: &AppHandle, count: usize) -> tauri::Result<()> {
    for i in 0..count {
        if app.get_webview_window(&label(i)).is_none() {
            build(app, &label(i))?;
        }
    }
    let mut i = count;
    while let Some(extra) = app.get_webview_window(&label(i)) {
        extra.destroy()?;
        i += 1;
    }
    Ok(())
}

fn build(app: &AppHandle, label: &str) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App("overlay.html".into()))
        .title("SnapJaw")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .accept_first_mouse(true)
        .focused(false)
        .visible(false)
        .build()?;
    #[cfg(target_os = "macos")]
    raise_above_menu_bar(&window)?;
    Ok(window)
}

/// Cover exactly `bounds` (desktop units, see `coords`). The window is read back
/// and placed once more if it is off (logged with geometry only).
pub fn place(window: &WebviewWindow, bounds: Rect, units: Units) -> tauri::Result<()> {
    apply(window, bounds, units)?;
    if let Some(got) = read_back(window, units)?
        && !coords::covers_exactly(bounds, got.0, got.1, got.2, got.3)
    {
        tracing::warn!(
            want = ?(bounds.x, bounds.y, bounds.width, bounds.height),
            got = ?got,
            "window not on its monitor after placing; placing again"
        );
        apply(window, bounds, units)?;
    }
    Ok(())
}

fn apply(window: &WebviewWindow, bounds: Rect, units: Units) -> tauri::Result<()> {
    for step in coords::place_order(units) {
        match (step, units) {
            (PlaceStep::Position, Units::Points) => window.set_position(LogicalPosition::new(
                f64::from(bounds.x),
                f64::from(bounds.y),
            ))?,
            (PlaceStep::Size, Units::Points) => window.set_size(LogicalSize::new(
                f64::from(bounds.width),
                f64::from(bounds.height),
            ))?,
            (PlaceStep::Position, Units::Physical) => {
                window.set_position(PhysicalPosition::new(bounds.x, bounds.y))?
            }
            (PlaceStep::Size, Units::Physical) => {
                window.set_size(PhysicalSize::new(bounds.width, bounds.height))?
            }
        }
    }
    Ok(())
}

/// Outer position and inner size in desktop units, as the OS has them now.
fn read_back(window: &WebviewWindow, units: Units) -> tauri::Result<Option<(f64, f64, f64, f64)>> {
    let pos = window.outer_position()?;
    let size = window.inner_size()?;
    let k = match units {
        Units::Points => window.scale_factor()?,
        Units::Physical => 1.0,
    };
    if k <= 0.0 {
        return Ok(None);
    }
    Ok(Some((
        f64::from(pos.x) / k,
        f64::from(pos.y) / k,
        f64::from(size.width) / k,
        f64::from(size.height) / k,
    )))
}

pub fn hide_all(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if index_of(&label).is_some()
            && let Err(e) = window.hide()
        {
            tracing::warn!(error = %e, "could not hide an overlay");
        }
    }
}

/// macOS keeps "always on top" windows below the menu bar and Dock; the overlay
/// must cover them to look like a paused desktop.
#[cfg(target_os = "macos")]
fn raise_above_menu_bar(window: &WebviewWindow) -> tauri::Result<()> {
    let ptr = window.ns_window()? as usize;
    window.run_on_main_thread(move || {
        use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};
        // SAFETY: `ptr` is this window's NSWindow, alive while the window exists,
        // and this closure runs on the main thread.
        let ns: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
        ns.setLevel(1000); // kCGScreenSaverWindowLevel
        ns.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );
        ns.setHasShadow(false);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip() {
        assert_eq!(label(2), "overlay-2");
        assert_eq!(index_of("overlay-2"), Some(2));
        assert_eq!(index_of("editor"), None);
        assert_eq!(index_of("overlay-x"), None);
    }
}
