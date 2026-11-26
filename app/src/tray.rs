//! Tray icon and menu.

use crate::actions;
use crate::history_view::HISTORY_WINDOW_READY;
use crate::settings_view;
use snapjaw_core::hotkeys::HotkeyAction;
use tauri::AppHandle;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;

pub const TRAY_ID: &str = "main";

const CAPTURES: [(&str, &str, HotkeyAction); 8] = [
    (
        "capture_region",
        "Capture Region",
        HotkeyAction::CaptureRegion,
    ),
    (
        "capture_window",
        "Capture Window",
        HotkeyAction::CaptureWindow,
    ),
    (
        "capture_screen",
        "Capture Screen",
        HotkeyAction::CaptureScreen,
    ),
    (
        "capture_all",
        "Capture All Screens",
        HotkeyAction::CaptureAllScreens,
    ),
    (
        "capture_scrolling",
        "Scrolling Capture",
        HotkeyAction::ScrollingCapture,
    ),
    ("ocr", "Recognize Text", HotkeyAction::Ocr),
    ("color_picker", "Pick Color", HotkeyAction::ColorPicker),
    ("ruler", "Ruler", HotkeyAction::Ruler),
];

const WINDOWS: [(&str, &str, HotkeyAction); 3] = [
    ("open_history", "Open History…", HotkeyAction::OpenHistory),
    ("open_last", "Open Last Capture", HotkeyAction::OpenLast),
    ("pin_last", "Pin Last Capture", HotkeyAction::PinLast),
];

/// Menu item id → action.
pub fn action_for(id: &str) -> Option<HotkeyAction> {
    CAPTURES
        .iter()
        .chain(WINDOWS.iter())
        .find(|(i, _, _)| *i == id)
        .map(|(_, _, a)| *a)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    for (id, text, _) in CAPTURES {
        menu.append(&MenuItem::with_id(app, id, text, true, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    for (id, text, action) in WINDOWS {
        // Open History stays out of the menu until the History window exists.
        if action == HotkeyAction::OpenHistory && !HISTORY_WINDOW_READY {
            continue;
        }
        menu.append(&MenuItem::with_id(app, id, text, true, None::<&str>)?)?;
    }
    menu.append(&MenuItem::with_id(
        app,
        "settings",
        "Settings…",
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        "quit",
        "Quit SnapJaw",
        true,
        None::<&str>,
    )?)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("SnapJaw")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "quit" => app.exit(0),
            "settings" => settings_view::open_window(app),
            id => {
                if let Some(action) = action_for(id) {
                    actions::run(app, action);
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Show or hide the tray icon to match the setting, creating it if needed.
pub fn set_visible(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    match app.tray_by_id(TRAY_ID) {
        Some(tray) => tray.set_visible(visible),
        None if visible => create(app),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_map_to_actions() {
        assert_eq!(
            action_for("capture_region"),
            Some(HotkeyAction::CaptureRegion)
        );
        assert_eq!(
            action_for("capture_all"),
            Some(HotkeyAction::CaptureAllScreens)
        );
        assert_eq!(
            action_for("capture_scrolling"),
            Some(HotkeyAction::ScrollingCapture)
        );
        assert_eq!(action_for("ocr"), Some(HotkeyAction::Ocr));
        assert_eq!(action_for("color_picker"), Some(HotkeyAction::ColorPicker));
        assert_eq!(action_for("ruler"), Some(HotkeyAction::Ruler));
        assert_eq!(action_for("open_history"), Some(HotkeyAction::OpenHistory));
        assert_eq!(action_for("open_last"), Some(HotkeyAction::OpenLast));
        assert_eq!(action_for("pin_last"), Some(HotkeyAction::PinLast));
        assert_eq!(action_for("quit"), None);
    }
}
