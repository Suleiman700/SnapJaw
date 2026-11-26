//! The history window (spec §4): grid with search and filters, stats, star,
//! delete, clear all, open in the editor, copy. Items cross IPC as ids, sizes,
//! dates, mode, flags and `snapjaw://` URLs only.

use crate::clip;
use crate::editor;
use crate::flow;
use crate::media::{self, Part};
use crate::state::{AppState, lock};
use crate::windows;
use crate::work;
use serde::{Deserialize, Serialize};
use snapjaw_core::history::{CaptureRecord, ListFilter};
use snapjaw_core::mode::CaptureMode;
use tauri::{AppHandle, Emitter, Manager, State};

/// Items per request; the window asks for more with `offset`.
pub const PAGE: u32 = 120;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HistoryQuery {
    pub text: Option<String>,
    pub mode: Option<CaptureMode>,
    pub starred_only: bool,
    /// Inclusive, unix ms.
    pub from_ms: Option<i64>,
    /// Exclusive, unix ms.
    pub to_ms: Option<i64>,
    pub offset: u32,
}

pub fn to_filter(q: &HistoryQuery) -> ListFilter {
    ListFilter {
        query: q
            .text
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        mode: q.mode,
        starred_only: q.starred_only,
        from_ms: q.from_ms,
        to_ms: q.to_ms,
        limit: PAGE,
        offset: q.offset,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: i64,
    pub created_at: i64,
    pub mode: CaptureMode,
    pub width: u32,
    pub height: u32,
    pub starred: bool,
    pub size_bytes: u64,
    /// Has an annotation document (shown with an "Edited" badge).
    pub edited: bool,
    pub has_notes: bool,
    pub thumb_url: String,
    pub image_url: String,
}

pub fn to_item(r: &CaptureRecord, windows_os: bool) -> HistoryItem {
    HistoryItem {
        id: r.id,
        created_at: r.created_at,
        mode: r.mode,
        width: r.width,
        height: r.height,
        starred: r.starred,
        size_bytes: r.size_bytes,
        edited: r.annotations.is_some(),
        has_notes: !r.notes.trim().is_empty(),
        thumb_url: media::url(windows_os, &media::history_path(r.id, Part::Thumb)),
        image_url: media::url(windows_os, &media::history_path(r.id, Part::Image)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    /// The History setting.
    pub enabled: bool,
    /// The store is open (false when disabled or broken).
    pub available: bool,
    pub items: Vec<HistoryItem>,
    pub more: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryStatsView {
    pub enabled: bool,
    pub count: u64,
    pub bytes: u64,
    pub max_bytes: Option<u64>,
}

/// The History window (plan 1c-ii Tasks 3-4) is deferred. While `false`, the tray
/// item is hidden and the Open History hotkey is not registered (`NotAvailable`).
/// Set to `true` (and `HISTORY_WINDOW_READY` in `ui/src/settings/api.ts`) when
/// `history.html` lands.
pub const HISTORY_WINDOW_READY: bool = false;

/// Open (or focus) the history window.
pub fn open_window(app: &AppHandle) {
    if let Err(e) = windows::open(app, windows::HISTORY_LABEL, &windows::HISTORY) {
        tracing::warn!(error = %e, "history window could not be opened");
        flow::toast(app, "The history window could not be opened.");
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit("history:changed", ());
}

fn read_error(e: snapjaw_core::Error) -> String {
    tracing::warn!(error = %e, "history could not be read");
    "History could not be read.".into()
}

#[tauri::command]
pub fn history_list(
    state: State<'_, AppState>,
    query: HistoryQuery,
) -> Result<HistoryPage, String> {
    let enabled = state.settings().history.enabled;
    let guard = lock(&state.history);
    let Some(store) = guard.as_ref() else {
        return Ok(HistoryPage {
            enabled,
            available: false,
            items: Vec::new(),
            more: false,
        });
    };
    let records = store.list(&to_filter(&query)).map_err(read_error)?;
    Ok(HistoryPage {
        enabled,
        available: true,
        more: records.len() == PAGE as usize,
        items: records.iter().map(|r| to_item(r, cfg!(windows))).collect(),
    })
}

#[tauri::command]
pub fn history_stats(state: State<'_, AppState>) -> HistoryStatsView {
    let history = state.settings().history;
    let stats = lock(&state.history)
        .as_ref()
        .and_then(|store| store.stats().ok())
        .unwrap_or_default();
    HistoryStatsView {
        enabled: history.enabled,
        count: stats.count,
        bytes: stats.bytes,
        max_bytes: history.max_size_mb.map(|mb| mb.saturating_mul(1024 * 1024)),
    }
}

#[tauri::command]
pub fn history_set_starred(app: AppHandle, id: i64, starred: bool) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        let store = guard.as_ref().ok_or("History is not available.")?;
        store.set_starred(id, starred).map_err(|e| {
            tracing::warn!(error = %e, "star could not be changed");
            "The capture could not be updated.".to_string()
        })?;
    }
    changed(&app);
    Ok(())
}

/// Delete several captures; returns how many were removed.
#[tauri::command]
pub fn history_delete(app: AppHandle, ids: Vec<i64>) -> Result<u32, String> {
    let (deleted, failed) = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        let store = guard.as_ref().ok_or("History is not available.")?;
        let mut deleted = 0u32;
        let mut failed = 0u32;
        for id in ids {
            match store.delete(id) {
                Ok(_) => deleted += 1,
                Err(snapjaw_core::Error::NotFound(_)) => {}
                Err(e) => {
                    tracing::warn!(error = %e, "deleting a capture failed");
                    failed += 1;
                }
            }
        }
        (deleted, failed)
    };
    changed(&app);
    tracing::info!(deleted, failed, "history items deleted");
    if failed > 0 {
        return Err("Some captures could not be deleted.".into());
    }
    Ok(deleted)
}

/// "Clear all" (spec §4); starred captures only with `include_starred`.
#[tauri::command]
pub fn history_clear(app: AppHandle, include_starred: bool) -> Result<u64, String> {
    let report = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        let store = guard.as_ref().ok_or("History is not available.")?;
        store.clear(include_starred).map_err(|e| {
            tracing::warn!(error = %e, "clearing history failed");
            "History could not be cleared completely.".to_string()
        })?
    };
    changed(&app);
    tracing::info!(
        deleted = report.deleted,
        freed_bytes = report.freed_bytes,
        include_starred,
        "history cleared"
    );
    Ok(report.deleted as u64)
}

#[tauri::command]
pub async fn history_open(app: AppHandle, id: i64) -> Result<(), String> {
    editor::open_history_item(&app, id);
    Ok(())
}

/// Copy the stored original (the page flattens edited captures itself and uses
/// `copy_png`).
#[tauri::command]
pub async fn history_copy(app: AppHandle, id: i64) -> Result<(), String> {
    work::blocking(move || {
        let path = {
            let state = app.state::<AppState>();
            let guard = lock(&state.history);
            let store = guard.as_ref().ok_or("History is not available.")?;
            store
                .get(id)
                .map_err(read_error)?
                .ok_or("That capture is no longer in history.")?
                .image_path
        };
        let image = image::open(path)
            .map_err(|e| {
                tracing::warn!(error = %e, "history image could not be read");
                "The image could not be read.".to_string()
            })?
            .to_rgba8();
        clip::write_image(&app, &image)
    })
    .await
}

#[tauri::command]
pub fn history_annotations(state: State<'_, AppState>, id: i64) -> Option<String> {
    lock(&state.history)
        .as_ref()?
        .get(id)
        .ok()
        .flatten()
        .and_then(|r| r.annotations)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn record() -> CaptureRecord {
        CaptureRecord {
            id: 42,
            created_at: 1_795_000_000_000,
            mode: CaptureMode::Window,
            width: 800,
            height: 600,
            image_path: PathBuf::from("/private/history/11-2026/secret_name.png"),
            thumb_path: PathBuf::from("/private/history/11-2026/secret_name.thumb.png"),
            annotations: Some("{}".into()),
            notes: "  ".into(),
            ocr_text: "private words".into(),
            starred: true,
            size_bytes: 1234,
            app: Some("Secret App".into()),
        }
    }

    #[test]
    fn query_becomes_a_filter() {
        let q: HistoryQuery = serde_json::from_str(
            r#"{"text":"  invoice  ","mode":"window","starredOnly":true,"offset":120}"#,
        )
        .unwrap();
        let f = to_filter(&q);
        assert_eq!(f.query.as_deref(), Some("invoice"));
        assert_eq!(f.mode, Some(CaptureMode::Window));
        assert!(f.starred_only);
        assert_eq!((f.limit, f.offset), (PAGE, 120));
        let blank: HistoryQuery = serde_json::from_str(r#"{"text":"   "}"#).unwrap();
        assert_eq!(to_filter(&blank).query, None);
    }

    #[test]
    fn items_carry_no_paths_names_or_text() {
        let item = to_item(&record(), false);
        assert!(item.edited && item.starred && !item.has_notes);
        assert_eq!(item.thumb_url, "snapjaw://localhost/history/42/thumb");
        let json = serde_json::to_string(&item).unwrap();
        for private in ["secret_name", "/private", "Secret App", "private words"] {
            assert!(!json.contains(private), "{private} leaked");
        }
        assert!(json.contains("\"createdAt\":1795000000000"));
    }
}
