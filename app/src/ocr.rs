//! Text recognition (spec §2 OCR mode, §4 editor OCR panel) with the platform
//! engine from `snapjaw_core::ocr`. Engines run on worker threads. Recognised text
//! is never logged and never shown in toasts (only its length).

use crate::clip::png_body;
use crate::docs::{Docs, HISTORY_WAIT};
use crate::editor;
use crate::flow;
use crate::output_files;
use crate::work;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use snapjaw_core::geometry::Rect;
use snapjaw_core::ocr::{self, Availability, OcrEngine, RecognizedLine};
use std::sync::Arc;
use std::time::Instant;
use tauri::ipc::Request;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_clipboard_manager::ClipboardExt;

/// The platform engine, managed by Tauri.
pub struct Ocr(pub Arc<dyn OcrEngine>);

impl Default for Ocr {
    fn default() -> Self {
        Self(Arc::from(ocr::platform_engine()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrStatus {
    pub available: bool,
    /// Why it is unavailable and what to do (e.g. "install tesseract").
    pub message: Option<String>,
}

impl From<Availability> for OcrStatus {
    fn from(a: Availability) -> Self {
        match a {
            Availability::Ready => Self {
                available: true,
                message: None,
            },
            Availability::Missing(hint) => Self {
                available: false,
                message: Some(hint.to_string()),
            },
        }
    }
}

/// Text for the UI or a toast. Carries no recognised text and no paths.
pub fn user_message(e: &snapjaw_core::Error) -> String {
    match e {
        snapjaw_core::Error::OcrUnavailable(hint) => (*hint).to_string(),
        snapjaw_core::Error::EmptySelection => "The selected area is empty.".to_string(),
        _ => "Text recognition failed.".to_string(),
    }
}

/// Recognise `image` on the calling thread. Logs size, duration and length only.
pub fn recognize(engine: &dyn OcrEngine, image: &RgbaImage) -> Result<String, String> {
    let started = Instant::now();
    match engine.recognize(image) {
        Ok(text) => {
            tracing::info!(
                width = image.width(),
                height = image.height(),
                ms = started.elapsed().as_millis() as u64,
                chars = text.chars().count(),
                "text recognized"
            );
            Ok(text)
        }
        Err(e) => {
            tracing::warn!(error = %e, "text recognition failed");
            Err(user_message(&e))
        }
    }
}

/// Toast after the OCR overlay mode.
pub fn result_toast(result: &Result<String, String>, copied: bool) -> String {
    match result {
        Ok(text) if text.trim().is_empty() => "No text found in that area.".to_string(),
        Ok(text) if copied => format!("Copied {} characters of text.", text.chars().count()),
        Ok(_) => "Could not copy to the clipboard.".to_string(),
        Err(message) => message.clone(),
    }
}

/// OCR overlay mode: recognise `image` (blocking; call from a worker thread),
/// copy the text and report with a toast.
pub fn copy_text_of(app: &AppHandle, image: &RgbaImage) {
    let engine = Arc::clone(&app.state::<Ocr>().0);
    let result = recognize(engine.as_ref(), image);
    let mut copied = false;
    if let Ok(text) = &result
        && !text.trim().is_empty()
    {
        match app.clipboard().write_text(text.clone()) {
            Ok(()) => copied = true,
            Err(e) => tracing::warn!(error = %e, "clipboard write failed"),
        }
    }
    flow::toast(app, &result_toast(&result, copied));
}

#[tauri::command]
pub async fn ocr_status(app: AppHandle) -> Result<OcrStatus, String> {
    let engine = Arc::clone(&app.state::<Ocr>().0);
    // The Linux check starts `tesseract --version`; keep it off the IPC thread.
    work::blocking(move || Ok(OcrStatus::from(engine.availability()))).await
}

/// A box in image pixels from or for the editor (fractions allowed).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Recognise text in the calling editor's capture (`area` in image pixels, or the
/// whole image) and store it in the history item for search.
#[tauri::command]
pub async fn ocr_recognize(
    window: WebviewWindow,
    app: AppHandle,
    area: Option<Area>,
) -> Result<String, String> {
    let id = editor::doc_id_of(window.label()).ok_or("Not an editor window.")?;
    let docs = app.state::<Docs>();
    let image = docs.image(id).ok_or("This capture is no longer open.")?;
    let engine = Arc::clone(&app.state::<Ocr>().0);
    let text = work::blocking(move || {
        let rect = match area {
            None => None,
            Some(a) => Some(
                ocr::pixel_area(a.x, a.y, a.width, a.height, image.width(), image.height())
                    .ok_or("The selected area is outside the image.")?,
            ),
        };
        let part = ocr::crop_area(&image, rect).map_err(|e| user_message(&e))?;
        recognize(engine.as_ref(), &part)
    })
    .await?;
    store_text(&app, id, &text)?;
    Ok(text)
}

/// The text boxes of `lines` (recognised in `area` of the image) in image pixels.
pub fn boxes_in_image(lines: &[RecognizedLine], area: Rect) -> Vec<Area> {
    ocr::text_boxes(lines)
        .into_iter()
        .map(|b| b.offset(f64::from(area.x), f64::from(area.y)))
        .filter(|b| b.width > 0.0 && b.height > 0.0)
        .map(|b| Area {
            x: b.x,
            y: b.y,
            width: b.width,
            height: b.height,
        })
        .collect()
}

/// Where the text is in `area` of the calling editor's capture (image pixels):
/// word boxes, or line boxes where the engine gives no words. For "Erase text";
/// the text itself is not returned, stored or logged.
#[tauri::command]
pub async fn ocr_boxes(
    window: WebviewWindow,
    app: AppHandle,
    area: Area,
) -> Result<Vec<Area>, String> {
    let id = editor::doc_id_of(window.label()).ok_or("Not an editor window.")?;
    let image = app
        .state::<Docs>()
        .image(id)
        .ok_or("This capture is no longer open.")?;
    let engine = Arc::clone(&app.state::<Ocr>().0);
    work::blocking(move || {
        let rect = ocr::pixel_area(
            area.x,
            area.y,
            area.width,
            area.height,
            image.width(),
            image.height(),
        )
        .ok_or("The selected area is outside the image.")?;
        let part = ocr::crop_area(&image, Some(rect)).map_err(|e| user_message(&e))?;
        let started = Instant::now();
        match engine.recognize_lines(&part) {
            Ok(lines) => {
                let boxes = boxes_in_image(&lines, rect);
                tracing::info!(
                    width = part.width(),
                    height = part.height(),
                    ms = started.elapsed().as_millis() as u64,
                    boxes = boxes.len(),
                    "text boxes found"
                );
                Ok(boxes)
            }
            Err(e) => {
                tracing::warn!(error = %e, "text box recognition failed");
                Err(user_message(&e))
            }
        }
    })
    .await
}

/// Recognise text in a flattened PNG from the calling editor (a capture with
/// captures added to it) and store it in the history item for search.
#[tauri::command]
pub async fn ocr_recognize_png(
    window: WebviewWindow,
    app: AppHandle,
    request: Request<'_>,
) -> Result<String, String> {
    let id = editor::doc_id_of(window.label()).ok_or("Not an editor window.")?;
    let png = png_body(&request)?;
    let engine = Arc::clone(&app.state::<Ocr>().0);
    let text = work::blocking(move || {
        let image = output_files::decode_png(&png).map_err(|e| {
            tracing::warn!(error = %e, "editor image could not be decoded");
            "The image could not be prepared.".to_string()
        })?;
        recognize(engine.as_ref(), &image)
    })
    .await?;
    store_text(&app, id, &text)?;
    Ok(text)
}

/// Store recognised text in doc `id`'s history item (after recognising, so an
/// entry still being written has had time to settle).
fn store_text(app: &AppHandle, id: u64, text: &str) -> Result<(), String> {
    let history_id = app
        .state::<Docs>()
        .history_id(id, HISTORY_WAIT)
        .ok_or("This capture is no longer open.")?;
    if editor::store_in_history(app, history_id, |store, hid| store.set_ocr_text(hid, text)).is_ok()
        && history_id.is_some()
    {
        let _ = app.emit("history:changed", ());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_from_availability() {
        assert_eq!(
            OcrStatus::from(Availability::Ready),
            OcrStatus {
                available: true,
                message: None
            }
        );
        let missing = OcrStatus::from(Availability::Missing("install tesseract"));
        assert!(!missing.available);
        assert_eq!(missing.message.as_deref(), Some("install tesseract"));
        assert_eq!(
            serde_json::to_string(&missing).unwrap(),
            r#"{"available":false,"message":"install tesseract"}"#
        );
    }

    #[test]
    fn messages_never_contain_text() {
        assert_eq!(
            user_message(&snapjaw_core::Error::OcrUnavailable("Install it.")),
            "Install it."
        );
        assert_eq!(
            user_message(&snapjaw_core::Error::Ocr("HRESULT 0x80004005".into())),
            "Text recognition failed."
        );
        let secret = Ok("Invoice 4471".to_string());
        let toast = result_toast(&secret, true);
        assert_eq!(toast, "Copied 12 characters of text.");
        assert!(!toast.contains("Invoice"));
        assert_eq!(
            result_toast(&Ok("  \n".into()), false),
            "No text found in that area."
        );
        assert_eq!(
            result_toast(&secret, false),
            "Could not copy to the clipboard."
        );
        assert_eq!(
            result_toast(&Err("Install it.".into()), false),
            "Install it."
        );
    }

    #[test]
    fn boxes_move_from_the_area_into_the_image() {
        use snapjaw_core::ocr::PixelBox;
        let b = |x, y, width, height| PixelBox {
            x,
            y,
            width,
            height,
        };
        let lines = vec![
            RecognizedLine {
                bounds: b(0.0, 0.0, 50.0, 10.0),
                words: vec![b(1.0, 2.0, 20.0, 8.0), b(30.0, 2.0, 0.0, 8.0)],
                text: "secret".into(),
            },
            RecognizedLine {
                bounds: b(0.5, 20.0, 40.0, 10.0),
                words: Vec::new(),
                text: "x".into(),
            },
        ];
        let boxes = boxes_in_image(&lines, Rect::new(100, 200, 60, 40));
        assert_eq!(
            boxes,
            vec![
                Area {
                    x: 101.0,
                    y: 202.0,
                    width: 20.0,
                    height: 8.0
                },
                Area {
                    x: 100.5,
                    y: 220.0,
                    width: 40.0,
                    height: 10.0
                }
            ]
        );
        assert_eq!(
            serde_json::to_string(&boxes[0]).unwrap(),
            r#"{"x":101.0,"y":202.0,"width":20.0,"height":8.0}"#
        );
    }

    #[test]
    fn area_json_from_the_editor() {
        let a: Area = serde_json::from_str(r#"{"x":1.5,"y":2,"width":30.25,"height":4}"#).unwrap();
        assert_eq!(
            a,
            Area {
                x: 1.5,
                y: 2.0,
                width: 30.25,
                height: 4.0
            }
        );
    }
}
