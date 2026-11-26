//! IPC commands for the overlay (1b) and the settings window (plan 1c).

use crate::coords::Units;
use crate::flow;
use crate::overlay;
use crate::registration::HotkeyStatus;
use crate::session::{OverlayInit, Selection};
use crate::startup;
use crate::state::{AppState, lock};
use snapjaw_core::color::Rgb;
use snapjaw_core::hotkeys::HotkeyAction;
use snapjaw_core::settings::Settings;
use std::collections::BTreeMap;
use tauri::{AppHandle, Emitter, State, WebviewWindow};

/// What the calling overlay window should show, or `None` if no capture is open.
#[tauri::command]
pub fn overlay_init(window: WebviewWindow, state: State<'_, AppState>) -> Option<OverlayInit> {
    let index = overlay::index_of(window.label())?;
    let capture = state.settings().capture;
    lock(&state.session)
        .as_ref()?
        .overlay_init(index, &capture, Units::current(), cfg!(windows))
}

/// The overlay has drawn its frame: show it. The one under the cursor takes focus.
#[tauri::command]
pub fn overlay_ready(
    window: WebviewWindow,
    state: State<'_, AppState>,
    session_id: u64,
) -> Result<(), String> {
    let focus = {
        let mut guard = lock(&state.session);
        let Some(session) = guard.as_mut().filter(|s| s.id == session_id) else {
            return Ok(());
        };
        session.shown = true;
        let index = overlay::index_of(window.label());
        let frame = index.and_then(|i| session.frames.frames.get(i));
        let monitor = frame.map(|f| f.monitor_id);
        tracing::info!(
            overlay = index,
            since_trigger_ms = session.triggered.elapsed().as_millis() as u64,
            width = frame.map(|f| f.image.width()),
            height = frame.map(|f| f.image.height()),
            "overlay drawn, showing"
        );
        monitor.is_some() && monitor == session.focus_monitor
    };
    window.show().map_err(|e| e.to_string())?;
    if focus {
        window.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn overlay_finish(app: AppHandle, session_id: u64, selection: Selection) {
    std::thread::spawn(move || flow::finish(&app, session_id, selection));
}

/// Colour-picker click: copy `color` (Shift held: the other format) and close.
#[tauri::command]
pub fn overlay_pick_color(app: AppHandle, session_id: u64, color: Rgb, alternate: bool) {
    std::thread::spawn(move || flow::pick_color(&app, session_id, color, alternate));
}

#[tauri::command]
pub fn overlay_cancel(app: AppHandle) {
    flow::cancel(&app);
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

/// Normalise, write and apply. Errors carry no paths.
#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<(), String> {
    let mut new = settings;
    // The history folder only changes through `change_history_location`, which
    // moves or reopens the history first.
    new.history.location = state.settings().history.location;
    new.normalize();
    state.store.save(&new).map_err(|e| e.to_string())?;
    let old = std::mem::replace(&mut *lock(&state.settings), new.clone());
    startup::apply_changes(&app, &old, &new);
    let _ = app.emit("settings:changed", &new);
    Ok(())
}

#[tauri::command]
pub fn hotkey_status(state: State<'_, AppState>) -> BTreeMap<HotkeyAction, HotkeyStatus> {
    lock(&state.hotkey_status).clone()
}
