//! The `snapjaw://` scheme: frozen frames, open docs and the captures added to
//! them as raw RGBA, doc thumbnails and history files as PNG (paths in
//! `media.rs`).

use crate::deliver::THUMB_SIDE;
use crate::docs::Docs;
use crate::media::{self, MediaPath, Part};
use crate::state::{AppState, lock};
use snapjaw_core::output::{EncodeOptions, encode, thumbnail};
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{AppHandle, Manager, UriSchemeContext, UriSchemeResponder, Wry};

pub fn handle(
    ctx: UriSchemeContext<'_, Wry>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = ctx.app_handle().clone();
    let path = request.uri().path().to_string();
    // Copying a 5K frame takes a few ms; keep it off the webview's thread.
    std::thread::spawn(move || responder.respond(response(&app, &path)));
}

fn response(app: &AppHandle, path: &str) -> Response<Vec<u8>> {
    let body = match media::parse(path) {
        Some(MediaPath::Frame { session, monitor }) => {
            let body = frame_rgba(app, session, monitor);
            tracing::info!(
                bytes = body.as_ref().map_or(0, Vec::len),
                "frozen frame sent to its overlay"
            );
            body.map(|b| (b, RAW))
        }
        Some(MediaPath::Doc {
            id,
            part: Part::Image,
        }) => {
            let docs = app.state::<Docs>();
            let since = docs.with(id, |d| d.created.elapsed().as_millis() as u64);
            let body = docs.image(id).map(|img| (img.as_raw().clone(), RAW));
            tracing::info!(
                ms_since_capture_delivered = since,
                bytes = body.as_ref().map_or(0, |b| b.0.len()),
                "capture image sent to its window"
            );
            body
        }
        Some(MediaPath::Doc {
            id,
            part: Part::Thumb,
        }) => app.state::<Docs>().image(id).and_then(|img| {
            let fast = EncodeOptions {
                png_level: 1,
                ..EncodeOptions::default()
            };
            encode(&thumbnail(&img, THUMB_SIDE), &fast)
                .ok()
                .map(|b| (b, PNG))
        }),
        Some(MediaPath::DocPart { id, key }) => app
            .state::<Docs>()
            .part(id, key)
            .map(|img| (img.as_raw().clone(), RAW)),
        Some(MediaPath::History { id, part }) => history_file(app, id, part).map(|b| (b, PNG)),
        None => None,
    };
    let builder = Response::builder()
        // The pages' origin differs from this scheme's.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CACHE_CONTROL, "no-store");
    let built = match body {
        Some((bytes, content_type)) => builder
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, content_type)
            .body(bytes),
        None => builder.status(StatusCode::NOT_FOUND).body(Vec::new()),
    };
    built.unwrap_or_else(|_| Response::new(Vec::new()))
}

const RAW: &str = "application/octet-stream";
const PNG: &str = "image/png";

fn frame_rgba(app: &AppHandle, session_id: u64, monitor_id: u32) -> Option<Vec<u8>> {
    let state = app.state::<AppState>();
    let guard = lock(&state.session);
    let session = guard.as_ref().filter(|s| s.id == session_id)?;
    let frame = session
        .frames
        .frames
        .iter()
        .find(|f| f.monitor_id == monitor_id)?;
    Some(frame.image.as_raw().clone())
}

/// The stored PNG of a history item. The lock is released before reading the file.
fn history_file(app: &AppHandle, id: i64, part: Part) -> Option<Vec<u8>> {
    let path = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        let record = guard.as_ref()?.get(id).ok()??;
        match part {
            Part::Image => record.image_path,
            Part::Thumb => record.thumb_path,
        }
    };
    std::fs::read(path).ok()
}
