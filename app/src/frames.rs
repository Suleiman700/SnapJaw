//! `snapjaw://localhost/frame/<session>/<monitor>`: the frozen frame as raw RGBA.
//! The overlay already knows the size from `OverlayInit`.

use crate::session::parse_frame_path;
use crate::state::{AppState, lock};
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
    let body = parse_frame_path(path).and_then(|(session_id, monitor_id)| {
        let state = app.state::<AppState>();
        let guard = lock(&state.session);
        let session = guard.as_ref().filter(|s| s.id == session_id)?;
        let frame = session
            .frames
            .frames
            .iter()
            .find(|f| f.monitor_id == monitor_id)?;
        Some(frame.image.as_raw().clone())
    });
    let builder = Response::builder()
        // The overlay page's origin differs from this scheme's.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CACHE_CONTROL, "no-store");
    let built = match body {
        Some(bytes) => builder
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .body(bytes),
        None => builder.status(StatusCode::NOT_FOUND).body(Vec::new()),
    };
    built.unwrap_or_else(|_| Response::new(Vec::new()))
}
