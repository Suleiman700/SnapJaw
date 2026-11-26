//! Global hotkeys: registered from settings; pressing one triggers its capture.

use crate::actions;
use crate::registration::{self, HotkeyStatus};
use crate::state::{AppState, lock};
use snapjaw_core::hotkeys::Platform;
use snapjaw_core::settings::Settings;
use std::collections::HashMap;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let action = lock(&app.state::<AppState>().shortcuts)
                .get(&shortcut.id())
                .copied();
            if let Some(action) = action {
                actions::run(app, action);
            }
        })
        .build()
}

/// Replace all registrations with the ones in `settings`. A shortcut the OS
/// refuses is marked `InUse`; the others still work.
pub fn apply(app: &AppHandle, settings: &Settings) {
    let gs = app.global_shortcut();
    if let Err(e) = gs.unregister_all() {
        tracing::warn!(error = %e, "could not clear hotkeys");
    }
    let (register, mut status) = registration::plan(settings, Platform::current());
    let mut map = HashMap::new();
    for (action, accelerator) in register {
        let registered = accelerator
            .parse::<Shortcut>()
            .map_err(|e| e.to_string())
            .and_then(|s| gs.register(s).map(|()| s).map_err(|e| e.to_string()));
        match registered {
            Ok(shortcut) => {
                map.insert(shortcut.id(), action);
                status.insert(action, HotkeyStatus::Registered);
            }
            Err(_) => {
                tracing::warn!(?action, "hotkey could not be registered");
                status.insert(action, HotkeyStatus::InUse);
            }
        }
    }
    let state = app.state::<AppState>();
    *lock(&state.shortcuts) = map;
    *lock(&state.hotkey_status) = status;
}

/// Turn every global hotkey off (while the settings window records a shortcut).
/// `apply` turns them back on.
pub fn suspend(app: &AppHandle) {
    if let Err(e) = app.global_shortcut().unregister_all() {
        tracing::warn!(error = %e, "could not pause hotkeys");
    }
}
