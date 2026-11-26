//! Clipboard commands for the editor and history windows.

use crate::output_files;
use crate::work;
use image::RgbaImage;
use tauri::AppHandle;
use tauri::ipc::{InvokeBody, Request};
use tauri_plugin_clipboard_manager::ClipboardExt;

/// The raw body of a command invoked with a `Uint8Array` (PNG bytes).
pub fn png_body(request: &Request<'_>) -> Result<Vec<u8>, String> {
    match request.body() {
        InvokeBody::Raw(bytes) => Ok(bytes.clone()),
        InvokeBody::Json(_) => Err("Expected image data.".into()),
    }
}

pub fn write_image(app: &AppHandle, image: &RgbaImage) -> Result<(), String> {
    let img = tauri::image::Image::new(image.as_raw(), image.width(), image.height());
    app.clipboard().write_image(&img).map_err(|e| {
        tracing::warn!(error = %e, "clipboard write failed");
        "Could not copy to the clipboard.".to_string()
    })
}

/// Copy a PNG flattened by the editor (or the history window).
#[tauri::command]
pub async fn copy_png(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let png = png_body(&request)?;
    work::blocking(move || {
        let image = output_files::decode_png(&png)
            .map_err(|_| "The image could not be prepared.".to_string())?;
        write_image(&app, &image)
    })
    .await
}

#[tauri::command]
pub fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard().write_text(text).map_err(|e| {
        tracing::warn!(error = %e, "clipboard write failed");
        "Could not copy to the clipboard.".to_string()
    })
}
