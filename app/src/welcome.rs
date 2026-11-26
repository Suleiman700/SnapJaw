//! First run (spec §3, owner decision 2026-11-26): a welcome window that asks for
//! the save folder (skippable), shows the macOS permissions and the default
//! hotkeys. Settings are written when it closes, however it closes, so it is
//! shown once.

use crate::settings_view;
use crate::state::{AppState, lock};
use crate::windows;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};

pub fn open_window(app: &AppHandle) {
    match windows::open(app, windows::WELCOME_LABEL, &windows::WELCOME) {
        Ok((window, true)) => {
            let app = app.clone();
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Destroyed) {
                    mark_done(&app);
                }
            });
        }
        Ok(_) => {}
        Err(e) => {
            tracing::warn!(error = %e, "welcome window could not be opened");
            // Never show a broken first run again on every start.
            mark_done(app);
        }
    }
}

/// Write the current settings; the settings file existing means "first run done".
fn mark_done(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    if let Err(e) = state.store.save(&settings) {
        tracing::warn!(error = %e, "settings could not be saved");
    }
}

/// Done/Skip: keep the chosen folder (if any) and close; closing saves settings.
#[tauri::command]
pub async fn welcome_finish(
    app: AppHandle,
    window: WebviewWindow,
    save_folder: Option<String>,
) -> Result<(), String> {
    if let Some(folder) = save_folder {
        lock(&app.state::<AppState>().settings).output.save_folder = Some(PathBuf::from(folder));
    }
    window.destroy().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_settings(app: AppHandle) {
    settings_view::open_window(&app);
}
