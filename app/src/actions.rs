//! What a hotkey, tray item or CLI command does.

use crate::editor;
use crate::flow;
use crate::history_view;
use crate::pin;
use snapjaw_core::hotkeys::HotkeyAction;
use tauri::AppHandle;

pub fn run(app: &AppHandle, action: HotkeyAction) {
    match action {
        HotkeyAction::OpenLast => editor::open_last(app),
        HotkeyAction::PinLast => pin::pin_last(app),
        HotkeyAction::OpenHistory => history_view::open_window(app),
        other => flow::trigger(app, other),
    }
}
