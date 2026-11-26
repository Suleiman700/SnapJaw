//! Pin windows (spec §4): a borderless, always-on-top window showing one image.
//! Drag to move, scroll to resize (around the centre), opacity slider, double-click
//! opens the editor, Esc closes. Each pin is a doc (`docs.rs`) shown through the
//! `snapjaw://` scheme; its window is `pin-<doc id>`.

use crate::clip::png_body;
use crate::coords::Units;
use crate::docs::{Doc, Docs, HISTORY_WAIT};
use crate::editor;
use crate::flow;
use crate::media::{self, Part};
use crate::output_files;
use crate::overlay;
use crate::state::{AppState, Delivered, lock};
use crate::work;
use image::RgbaImage;
use serde::Serialize;
use snapjaw_core::geometry::Rect;
use snapjaw_core::history::ListFilter;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::ipc::Request;
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

pub const LABEL_PREFIX: &str = "pin-";
/// A new pin covers at most this share of its monitor's work area.
pub const MAX_SHARE: f64 = 0.8;
/// Smallest pin side, in logical pixels.
pub const MIN_SIDE: f64 = 32.0;
/// Largest zoom relative to the pin's natural size.
pub const MAX_ZOOM: f64 = 8.0;

pub fn label(doc_id: u64) -> String {
    format!("{LABEL_PREFIX}{doc_id}")
}

pub fn doc_id_of(label: &str) -> Option<u64> {
    label.strip_prefix(LABEL_PREFIX)?.parse().ok()
}

/// Zoom at which `natural` (logical size) fits in `share` of `area`; never above 1.
pub fn fit_zoom(natural: (f64, f64), area: (f64, f64), share: f64) -> f64 {
    let z = (area.0 * share / natural.0).min(area.1 * share / natural.1);
    if z.is_finite() { z.min(1.0) } else { 1.0 }
}

/// Keep the short side at least `MIN_SIDE` and the zoom at most `MAX_ZOOM`.
pub fn clamp_zoom(zoom: f64, natural: (f64, f64)) -> f64 {
    let short = natural.0.min(natural.1).max(1.0);
    let min = (MIN_SIDE / short).min(1.0);
    if zoom.is_finite() {
        zoom.clamp(min, MAX_ZOOM)
    } else {
        1.0
    }
}

/// Top-left that keeps the centre of `pos`/`size` when the size becomes `new_size`.
pub fn keep_centre(pos: (f64, f64), size: (f64, f64), new_size: (f64, f64)) -> (f64, f64) {
    (
        pos.0 + (size.0 - new_size.0) / 2.0,
        pos.1 + (size.1 - new_size.1) / 2.0,
    )
}

/// Natural (zoom 1) logical size of each open pin, by doc id.
#[derive(Default)]
pub struct Pins(Mutex<HashMap<u64, (f64, f64)>>);

/// After-capture handler for "Pin" (registered in `lib.rs`).
pub fn open_delivered(app: &AppHandle, delivered: &Delivered) -> Option<u64> {
    let mut doc = Doc::new(
        Arc::clone(&delivered.image),
        delivered.history_id,
        delivered.file_stem.clone(),
    );
    doc.history_pending = delivered.history_pending;
    open_or_report(app, doc, delivered.source)
}

fn open_or_report(app: &AppHandle, doc: Doc, source: Option<Rect>) -> Option<u64> {
    let id = app.state::<Docs>().insert(doc);
    if let Err(e) = open(app, id, source) {
        tracing::warn!(error = %e, "pin window could not be opened");
        if let Some(window) = app.get_webview_window(&label(id)) {
            let _ = window.destroy();
        }
        app.state::<Docs>().remove(id);
        flow::toast(app, "The pin could not be opened.");
        return None;
    }
    Some(id)
}

/// Pin `image` (from the editor or history) centred on the monitor under the cursor.
pub fn open_image(app: &AppHandle, image: RgbaImage, history_id: Option<i64>, file_stem: String) {
    open_or_report(app, Doc::new(Arc::new(image), history_id, file_stem), None);
}

/// "Pin last capture": the newest history item (its original image).
pub fn pin_last(app: &AppHandle) {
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
    };
    let Some(record) = newest else {
        flow::toast(app, "There is no capture in history yet.");
        return;
    };
    let app = app.clone();
    // Decoding a large PNG takes a moment; keep it off the caller's thread.
    std::thread::spawn(move || match image::open(&record.image_path) {
        Ok(img) => {
            let stem = record
                .image_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("snapjaw")
                .to_string();
            open_image(&app, img.to_rgba8(), Some(record.id), stem);
        }
        Err(e) => {
            tracing::warn!(error = %e, "history image could not be read");
            flow::toast(&app, "That capture could not be opened.");
        }
    });
}

fn build(app: &AppHandle, id: u64) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, label(id), WebviewUrl::App("pin.html".into()))
        .title("SnapJaw Pin")
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .accept_first_mouse(true)
        .focused(true)
        .visible(false)
        .build()
}

/// Create the pin window for doc `id`: over `source` (desktop units) when known,
/// else centred on the monitor under the cursor and fitted to it.
fn open(app: &AppHandle, id: u64, source: Option<Rect>) -> tauri::Result<()> {
    let (width, height) = app
        .state::<Docs>()
        .with(id, |d| d.image.dimensions())
        .ok_or(tauri::Error::WindowNotFound)?;
    let window = build(app, id)?;
    let natural = match source {
        Some(rect) => {
            overlay::place(&window, rect, Units::current())?;
            let scale = window.scale_factor()?;
            let size = window.inner_size()?.to_logical::<f64>(scale);
            (size.width, size.height)
        }
        None => centre_on_cursor_monitor(app, &window, (width, height))?,
    };
    lock(&app.state::<Pins>().0).insert(id, natural);
    let app_for_events = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            lock(&app_for_events.state::<Pins>().0).remove(&id);
            app_for_events.state::<Docs>().remove(id);
        }
    });
    window.show()?;
    window.set_focus()?;
    tracing::info!(width, height, in_place = source.is_some(), "pin opened");
    Ok(())
}

/// Natural size = image pixels at the monitor's scale; shrunk to fit.
fn centre_on_cursor_monitor(
    app: &AppHandle,
    window: &WebviewWindow,
    pixels: (u32, u32),
) -> tauri::Result<(f64, f64)> {
    let cursor = app.cursor_position()?;
    let monitor = match app.monitor_from_point(cursor.x, cursor.y)? {
        Some(m) => Some(m),
        None => app.primary_monitor()?,
    };
    let Some(monitor) = monitor else {
        let natural = (f64::from(pixels.0), f64::from(pixels.1));
        window.set_size(LogicalSize::new(natural.0, natural.1))?;
        return Ok(natural);
    };
    let scale = monitor.scale_factor();
    let natural = (f64::from(pixels.0) / scale, f64::from(pixels.1) / scale);
    let area = monitor.work_area();
    let area_logical = (
        f64::from(area.size.width) / scale,
        f64::from(area.size.height) / scale,
    );
    let zoom = fit_zoom(natural, area_logical, MAX_SHARE);
    let size = (natural.0 * zoom, natural.1 * zoom);
    let (x, y) = keep_centre(
        (f64::from(area.position.x), f64::from(area.position.y)),
        (f64::from(area.size.width), f64::from(area.size.height)),
        (size.0 * scale, size.1 * scale),
    );
    window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32))?;
    window.set_size(LogicalSize::new(size.0, size.1))?;
    Ok(natural)
}

fn pin_id(window: &WebviewWindow) -> Result<u64, String> {
    doc_id_of(window.label()).ok_or_else(|| "Not a pin window.".to_string())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinInit {
    pub image_url: String,
    pub width: u32,
    pub height: u32,
    /// Current zoom relative to the natural size (below 1 when fitted to the screen).
    pub zoom: f64,
}

#[tauri::command]
pub fn pin_init(window: WebviewWindow, app: AppHandle) -> Option<PinInit> {
    let id = doc_id_of(window.label())?;
    let (width, height) = app.state::<Docs>().with(id, |d| d.image.dimensions())?;
    let natural = *lock(&app.state::<Pins>().0).get(&id)?;
    let scale = window.scale_factor().ok()?;
    let size = window.inner_size().ok()?.to_logical::<f64>(scale);
    Some(PinInit {
        image_url: media::url(cfg!(windows), &media::doc_path(id, Part::Image)),
        width,
        height,
        zoom: size.width / natural.0,
    })
}

/// Resize to `zoom` × the natural size, keeping the centre. Returns the zoom used.
#[tauri::command]
pub fn pin_zoom(window: WebviewWindow, app: AppHandle, zoom: f64) -> Result<f64, String> {
    let id = pin_id(&window)?;
    let natural = *lock(&app.state::<Pins>().0)
        .get(&id)
        .ok_or("This pin is closed.")?;
    let zoom = clamp_zoom(zoom, natural);
    let resize = || -> tauri::Result<()> {
        let scale = window.scale_factor()?;
        let pos = window.outer_position()?;
        let size = window.outer_size()?;
        let new = (natural.0 * zoom, natural.1 * zoom);
        let (x, y) = keep_centre(
            (f64::from(pos.x), f64::from(pos.y)),
            (f64::from(size.width), f64::from(size.height)),
            (new.0 * scale, new.1 * scale),
        );
        window.set_size(LogicalSize::new(new.0, new.1))?;
        window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32))
    };
    resize().map_err(|e| {
        tracing::warn!(error = %e, "pin could not be resized");
        "The pin could not be resized.".to_string()
    })?;
    Ok(zoom)
}

/// Double-click: open the capture in the editor (the history item with its
/// annotations when there is one). The pin stays open.
#[tauri::command]
pub async fn pin_edit(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    let id = pin_id(&window)?;
    let docs = app.state::<Docs>();
    let history_id = docs
        .history_id(id, HISTORY_WAIT)
        .ok_or("This pin is closed.")?;
    let (image, stem) = docs
        .with(id, |d| (Arc::clone(&d.image), d.file_stem.clone()))
        .ok_or("This pin is closed.")?;
    match history_id {
        Some(hid) => editor::open_history_item(&app, hid),
        None => {
            let doc_id = app.state::<Docs>().insert(Doc::new(image, None, stem));
            if let Err(e) = editor::show(&app, doc_id) {
                tracing::warn!(error = %e, "editor window could not be opened");
                app.state::<Docs>().remove(doc_id);
                return Err("The editor could not be opened.".into());
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn pin_close(window: WebviewWindow) -> Result<(), String> {
    pin_id(&window)?;
    window.destroy().map_err(|e| e.to_string())
}

/// The editor's Pin button: pin the flattened image (PNG bytes as the raw body).
#[tauri::command]
pub async fn editor_pin(
    window: WebviewWindow,
    app: AppHandle,
    request: Request<'_>,
) -> Result<(), String> {
    let id = editor::doc_id_of(window.label()).ok_or("Not an editor window.")?;
    let png = png_body(&request)?;
    let docs = app.state::<Docs>();
    let history_id = docs
        .history_id(id, HISTORY_WAIT)
        .ok_or("This capture is no longer open.")?;
    let stem = docs
        .with(id, |d| d.file_stem.clone())
        .ok_or("This capture is no longer open.")?;
    let image = work::blocking(move || {
        output_files::decode_png(&png).map_err(|e| {
            tracing::warn!(error = %e, "editor image could not be decoded");
            "The image could not be prepared.".to_string()
        })
    })
    .await?;
    open_image(&app, image, history_id, stem);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip() {
        assert_eq!(label(7), "pin-7");
        assert_eq!(doc_id_of("pin-7"), Some(7));
        assert_eq!(doc_id_of("pin-x"), None);
        assert_eq!(doc_id_of("editor-7"), None);
    }

    #[test]
    fn fit_zoom_shrinks_big_images_only() {
        assert_eq!(fit_zoom((400.0, 300.0), (1000.0, 800.0), 0.8), 1.0);
        assert_eq!(fit_zoom((2000.0, 500.0), (1000.0, 800.0), 0.8), 0.4);
        assert_eq!(fit_zoom((500.0, 2000.0), (1000.0, 800.0), 0.8), 0.32);
        assert_eq!(fit_zoom((0.0, 0.0), (1000.0, 800.0), 0.8), 1.0);
    }

    #[test]
    fn clamp_zoom_limits() {
        assert_eq!(clamp_zoom(20.0, (100.0, 50.0)), MAX_ZOOM);
        assert_eq!(clamp_zoom(0.01, (100.0, 50.0)), MIN_SIDE / 50.0);
        assert_eq!(
            clamp_zoom(0.01, (20.0, 10.0)),
            1.0,
            "tiny pins never shrink"
        );
        assert_eq!(clamp_zoom(f64::NAN, (100.0, 50.0)), 1.0);
        assert_eq!(clamp_zoom(1.5, (100.0, 50.0)), 1.5);
    }

    #[test]
    fn keep_centre_moves_by_half_the_change() {
        assert_eq!(
            keep_centre((100.0, 100.0), (200.0, 100.0), (400.0, 200.0)),
            (0.0, 50.0)
        );
        assert_eq!(
            keep_centre((0.0, 0.0), (200.0, 100.0), (100.0, 50.0)),
            (50.0, 25.0)
        );
    }
}
