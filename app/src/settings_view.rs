//! The settings window (spec §4): hotkey checks, file-name preview, folder
//! pickers, history location changes, log folder and macOS permissions. Saving is
//! 1b's `save_settings`.

use crate::deliver::{self, Captured};
use crate::flow;
use crate::history_view;
use crate::permissions::{self, PermissionKind, PermissionStatus};
use crate::reveal::{self, Target};
use crate::shortcuts;
use crate::startup;
use crate::state::{AppState, lock};
use crate::windows;
use crate::work;
use chrono::{DateTime, Local};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use snapjaw_core::filename::DEFAULT_PATTERN;
use snapjaw_core::hotkeys::{
    Accelerator, ConflictKind, HotkeyAction, HotkeyBinding, Platform, default_bindings,
    find_conflicts,
};
use snapjaw_core::mode::CaptureMode;
use snapjaw_core::output::ImageFormat;
use snapjaw_core::settings::Settings;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    /// The text is not a valid shortcut.
    Invalid,
    /// Another action resolves to the same physical shortcut.
    SameKey,
    /// The action is listed twice.
    Duplicate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyIssue {
    pub action: HotkeyAction,
    pub kind: IssueKind,
    pub with: Option<HotkeyAction>,
}

/// Problems in (possibly unsaved) bindings, so the table can flag them live.
pub fn hotkey_issues(bindings: &[HotkeyBinding], platform: Platform) -> Vec<HotkeyIssue> {
    let mut out = Vec::new();
    for b in bindings {
        if b.accelerator
            .as_deref()
            .is_some_and(|a| Accelerator::parse(a).is_err())
        {
            out.push(HotkeyIssue {
                action: b.action,
                kind: IssueKind::Invalid,
                with: None,
            });
        }
    }
    for c in find_conflicts(bindings, platform) {
        match c.kind {
            ConflictKind::SameKey => {
                out.push(HotkeyIssue {
                    action: c.first,
                    kind: IssueKind::SameKey,
                    with: Some(c.second),
                });
                out.push(HotkeyIssue {
                    action: c.second,
                    kind: IssueKind::SameKey,
                    with: Some(c.first),
                });
            }
            ConflictKind::DuplicateAction => out.push(HotkeyIssue {
                action: c.second,
                kind: IssueKind::Duplicate,
                with: None,
            }),
        }
    }
    out
}

/// What `pattern` produces for a sample capture (live preview in Output).
pub fn sample_file_name(pattern: &str, format: ImageFormat, at: DateTime<Local>) -> String {
    let sample = Captured {
        image: std::sync::Arc::new(RgbaImage::new(1, 1)),
        mode: CaptureMode::Region,
        app: Some("Google Chrome".into()),
        at,
    };
    // `normalize` replaces an empty pattern with the default when saving.
    let pattern = if pattern.trim().is_empty() {
        DEFAULT_PATTERN
    } else {
        pattern
    };
    format!(
        "{}.{}",
        deliver::file_stem(pattern, &sample, 1, "482913"),
        format.extension()
    )
}

pub fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Open (or focus) the settings window.
pub fn open_window(app: &AppHandle) {
    match windows::open(app, windows::SETTINGS_LABEL, &windows::SETTINGS) {
        Ok((window, true)) => {
            let app = app.clone();
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Destroyed) {
                    // Recording a shortcut suspends hotkeys; never leave them off.
                    shortcuts::apply(&app, &app.state::<AppState>().settings());
                }
            });
        }
        Ok(_) => {}
        Err(e) => {
            tracing::warn!(error = %e, "settings window could not be opened");
            flow::toast(app, "The settings window could not be opened.");
        }
    }
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle, title: String) -> Result<Option<String>, String> {
    work::blocking(move || {
        Ok(app
            .dialog()
            .file()
            .set_title(title)
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok())
            .map(|p| p.to_string_lossy().into_owned()))
    })
    .await
}

#[tauri::command]
pub fn filename_preview(pattern: String, format: ImageFormat) -> String {
    sample_file_name(&pattern, format, Local::now())
}

#[tauri::command]
pub fn hotkey_check(bindings: Vec<HotkeyBinding>) -> Vec<HotkeyIssue> {
    hotkey_issues(&bindings, Platform::current())
}

/// Canonical text of a recorded shortcut, or why it is not valid.
#[tauri::command]
pub fn accelerator_check(text: String) -> Result<String, String> {
    match Accelerator::parse(&text) {
        Ok(acc) => Ok(acc.to_canonical()),
        Err(snapjaw_core::Error::InvalidAccelerator(_, why)) => Err(why.to_string()),
        Err(_) => Err("not a valid shortcut".into()),
    }
}

#[tauri::command]
pub fn default_hotkeys() -> Vec<HotkeyBinding> {
    default_bindings()
}

#[tauri::command]
pub fn hotkeys_suspend(app: AppHandle, suspended: bool) {
    if suspended {
        shortcuts::suspend(&app);
    } else {
        shortcuts::apply(&app, &app.state::<AppState>().settings());
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationInfo {
    pub path: String,
    pub is_default: bool,
}

#[tauri::command]
pub fn history_location(state: State<'_, AppState>) -> LocationInfo {
    let history = state.settings().history;
    LocationInfo {
        path: state
            .paths
            .history_root(&history)
            .to_string_lossy()
            .into_owned(),
        is_default: history.location.is_none(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderInfo {
    pub has_history: bool,
    pub is_current: bool,
}

/// `path = None` inspects the private default folder.
#[tauri::command]
pub fn inspect_history_folder(state: State<'_, AppState>, path: Option<String>) -> FolderInfo {
    let folder = path
        .map(PathBuf::from)
        .unwrap_or_else(|| state.paths.default_history_root.clone());
    let current = state.paths.history_root(&state.settings().history);
    FolderInfo {
        has_history: folder.join("history.db").exists(),
        is_current: same_folder(&folder, &current),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationMode {
    /// Copy, verify, switch, then remove the old files.
    Move,
    /// Switch only; the old history stays where it is.
    Fresh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveSummary {
    pub captures: u64,
    pub bytes: u64,
    /// Old files that could not be removed.
    pub left_behind: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationChange {
    pub settings: Settings,
    pub moved: Option<MoveSummary>,
    pub notice: Option<String>,
}

/// `target = None` returns to the private default folder.
#[tauri::command]
pub async fn change_history_location(
    app: AppHandle,
    target: Option<String>,
    mode: LocationMode,
) -> Result<LocationChange, String> {
    work::blocking(move || change_location(&app, target.map(PathBuf::from), mode)).await
}

fn change_location(
    app: &AppHandle,
    target: Option<PathBuf>,
    mode: LocationMode,
) -> Result<LocationChange, String> {
    let state = app.state::<AppState>();
    let old_settings = state.settings();
    let old_root = state.paths.history_root(&old_settings.history);
    let mut new_settings = old_settings.clone();
    new_settings.history.location = target;
    let new_root = state.paths.history_root(&new_settings.history);
    if same_folder(&old_root, &new_root) {
        return Ok(LocationChange {
            settings: old_settings,
            moved: None,
            notice: None,
        });
    }

    // Hold the history lock throughout, so no capture lands in the old store
    // half-way through the move (a capture taken now waits).
    let mut guard = lock(&state.history);
    let relocation = match (mode, guard.as_ref()) {
        (LocationMode::Move, Some(store)) => Some(store.copy_to(&new_root).map_err(|e| {
            tracing::warn!(error = %e, "history move failed");
            e.to_string()
        })?),
        _ => None,
    };
    if let Err(e) = state.store.save(&new_settings) {
        tracing::warn!(error = %e, "settings could not be saved");
        if let Some(copy) = &relocation {
            copy.remove_copy();
        }
        return Err("Settings could not be saved, so history stays where it was.".into());
    }
    *lock(&state.settings) = new_settings.clone();
    // Close the old database before removing its files (Windows), then open the new one.
    *guard = None;
    let (store, notice) = startup::open_history(&state.paths, &new_settings);
    *guard = store;
    drop(guard);

    let remove_root = old_root == state.paths.default_history_root;
    let moved = relocation.map(|copy| MoveSummary {
        captures: copy.captures,
        bytes: copy.bytes,
        left_behind: copy.remove_old(remove_root),
    });
    tracing::info!(
        moved = moved.is_some(),
        captures = moved.map_or(0, |m| m.captures),
        "history location changed"
    );
    let _ = app.emit("settings:changed", &new_settings);
    let _ = app.emit("history:changed", ());
    Ok(LocationChange {
        settings: new_settings,
        moved,
        notice: notice.map(str::to_string),
    })
}

#[tauri::command]
pub fn open_log_folder(state: State<'_, AppState>) -> Result<(), String> {
    let file = state.paths.log_dir.join("snapjaw.log");
    let target = if file.exists() {
        Target::Select(file)
    } else {
        Target::Open(state.paths.log_dir.clone())
    };
    reveal::run(&target).map_err(|e| {
        tracing::warn!(error = %e, "log folder could not be opened");
        "The log folder could not be opened.".to_string()
    })
}

#[tauri::command]
pub fn permissions_status() -> PermissionStatus {
    permissions::status()
}

#[tauri::command]
pub fn open_permission_settings(kind: PermissionKind) {
    permissions::open_pane(kind);
}

#[tauri::command]
pub async fn open_history(app: AppHandle) {
    history_view::open_window(&app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn flags_invalid_and_both_sides_of_a_same_key_pair() {
        let bindings = vec![
            HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("Alt+Shift+1")),
            HotkeyBinding::new(HotkeyAction::CaptureWindow, Some("shift+alt+1")),
            HotkeyBinding::new(HotkeyAction::CaptureScreen, Some("Shift+")),
            HotkeyBinding::new(HotkeyAction::OpenHistory, None),
        ];
        let issues = hotkey_issues(&bindings, Platform::Other);
        assert!(issues.contains(&HotkeyIssue {
            action: HotkeyAction::CaptureScreen,
            kind: IssueKind::Invalid,
            with: None,
        }));
        assert!(issues.contains(&HotkeyIssue {
            action: HotkeyAction::CaptureRegion,
            kind: IssueKind::SameKey,
            with: Some(HotkeyAction::CaptureWindow),
        }));
        assert!(issues.contains(&HotkeyIssue {
            action: HotkeyAction::CaptureWindow,
            kind: IssueKind::SameKey,
            with: Some(HotkeyAction::CaptureRegion),
        }));
        assert_eq!(issues.len(), 3);
    }

    #[test]
    fn cmd_or_ctrl_clashes_with_ctrl_only_off_macos() {
        let bindings = vec![
            HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("CmdOrCtrl+Shift+A")),
            HotkeyBinding::new(HotkeyAction::CaptureWindow, Some("Ctrl+Shift+A")),
        ];
        assert_eq!(hotkey_issues(&bindings, Platform::Other).len(), 2);
        assert!(hotkey_issues(&bindings, Platform::MacOs).is_empty());
    }

    #[test]
    fn issue_serializes_for_the_ui() {
        let json = serde_json::to_string(&HotkeyIssue {
            action: HotkeyAction::CaptureRegion,
            kind: IssueKind::SameKey,
            with: Some(HotkeyAction::OpenHistory),
        })
        .unwrap();
        assert_eq!(
            json,
            r#"{"action":"capture_region","kind":"same_key","with":"open_history"}"#
        );
    }

    #[test]
    fn previews_file_names() {
        let at = Local.with_ymd_and_hms(2026, 11, 26, 14, 30, 5).unwrap();
        assert_eq!(
            sample_file_name("{app}_{stamp}_{rand}", ImageFormat::Png, at),
            "google-chrome_261126143005_482913.png"
        );
        assert_eq!(
            sample_file_name("{date}_{mode}_{n}", ImageFormat::Jpeg, at),
            "2026-11-26_region_1.jpg"
        );
        assert_eq!(
            sample_file_name("   ", ImageFormat::Webp, at),
            "google-chrome_261126143005_482913.webp"
        );
    }

    #[test]
    fn same_folder_compares_canonical_paths() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        std::fs::create_dir(&a).unwrap();
        assert!(same_folder(&a, &dir.path().join("a").join("..").join("a")));
        assert!(!same_folder(&a, dir.path()));
        assert!(same_folder(Path::new("/no/such"), Path::new("/no/such")));
    }

    #[test]
    fn location_mode_reads_snake_case() {
        assert_eq!(
            serde_json::from_str::<LocationMode>(r#""move""#).unwrap(),
            LocationMode::Move
        );
        assert_eq!(
            serde_json::from_str::<LocationMode>(r#""fresh""#).unwrap(),
            LocationMode::Fresh
        );
    }
}
