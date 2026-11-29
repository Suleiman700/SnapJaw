//! Editor windows (`editor-<doc id>`, spec §4) and the commands behind their
//! buttons. Flattening happens in the editor (spec §3); Rust decodes the PNG it
//! sends and encodes/saves it with the user's output settings off the UI thread.

use crate::clip::{self, png_body};
use crate::deliver;
use crate::docs::{Doc, DocPart, Docs, HISTORY_WAIT};
use crate::flow;
use crate::media::{self, Part};
use crate::output_files;
use crate::reveal::{self, Target};
use crate::state::{AppState, Delivered, lock};
use crate::windows;
use crate::work;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use snapjaw_core::history::{HistoryStore, ListFilter};
use snapjaw_core::hotkeys::HotkeyAction;
use snapjaw_core::output::{EncodeOptions, ImageFormat, encode};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::ipc::Request;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;

pub const LABEL_PREFIX: &str = "editor-";
/// After a close request the editor has this long to flatten and hand over the
/// capture (`editor_keep`) and store its changes. A second request closes at once.
const CLOSE_GRACE: Duration = Duration::from_secs(10);

pub fn label(doc_id: u64) -> String {
    format!("{LABEL_PREFIX}{doc_id}")
}

pub fn doc_id_of(label: &str) -> Option<u64> {
    label.strip_prefix(LABEL_PREFIX)?.parse().ok()
}

/// After-capture handler for "Open editor" (registered in `lib.rs`).
pub fn open_delivered(app: &AppHandle, delivered: &Delivered) -> Option<u64> {
    let mut doc = Doc::new(
        Arc::clone(&delivered.image),
        delivered.history_id,
        delivered.file_stem.clone(),
    );
    doc.history_pending = delivered.history_pending;
    doc.scale = Some(delivered.scale);
    let id = app.state::<Docs>().insert(doc);
    open_or_report(app, id).then_some(id)
}

fn open_or_report(app: &AppHandle, id: u64) -> bool {
    let started = std::time::Instant::now();
    match show(app, id) {
        Ok(()) => {
            tracing::info!(
                ms = started.elapsed().as_millis() as u64,
                "editor window opened"
            );
            true
        }
        Err(e) => {
            tracing::warn!(error = %e, "editor window could not be opened");
            app.state::<Docs>().remove(id);
            flow::toast(app, "The editor could not be opened.");
            false
        }
    }
}

/// Open history item `history_id` in the editor, or focus the editor showing it.
pub fn open_history_item(app: &AppHandle, history_id: i64) {
    if let Some(id) = app.state::<Docs>().find_history(history_id) {
        open_or_report(app, id);
        return;
    }
    let app = app.clone();
    // Decoding a large PNG takes a moment; keep it off the caller's thread.
    std::thread::spawn(move || match load_history_doc(&app, history_id) {
        Ok(doc) => {
            let id = app.state::<Docs>().insert(doc);
            open_or_report(&app, id);
        }
        Err(text) => flow::toast(&app, text),
    });
}

fn load_history_doc(app: &AppHandle, history_id: i64) -> Result<Doc, &'static str> {
    let (record, parts, max_part) = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        let store = guard.as_ref().ok_or("History is turned off.")?;
        let record = store
            .get(history_id)
            .ok()
            .flatten()
            .ok_or("That capture is no longer in history.")?;
        let parts = store.parts(history_id).unwrap_or_else(|e| {
            tracing::warn!(error = %e, "added captures could not be listed");
            Vec::new()
        });
        (record, parts, store.max_part(history_id).unwrap_or(0))
    };
    let image = image::open(&record.image_path)
        .map_err(|e| {
            tracing::warn!(error = %e, "history image could not be read");
            "That capture could not be opened."
        })?
        .to_rgba8();
    let stem = record
        .image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("snapjaw")
        .to_string();
    let mut doc = Doc::new(Arc::new(image), Some(record.id), stem);
    doc.annotations = record.annotations;
    doc.notes = record.notes;
    // Captures added in the editor. One that cannot be read is left out (the
    // editor drops its element).
    for part in parts {
        match image::open(&part.path) {
            Ok(img) => doc.parts.push(DocPart {
                key: part.part,
                image: Arc::new(img.to_rgba8()),
                scale: None,
                stored: true,
            }),
            Err(e) => {
                tracing::warn!(error = %e, part = part.part, "added capture could not be read")
            }
        }
    }
    doc.next_part = max_part.saturating_add(1);
    Ok(doc)
}

/// "Open last capture": the newest history item.
pub fn open_last(app: &AppHandle) {
    let newest = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        guard
            .as_ref()
            .and_then(|store| {
                store
                    .list(&ListFilter {
                        limit: 1,
                        ..ListFilter::default()
                    })
                    .ok()
            })
            .and_then(|records| records.into_iter().next())
            .map(|record| record.id)
    };
    match newest {
        Some(id) => open_history_item(app, id),
        None => flow::toast(app, "There is no capture in history yet."),
    }
}

/// Show doc `doc_id` in its editor window, creating the window if needed.
pub fn show(app: &AppHandle, doc_id: u64) -> tauri::Result<()> {
    let (window, created) = windows::open(app, &label(doc_id), &windows::EDITOR)?;
    if created {
        let app = app.clone();
        let target = window.clone();
        let closing = AtomicBool::new(false);
        window.on_window_event(move |event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                // First request: the editor stores its changes and calls
                // `editor_close`. A second request, or silence, closes without them.
                if closing.swap(true, Ordering::SeqCst) {
                    return;
                }
                api.prevent_close();
                if target
                    .emit_to(target.label(), "editor:close-requested", ())
                    .is_err()
                {
                    let _ = target.destroy();
                    return;
                }
                let late = target.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(CLOSE_GRACE);
                    let _ = late.destroy();
                });
            }
            WindowEvent::Destroyed => {
                app.state::<Docs>().remove(doc_id);
            }
            _ => {}
        });
    }
    Ok(())
}

fn doc_id(window: &WebviewWindow) -> Result<u64, String> {
    doc_id_of(window.label()).ok_or_else(|| "Not an editor window.".to_string())
}

fn gone() -> String {
    "This capture is no longer open.".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorInit {
    pub width: u32,
    pub height: u32,
    pub image_url: String,
    pub history_id: Option<i64>,
    pub annotations: Option<String>,
    pub notes: String,
    pub saved: bool,
    /// The capture's pixels per desktop unit, when known.
    pub scale: Option<f64>,
    /// Captures added to this one ("Add capture").
    pub parts: Vec<PartInit>,
}

/// A capture added to an editor doc, as the editor loads it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartInit {
    pub key: u32,
    pub width: u32,
    pub height: u32,
    pub url: String,
    pub scale: Option<f64>,
}

fn part_init(doc_id: u64, part: &DocPart) -> PartInit {
    PartInit {
        key: part.key,
        width: part.image.width(),
        height: part.image.height(),
        url: media::url(cfg!(windows), &media::doc_part_path(doc_id, part.key)),
        scale: part.scale,
    }
}

#[tauri::command]
pub fn editor_init(window: WebviewWindow, docs: State<'_, Docs>) -> Option<EditorInit> {
    let id = doc_id_of(window.label())?;
    docs.with(id, |d| {
        tracing::info!(
            ms_since_capture_delivered = d.created.elapsed().as_millis() as u64,
            "editor page asked for its capture"
        );
        EditorInit {
            width: d.image.width(),
            height: d.image.height(),
            image_url: media::url(cfg!(windows), &media::doc_path(id, Part::Image)),
            history_id: d.history_id,
            annotations: d.annotations.clone(),
            notes: d.notes.clone(),
            saved: d.saved_path.is_some(),
            scale: d.scale,
            parts: d.parts.iter().map(|p| part_init(id, p)).collect(),
        }
    })
}

/// What "Add capture" captures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AddMode {
    Region,
    Window,
    Screen,
    AllScreens,
}

impl AddMode {
    pub fn action(self) -> HotkeyAction {
        match self {
            AddMode::Region => HotkeyAction::CaptureRegion,
            AddMode::Window => HotkeyAction::CaptureWindow,
            AddMode::Screen => HotkeyAction::CaptureScreen,
            AddMode::AllScreens => HotkeyAction::CaptureAllScreens,
        }
    }
}

/// "Add capture": hide this editor and run a normal capture whose result is
/// added to this doc (`add_part`). Esc in the capture brings the editor back
/// unchanged (`flow::cancel`).
#[tauri::command]
pub fn editor_add_capture(
    window: WebviewWindow,
    app: AppHandle,
    mode: AddMode,
) -> Result<(), String> {
    let id = doc_id(&window)?;
    app.state::<Docs>().with(id, |_| ()).ok_or_else(gone)?;
    flow::trigger_insert(&app, mode.action(), id)?;
    if let Err(e) = window.hide() {
        tracing::warn!(error = %e, "could not hide the editor for a capture");
    }
    tracing::info!(mode = ?mode, "adding a capture to an editor document");
    Ok(())
}

/// Bring editor `doc_id` back after "Add capture".
pub fn reveal(app: &AppHandle, doc_id: u64) {
    if let Some(window) = app.get_webview_window(&label(doc_id)) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// The capture made by "Add capture" for doc `doc_id`: keep its pixels with the
/// doc, bring the editor back and let it place the image.
pub fn add_part(app: &AppHandle, doc_id: u64, image: RgbaImage, scale: f64) {
    let (width, height) = image.dimensions();
    let part = app
        .state::<Docs>()
        .with(doc_id, |d| {
            let key = d.add_part(Arc::new(image), Some(scale));
            d.parts
                .iter()
                .find(|p| p.key == key)
                .map(|p| part_init(doc_id, p))
        })
        .flatten();
    let Some(part) = part else {
        flow::toast(app, "The editor was closed, so the capture was not added.");
        return;
    };
    reveal(app, doc_id);
    let label = label(doc_id);
    if let Err(e) = app.emit_to(label.as_str(), "editor:part-added", part) {
        tracing::warn!(error = %e, "the editor could not be told about the added capture");
    }
    tracing::info!(width, height, "capture added to an editor document");
}

/// Write to the history item, treating "already deleted" as nothing to do.
pub(crate) fn store_in_history(
    app: &AppHandle,
    history_id: Option<i64>,
    write: impl FnOnce(&HistoryStore, i64) -> snapjaw_core::Result<()>,
) -> Result<(), String> {
    let Some(hid) = history_id else {
        return Ok(());
    };
    let state = app.state::<AppState>();
    let guard = lock(&state.history);
    let Some(store) = guard.as_ref() else {
        return Ok(());
    };
    match write(store, hid) {
        Ok(()) | Err(snapjaw_core::Error::NotFound(_)) => Ok(()),
        Err(e) => {
            tracing::warn!(error = %e, "editor changes could not be stored in history");
            Err("Your changes could not be saved to history.".into())
        }
    }
}

#[tauri::command]
pub fn editor_set_notes(
    window: WebviewWindow,
    app: AppHandle,
    notes: String,
) -> Result<(), String> {
    let id = doc_id(&window)?;
    let docs = app.state::<Docs>();
    let history_id = docs.history_id(id, HISTORY_WAIT).ok_or_else(gone)?;
    docs.with(id, |d| d.notes.clone_from(&notes))
        .ok_or_else(gone)?;
    store_in_history(&app, history_id, |store, hid| store.set_notes(hid, &notes))
}

/// Store the annotation document, notes and the added captures it shows
/// (`parts`; spec §4: closing auto-saves), then close the window.
#[tauri::command]
pub async fn editor_close(
    window: WebviewWindow,
    app: AppHandle,
    annotations: Option<String>,
    notes: String,
    parts: Option<Vec<u32>>,
) -> Result<(), String> {
    let id = doc_id(&window)?;
    let docs = app.state::<Docs>();
    let history_id = docs.history_id(id, HISTORY_WAIT).flatten();
    docs.with(id, |d| {
        d.annotations.clone_from(&annotations);
        d.notes.clone_from(&notes);
    });
    // Encode new added captures before taking the history lock.
    let new_parts = match (&parts, history_id) {
        (Some(shown), Some(_)) => {
            let todo = docs.with(id, |d| d.unstored(shown)).unwrap_or_default();
            let level = app.state::<AppState>().settings().output.png_level;
            work::blocking(move || encode_parts(todo, level)).await?
        }
        _ => Vec::new(),
    };
    let stored = store_in_history(&app, history_id, |store, hid| {
        if let Some(shown) = &parts {
            for (key, png) in &new_parts {
                store.add_part(hid, *key, png)?;
            }
            // Captures removed from the document leave the history too.
            store.retain_parts(hid, shown)?;
        }
        store.set_annotations(hid, annotations.as_deref())?;
        store.set_notes(hid, &notes)
    });
    if stored.is_ok() {
        let keys: Vec<u32> = new_parts.iter().map(|(k, _)| *k).collect();
        docs.with(id, |d| d.mark_stored(&keys));
    }
    if let Err(text) = &stored {
        flow::toast(&app, text);
    }
    if history_id.is_some() {
        let _ = app.emit("history:changed", ());
    }
    window.destroy().map_err(|e| e.to_string())
}

/// PNG bytes of added captures, for the history.
fn encode_parts(
    parts: Vec<(u32, Arc<RgbaImage>)>,
    png_level: u8,
) -> Result<Vec<(u32, Vec<u8>)>, String> {
    let options = EncodeOptions {
        format: ImageFormat::Png,
        png_level,
        ..EncodeOptions::default()
    };
    parts
        .into_iter()
        .map(|(key, image)| {
            encode(&image, &options).map(|png| (key, png)).map_err(|e| {
                tracing::warn!(error = %e, "an added capture could not be encoded");
                "Your changes could not be saved to history.".to_string()
            })
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum SaveReply {
    Saved,
    /// No save folder is set and the folder picker was cancelled.
    NoFolder,
    /// Save As dialog cancelled.
    Cancelled,
}

#[tauri::command]
pub async fn editor_save(
    window: WebviewWindow,
    app: AppHandle,
    request: Request<'_>,
) -> Result<SaveReply, String> {
    let id = doc_id(&window)?;
    let png = png_body(&request)?;
    work::blocking(move || save(&app, id, &png, false)).await
}

#[tauri::command]
pub async fn editor_save_as(
    window: WebviewWindow,
    app: AppHandle,
    request: Request<'_>,
) -> Result<SaveReply, String> {
    let id = doc_id(&window)?;
    let png = png_body(&request)?;
    work::blocking(move || save(&app, id, &png, true)).await
}

fn save(app: &AppHandle, id: u64, png: &[u8], save_as: bool) -> Result<SaveReply, String> {
    let image = decode(png)?;
    let (stem, previous) = save_target(app, id)?;
    let reply = save_image(app, id, &image, &stem, previous, save_as)?;
    if reply == SaveReply::Saved {
        tracing::info!(
            width = image.width(),
            height = image.height(),
            save_as,
            "editor image saved"
        );
    }
    Ok(reply)
}

fn decode(png: &[u8]) -> Result<RgbaImage, String> {
    output_files::decode_png(png).map_err(|e| {
        tracing::warn!(error = %e, "editor image could not be decoded");
        "The image could not be prepared.".to_string()
    })
}

/// The doc's file stem and the file this editor saved before, if any.
fn save_target(app: &AppHandle, id: u64) -> Result<(String, Option<PathBuf>), String> {
    app.state::<Docs>()
        .with(id, |d| (d.file_stem.clone(), d.saved_path.clone()))
        .ok_or_else(gone)
}

/// Save (or Save As) `image`: replace the file saved before, else write a new
/// file in the save folder, asking for one (and remembering it) if none is set.
fn save_image(
    app: &AppHandle,
    id: u64,
    image: &RgbaImage,
    stem: &str,
    previous: Option<PathBuf>,
    save_as: bool,
) -> Result<SaveReply, String> {
    let settings = app.state::<AppState>().settings();
    let base = settings.output.encode_options();
    let written = if save_as {
        let mut dialog = app
            .dialog()
            .file()
            .set_title("Save screenshot as")
            .set_file_name(format!("{stem}.{}", base.format.extension()));
        for (name, extensions) in output_files::save_filters(base.format) {
            dialog = dialog.add_filter(name, extensions);
        }
        if let Some(dir) = &settings.output.save_folder {
            dialog = dialog.set_directory(dir);
        }
        let Some(chosen) = dialog.blocking_save_file().and_then(|p| p.into_path().ok()) else {
            return Ok(SaveReply::Cancelled);
        };
        write_replacing(&chosen, image, base)
    } else if let Some(path) = previous {
        // Saving again replaces the file this editor wrote before.
        write_replacing(&path, image, base)
    } else {
        let Some(dir) = settings.output.save_folder.clone().or_else(|| {
            let picked = flow::ask_folder(app);
            if let Some(dir) = &picked {
                flow::remember_folder(app, dir);
            }
            picked
        }) else {
            return Ok(SaveReply::NoFolder);
        };
        deliver::save_file(&dir, stem, image, &base).map_err(|e| e.to_string())
    };
    let path = written.map_err(|e| {
        tracing::warn!(error = %e, "saving from the editor failed");
        "Could not save the file.".to_string()
    })?;
    app.state::<Docs>().with(id, |d| d.saved_path = Some(path));
    Ok(SaveReply::Saved)
}

/// Header carrying whether `editor_keep` also saves ("1") or only copies.
const KEEP_SAVE_HEADER: &str = "x-snapjaw-save";

/// Closing keeps the capture (Esc or the close button): copy the flattened PNG
/// and, when asked, save it like Save does. Returns once the image is received;
/// the work and its toast run in the background so the window can close now.
#[tauri::command]
pub fn editor_keep(
    window: WebviewWindow,
    app: AppHandle,
    request: Request<'_>,
) -> Result<(), String> {
    let id = doc_id(&window)?;
    let png = png_body(&request)?;
    let with_save = request
        .headers()
        .get(KEEP_SAVE_HEADER)
        .is_some_and(|v| v.as_bytes() == b"1");
    // Read now: the doc is dropped when the window closes.
    let (stem, previous) = save_target(&app, id)?;
    std::thread::spawn(move || {
        let (copied, saved) = match decode(&png) {
            Ok(image) => {
                let copied = clip::write_image(&app, &image);
                let saved = with_save.then(|| save_image(&app, id, &image, &stem, previous, false));
                (copied, saved)
            }
            Err(e) => (Err(e.clone()), with_save.then_some(Err(e))),
        };
        if let Some(Ok(SaveReply::Saved)) = saved {
            tracing::info!("editor image kept on close");
        }
        flow::toast(&app, &keep_message(&copied, saved.as_ref()));
    });
    Ok(())
}

/// The toast after closing: what was copied and saved.
fn keep_message(copied: &Result<(), String>, saved: Option<&Result<SaveReply, String>>) -> String {
    match (copied, saved) {
        (Ok(()), None) => "Copied.".into(),
        (Ok(()), Some(Ok(SaveReply::Saved))) => "Copied and saved.".into(),
        (Ok(()), Some(Ok(_))) => "Copied. Not saved: no folder chosen.".into(),
        (Ok(()), Some(Err(e))) => format!("Copied. {e}"),
        (Err(e), None | Some(Err(_))) => e.clone(),
        (Err(e), Some(Ok(SaveReply::Saved))) => format!("Saved. {e}"),
        (Err(e), Some(Ok(_))) => format!("{e} Not saved: no folder chosen."),
    }
}

fn write_replacing(path: &Path, image: &RgbaImage, base: EncodeOptions) -> Result<PathBuf, String> {
    let (path, format) = output_files::format_for_path(path, base.format);
    let bytes = encode(image, &EncodeOptions { format, ..base }).map_err(|e| e.to_string())?;
    output_files::replace_file(&path, &bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Show the saved file, else the save folder, else the history file.
#[tauri::command]
pub fn editor_reveal(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    let id = doc_id(&window)?;
    let docs = app.state::<Docs>();
    let history_id = docs.history_id(id, HISTORY_WAIT).ok_or_else(gone)?;
    let saved = docs.with(id, |d| d.saved_path.clone()).ok_or_else(gone)?;
    let save_folder = app.state::<AppState>().settings().output.save_folder;
    let target = if let Some(path) = saved {
        Target::Select(path)
    } else if let Some(dir) = save_folder {
        Target::Open(dir)
    } else if let Some(path) = history_id.and_then(|hid| history_image_path(&app, hid)) {
        Target::Select(path)
    } else {
        return Err("Nothing has been saved yet.".into());
    };
    reveal::run(&target).map_err(|e| {
        tracing::warn!(error = %e, "could not open the folder");
        "Could not open the folder.".to_string()
    })
}

fn history_image_path(app: &AppHandle, history_id: i64) -> Option<PathBuf> {
    let state = app.state::<AppState>();
    let guard = lock(&state.history);
    guard
        .as_ref()?
        .get(history_id)
        .ok()
        .flatten()
        .map(|r| r.image_path)
}

/// Delete the capture from history (the UI confirms first) and close the editor.
#[tauri::command]
pub async fn editor_delete(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    let id = doc_id(&window)?;
    // Waits for an entry still being written, so a fresh capture is really deleted.
    let history_id = app.state::<Docs>().history_id(id, HISTORY_WAIT).flatten();
    if let Some(hid) = history_id {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        if let Some(store) = guard.as_ref() {
            match store.delete(hid) {
                Ok(_) | Err(snapjaw_core::Error::NotFound(_)) => {}
                Err(e) => {
                    tracing::warn!(error = %e, "deleting a capture failed");
                    return Err("The capture could not be deleted.".into());
                }
            }
        }
        drop(guard);
        let _ = app.emit("history:changed", ());
    }
    app.state::<Docs>().remove(id);
    window.destroy().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip() {
        assert_eq!(label(12), "editor-12");
        assert_eq!(doc_id_of("editor-12"), Some(12));
        assert_eq!(doc_id_of("editor-x"), None);
        assert_eq!(doc_id_of("history"), None);
    }

    #[test]
    fn add_capture_modes_from_the_ui_are_normal_captures() {
        for (json, action) in [
            ("\"region\"", HotkeyAction::CaptureRegion),
            ("\"window\"", HotkeyAction::CaptureWindow),
            ("\"screen\"", HotkeyAction::CaptureScreen),
            ("\"allScreens\"", HotkeyAction::CaptureAllScreens),
        ] {
            let mode: AddMode = serde_json::from_str(json).unwrap();
            assert_eq!(mode.action(), action);
            assert!(flow::insertable(action), "{json}");
        }
        assert!(serde_json::from_str::<AddMode>("\"ocr\"").is_err());
        for tool in [
            HotkeyAction::Ocr,
            HotkeyAction::ColorPicker,
            HotkeyAction::Ruler,
            HotkeyAction::ScrollingCapture,
            HotkeyAction::OpenLast,
        ] {
            assert!(!flow::insertable(tool), "{tool:?}");
        }
    }

    #[test]
    fn part_init_points_at_the_doc_part_url() {
        let part = DocPart {
            key: 3,
            image: Arc::new(RgbaImage::new(4, 2)),
            scale: Some(2.0),
            stored: false,
        };
        let init = part_init(7, &part);
        assert_eq!((init.key, init.width, init.height), (3, 4, 2));
        assert!(init.url.ends_with("/doc/7/part/3"), "{}", init.url);
        assert_eq!(init.scale, Some(2.0));
    }

    #[test]
    fn save_reply_serializes_for_the_ui() {
        assert_eq!(
            serde_json::to_string(&SaveReply::NoFolder).unwrap(),
            r#"{"status":"no_folder"}"#
        );
    }

    #[test]
    fn keep_toast_says_what_happened() {
        let saved = Ok(SaveReply::Saved);
        let no_folder = Ok(SaveReply::NoFolder);
        let failed: Result<SaveReply, String> = Err("Could not save the file.".into());
        assert_eq!(keep_message(&Ok(()), Some(&saved)), "Copied and saved.");
        assert_eq!(
            keep_message(&Ok(()), Some(&no_folder)),
            "Copied. Not saved: no folder chosen."
        );
        assert_eq!(keep_message(&Ok(()), None), "Copied.");
        assert_eq!(
            keep_message(&Ok(()), Some(&failed)),
            "Copied. Could not save the file."
        );
        let no_copy: Result<(), String> = Err("Could not copy to the clipboard.".into());
        assert_eq!(
            keep_message(&no_copy, Some(&saved)),
            "Saved. Could not copy to the clipboard."
        );
    }
}
