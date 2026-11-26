//! "Copy + thumbnail preview" (spec §2): the shell has already copied the capture
//! and stored it in history; a small thumbnail appears in the corner, and clicking
//! it opens the editor on the same capture.

use crate::docs::{Doc, Docs};
use crate::editor;
use crate::media::{self, Part};
use crate::state::{Delivered, lock};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

pub const LABEL: &str = "preview";
/// Logical window size.
pub const SIZE: (f64, f64) = (240.0, 176.0);
/// Logical gap to the corner of the work area.
pub const MARGIN: f64 = 16.0;

/// The doc the preview shows, if any.
#[derive(Default)]
pub struct Preview(Mutex<Option<u64>>);

/// Physical top-left for a window of logical `size` in the bottom-end corner of a
/// work area given in physical pixels.
pub fn corner(
    work_pos: (i32, i32),
    work_size: (u32, u32),
    scale: f64,
    size: (f64, f64),
    margin: f64,
) -> (i32, i32) {
    let w = (size.0 * scale).round() as i32;
    let h = (size.1 * scale).round() as i32;
    let m = (margin * scale).round() as i32;
    (
        work_pos.0 + work_size.0 as i32 - w - m,
        work_pos.1 + work_size.1 as i32 - h - m,
    )
}

/// After-capture handler for "Copy + thumbnail preview" (registered in `lib.rs`).
pub fn show_delivered(app: &AppHandle, delivered: &Delivered) -> Option<u64> {
    let mut doc = Doc::new(
        Arc::clone(&delivered.image),
        delivered.history_id,
        delivered.file_stem.clone(),
    );
    doc.history_pending = delivered.history_pending;
    let id = app.state::<Docs>().insert(doc);
    let previous = lock(&app.state::<Preview>().0).replace(id);
    if let Some(old) = previous {
        release(app, old);
    }
    if let Err(e) = show(app) {
        tracing::warn!(error = %e, "preview window could not be shown");
        dismiss(app);
        return None;
    }
    Some(id)
}

/// Forget a doc the preview no longer shows, unless an editor opened it.
fn release(app: &AppHandle, doc_id: u64) {
    if app.get_webview_window(&editor::label(doc_id)).is_none() {
        app.state::<Docs>().remove(doc_id);
    }
}

fn show(app: &AppHandle) -> tauri::Result<()> {
    let window = match app.get_webview_window(LABEL) {
        Some(w) => w,
        None => build(app)?,
    };
    if let Some(monitor) = app.primary_monitor()? {
        let area = monitor.work_area();
        let (x, y) = corner(
            (area.position.x, area.position.y),
            (area.size.width, area.size.height),
            monitor.scale_factor(),
            SIZE,
            MARGIN,
        );
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    // An already loaded page reloads its thumbnail; a new one loads it on start.
    window.emit_to(LABEL, "preview:show", ())?;
    window.show()
}

fn build(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("preview.html".into()))
        .title("SnapJaw")
        .inner_size(SIZE.0, SIZE.1)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .focused(false)
        .visible(false)
        .shadow(true)
        .build()
}

/// Hide the preview and forget its doc unless the editor took it.
pub fn dismiss(app: &AppHandle) {
    let id = lock(&app.state::<Preview>().0).take();
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
    if let Some(id) = id {
        release(app, id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewInit {
    pub thumb_url: String,
    pub width: u32,
    pub height: u32,
}

#[tauri::command]
pub fn preview_init(app: AppHandle) -> Option<PreviewInit> {
    let id = (*lock(&app.state::<Preview>().0))?;
    let image = app.state::<Docs>().image(id)?;
    Some(PreviewInit {
        thumb_url: media::url(cfg!(windows), &media::doc_path(id, Part::Thumb)),
        width: image.width(),
        height: image.height(),
    })
}

/// Click on the thumbnail: open the editor on the same capture.
#[tauri::command]
pub async fn preview_open(app: AppHandle) -> Result<(), String> {
    let id = lock(&app.state::<Preview>().0).take();
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
    let Some(id) = id else {
        return Ok(());
    };
    editor::show(&app, id).map_err(|e| {
        tracing::warn!(error = %e, "editor window could not be opened");
        app.state::<Docs>().remove(id);
        "The editor could not be opened.".to_string()
    })
}

#[tauri::command]
pub fn preview_dismiss(app: AppHandle) {
    dismiss(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sits_in_the_bottom_end_corner_of_the_work_area() {
        assert_eq!(corner((0, 0), (1000, 800), 1.0, SIZE, MARGIN), (744, 608));
        // A Retina work area left of the primary, below a 25 px menu bar.
        assert_eq!(
            corner((-1920, 25), (1920, 1055), 2.0, SIZE, MARGIN),
            (-512, 696)
        );
    }
}
