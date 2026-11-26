//! OCR commands. Phase 2 (spec §8) implements them with the platform engines;
//! until then the editor shows its OCR panel in a "later version" state.

use serde::Serialize;
use snapjaw_core::geometry::Rect;
use tauri::WebviewWindow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrStatus {
    pub available: bool,
}

#[tauri::command]
pub fn ocr_status() -> OcrStatus {
    OcrStatus { available: false }
}

/// Recognise text in the calling editor's capture (`area` in image pixels, or the
/// whole image).
#[tauri::command]
pub fn ocr_recognize(window: WebviewWindow, area: Option<Rect>) -> Result<String, String> {
    let _ = (window, area);
    Err("Text recognition arrives in a later version.".into())
}
