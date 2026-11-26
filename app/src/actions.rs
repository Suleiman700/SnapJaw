//! What a hotkey, tray item or CLI command does.

use crate::editor;
use crate::flow;
use snapjaw_core::hotkeys::HotkeyAction;
use tauri::AppHandle;

pub fn run(app: &AppHandle, action: HotkeyAction) {
    match action {
        HotkeyAction::OpenLast => editor::open_last(app),
        other => flow::trigger(app, other),
    }
}
