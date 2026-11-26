//! App start: settings, history (with purge), autostart, first-run folder prompt,
//! and applying settings changes.

use crate::paths::AppPaths;
use crate::shortcuts;
use crate::state::{AppState, lock};
use crate::tray;
use chrono::Local;
use snapjaw_core::history::{HistoryStore, PurgePolicy};
use snapjaw_core::settings::{Settings, SettingsStore};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

/// Load settings; user-facing notices for anything unusual.
pub fn load_settings(store: &SettingsStore) -> (Settings, Vec<&'static str>) {
    match store.load() {
        Ok(loaded) => {
            let mut notices = Vec::new();
            if loaded.recovered_from_corrupt {
                notices.push("Settings were damaged and have been reset. A backup copy was kept.");
            }
            if loaded.newer_version.is_some() {
                notices.push("Settings come from a newer SnapJaw; unknown options were ignored.");
            }
            (loaded.settings, notices)
        }
        Err(e) => {
            tracing::warn!(error = %e, "settings could not be read; using defaults");
            (
                Settings::default(),
                vec!["Settings could not be read; using defaults."],
            )
        }
    }
}

/// Open history at its root and apply the purge rules; `None` if disabled or broken.
pub fn open_history(
    paths: &AppPaths,
    settings: &Settings,
) -> (Option<HistoryStore>, Option<&'static str>) {
    if !settings.history.enabled {
        return (None, None);
    }
    let store = match HistoryStore::open(&paths.history_root(&settings.history)) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(error = %e, "history could not be opened");
            return (
                None,
                Some("History is unavailable; captures are not being kept."),
            );
        }
    };
    match store.purge(
        &PurgePolicy::from(&settings.history),
        Local::now().timestamp_millis(),
    ) {
        Ok(r) => tracing::info!(
            deleted = r.deleted,
            freed_bytes = r.freed_bytes,
            "history purged"
        ),
        Err(e) => tracing::warn!(error = %e, "history purge failed"),
    }
    (Some(store), None)
}

pub fn apply_autostart(app: &AppHandle, enabled: bool) {
    let launcher = app.autolaunch();
    let result = match launcher.is_enabled() {
        Ok(current) if current == enabled => Ok(()),
        _ if enabled => launcher.enable(),
        _ => launcher.disable(),
    };
    if let Err(e) = result {
        tracing::warn!(error = %e, "launch-at-login could not be changed");
    }
}

/// First run: ask for the save folder. Skipping leaves `save_folder = None`, so each
/// save asks (spec §3). Either way settings are written, so this runs once.
pub fn first_run(app: &AppHandle) {
    let choose = app
        .dialog()
        .message(
            "Where should SnapJaw save your screenshots?\n\n\
             You can skip this. SnapJaw will then ask each time it saves, and you can \
             pick a folder later in Settings.",
        )
        .title("Welcome to SnapJaw")
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Choose Folder…".into(),
            "Skip".into(),
        ))
        .blocking_show();
    let folder = if choose {
        app.dialog()
            .file()
            .set_title("Folder for saved screenshots")
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok())
    } else {
        None
    };
    let state = app.state::<AppState>();
    let mut settings = lock(&state.settings);
    if folder.is_some() {
        settings.output.save_folder = folder;
    }
    if let Err(e) = state.store.save(&settings) {
        tracing::warn!(error = %e, "settings could not be saved");
    }
}
/// Apply what changed between `old` and `new` (called after `save_settings`).
pub fn apply_changes(app: &AppHandle, old: &Settings, new: &Settings) {
    if old.hotkeys != new.hotkeys {
        shortcuts::apply(app, new);
    }
    if old.general.launch_at_login != new.general.launch_at_login {
        apply_autostart(app, new.general.launch_at_login);
    }
    if old.general.show_tray_icon != new.general.show_tray_icon
        && let Err(e) = tray::set_visible(app, new.general.show_tray_icon)
    {
        tracing::warn!(error = %e, "tray icon could not be changed");
    }
    if old.history.enabled != new.history.enabled || old.history.location != new.history.location {
        // Moving existing history to a new location is plan 1c's settings flow.
        let state = app.state::<AppState>();
        let (store, notice) = open_history(&state.paths, new);
        *lock(&state.history) = store;
        if let Some(text) = notice {
            crate::flow::toast(app, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_settings_give_a_notice() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ nope").unwrap();
        let (settings, notices) = load_settings(&SettingsStore::new(path));
        assert_eq!(settings, Settings::default());
        assert_eq!(notices.len(), 1);
    }

    #[test]
    fn history_opens_at_the_chosen_location_and_can_be_disabled() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_dirs(dir.path(), dir.path(), dir.path());
        let mut s = Settings::default();
        s.history.location = Some(dir.path().join("picked"));
        let (store, notice) = open_history(&paths, &s);
        assert_eq!(store.unwrap().root(), dir.path().join("picked"));
        assert_eq!(notice, None);
        s.history.enabled = false;
        assert!(open_history(&paths, &s).0.is_none());
    }
}
