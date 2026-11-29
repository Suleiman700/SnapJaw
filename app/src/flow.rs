//! The capture flow: trigger → (delay) → freeze → overlay or direct → compose →
//! deliver. Runs on worker threads; the overlay talks back through `commands`.

use crate::coords::{self, Units};
use crate::deliver::{self, Captured};
use crate::dispatch::{self, Outcome, SaveOutcome};
use crate::docs::Docs;
use crate::ocr;
use crate::overlay;
use crate::pause_media;
use crate::permissions;
use crate::registration;
use crate::scrolling;
use crate::session::{self, Composed, OverlayMode, Selection, Session};
use crate::state::{AppState, Delivered, lock};
use chrono::{DateTime, Local};
use snapjaw_core::capture::{ScreenSource, XcapSource, frontmost_app, pickable_windows};
use snapjaw_core::color::Rgb;
use snapjaw_core::compose::OutputResolution;
use snapjaw_core::filename::random_digits;
use snapjaw_core::hotkeys::HotkeyAction;
use snapjaw_core::settings::Settings;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;

/// With freeze off, wait for the hidden overlays to leave the screen before grabbing.
const FREEZE_OFF_SETTLE: Duration = Duration::from_millis(120);
/// An overlay that has not drawn its frame by then is treated as failed.
const OVERLAY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum FlowError {
    #[error(transparent)]
    Core(#[from] snapjaw_core::Error),
    #[error("window error: {0}")]
    Tauri(#[from] tauri::Error),
    /// Scrolling capture could not start; the text carries no paths or names.
    #[error("{0}")]
    Scrolling(&'static str),
    /// Synthetic scrolling (`enigo`) failed.
    #[error("scrolling failed: {0}")]
    Input(String),
}

/// Start a capture for `action` (hotkey, tray or CLI). Ignored while another
/// capture is running.
pub fn trigger(app: &AppHandle, action: HotkeyAction) {
    if !action.is_capture() || !registration::implemented(action) {
        tracing::info!(?action, "action is not available in this build");
        return;
    }
    let state = app.state::<AppState>();
    if state.busy.swap(true, Ordering::SeqCst) {
        tracing::info!("capture already in progress; trigger ignored");
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = start(&app, action) {
            fail(&app, &e);
        }
    });
}

fn start(app: &AppHandle, action: HotkeyAction) -> Result<(), FlowError> {
    let triggered = Instant::now();
    let state = app.state::<AppState>();
    let settings = state.settings();
    if !permissions::ensure_screen_capture(app) {
        end(app);
        abandon_insert(app);
        return Ok(());
    }
    if action == HotkeyAction::ScrollingCapture && !permissions::ensure_scrolling(app) {
        end(app);
        abandon_insert(app);
        return Ok(());
    }
    let delay = settings.binding(action).map_or(0, |b| b.delay_secs);
    if delay > 0 {
        std::thread::sleep(Duration::from_secs(u64::from(delay)));
    }

    let ready_ms = triggered.elapsed().as_millis() as u64;
    // Window list once per capture (it is slow), before any overlay is visible; it
    // runs alongside the pixel grab instead of before it.
    let own = Some(std::process::id());
    let at = Local::now();
    let started = Instant::now();
    let (listed, grabbed) = std::thread::scope(|scope| {
        let list = scope.spawn(|| {
            let t = Instant::now();
            let list = XcapSource.list_windows();
            (list, t.elapsed())
        });
        let frames = XcapSource.grab_all();
        let listed = list.join().unwrap_or_else(|_| {
            (
                Err(snapjaw_core::Error::Capture(
                    "window list thread panicked".into(),
                )),
                Duration::ZERO,
            )
        });
        (listed, frames)
    });
    let (list, list_time) = listed;
    let windows = match list {
        Ok(list) => pickable_windows(list, own),
        Err(e) => {
            tracing::warn!(error = %e, "window list unavailable");
            Vec::new()
        }
    };
    let front = frontmost_app(&windows, own).map(str::to_string);
    let frames = grabbed?;
    let pixels: u64 = frames
        .frames
        .iter()
        .map(|f| u64::from(f.image.width()) * u64::from(f.image.height()))
        .sum();
    tracing::info!(
        ms = started.elapsed().as_millis() as u64,
        window_list_ms = list_time.as_millis() as u64,
        before_grab_ms = ready_ms,
        monitors = frames.frames.len(),
        megapixels = pixels / 1_000_000,
        "screens grabbed"
    );
    let focus_monitor = session::monitor_under(&frames, cursor_desktop(app));

    let overlay_mode = match action {
        HotkeyAction::CaptureAllScreens => {
            return direct(
                app,
                &settings,
                action,
                &frames,
                front,
                Selection::AllScreens,
                at,
            );
        }
        HotkeyAction::CaptureScreen if !settings.capture.screen_confirm => {
            let monitor_id = focus_monitor
                .or_else(|| frames.frames.first().map(|f| f.monitor_id))
                .ok_or(snapjaw_core::Error::OutsideScreens)?;
            return direct(
                app,
                &settings,
                action,
                &frames,
                front,
                Selection::Screen { monitor_id },
                at,
            );
        }
        HotkeyAction::CaptureScreen => OverlayMode::Screen,
        HotkeyAction::CaptureWindow => OverlayMode::Window,
        HotkeyAction::Ocr => OverlayMode::Ocr,
        HotkeyAction::ColorPicker => OverlayMode::ColorPicker,
        HotkeyAction::Ruler => OverlayMode::Ruler,
        _ => OverlayMode::Region,
    };
    let session = Session {
        id: state.next_session.fetch_add(1, Ordering::SeqCst),
        action,
        overlay: overlay_mode,
        frozen: settings.effective_freeze(action),
        frames,
        windows,
        frontmost_app: front,
        started_at: at,
        focus_monitor,
        shown: false,
        triggered,
    };
    // Resumed by `end` (spec §2 "Also pause media").
    pause_media::pause(app, &settings);
    show_overlays(app, session)
}

fn show_overlays(app: &AppHandle, session: Session) -> Result<(), FlowError> {
    let t = Instant::now();
    let units = Units::current();
    let count = session.frames.frames.len();
    overlay::ensure(app, count)?;
    for (i, frame) in session.frames.frames.iter().enumerate() {
        if let Some(window) = app.get_webview_window(&overlay::label(i)) {
            overlay::place(&window, frame.bounds, units)?;
        }
    }
    tracing::info!(
        ms = t.elapsed().as_millis() as u64,
        since_trigger_ms = session.triggered.elapsed().as_millis() as u64,
        "overlays placed"
    );
    let id = session.id;
    *lock(&app.state::<AppState>().session) = Some(session);
    for i in 0..count {
        // Each overlay pulls its `OverlayInit`, draws, then calls `overlay_ready`.
        app.emit_to(overlay::label(i).as_str(), "overlay:start", ())?;
    }
    // Never leave SnapJaw stuck "busy" behind an overlay that failed to load.
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(OVERLAY_TIMEOUT);
        let stuck = lock(&app.state::<AppState>().session)
            .as_ref()
            .is_some_and(|s| s.id == id && !s.shown);
        if stuck {
            tracing::warn!("overlay did not open in time; capture cancelled");
            cancel(&app);
            toast(&app, "The capture overlay did not open. Please try again.");
        }
    });
    Ok(())
}

/// Modes that need no overlay (all screens, active screen without confirmation).
fn direct(
    app: &AppHandle,
    settings: &Settings,
    action: HotkeyAction,
    frames: &snapjaw_core::frames::FrozenFrames,
    front: Option<String>,
    selection: Selection,
    at: DateTime<Local>,
) -> Result<(), FlowError> {
    let composed = session::compose(
        frames,
        &[],
        front.as_deref(),
        &selection,
        &settings.capture,
        settings.output.resolution,
    );
    end(app);
    deliver_capture(app, settings, action, composed?, at)
}

/// The open session if it is `session_id` (a stale overlay message does nothing).
fn take_session(app: &AppHandle, session_id: u64) -> Option<Session> {
    let state = app.state::<AppState>();
    let mut guard = lock(&state.session);
    match guard.take() {
        Some(s) if s.id == session_id => Some(s),
        other => {
            *guard = other;
            None
        }
    }
}

/// Overlay finished with `selection` for session `session_id`.
pub fn finish(app: &AppHandle, session_id: u64, selection: Selection) {
    let state = app.state::<AppState>();
    let Some(session) = take_session(app, session_id) else {
        return;
    };
    overlay::hide_all(app);
    let settings = state.settings();
    let Session {
        action,
        frozen,
        frames,
        windows,
        frontmost_app,
        started_at,
        triggered,
        ..
    } = session;
    tracing::info!(
        since_trigger_ms = triggered.elapsed().as_millis() as u64,
        "selection made"
    );
    if action == HotkeyAction::ScrollingCapture {
        // Scrolling capture grabs the live area itself, many times.
        let monitors: Vec<_> = frames.frames.iter().map(|f| f.bounds).collect();
        let result =
            scrolling::Job::new(&selection, &monitors, settings, frontmost_app, started_at)
                .and_then(|job| scrolling::run(app, job));
        if let Err(e) = result {
            fail(app, &e);
        }
        return;
    }
    let result = (|| {
        let frames = if frozen {
            frames
        } else {
            std::thread::sleep(FREEZE_OFF_SETTLE);
            XcapSource.grab_all()?
        };
        if action == HotkeyAction::Ocr {
            // OCR mode: the text goes to the clipboard; nothing is saved or stored.
            let area = session::compose(
                &frames,
                &[],
                None,
                &selection,
                &settings.capture,
                OutputResolution::Native,
            )?;
            end(app);
            ocr::copy_text_of(app, &area.image);
            return Ok(());
        }
        let t = Instant::now();
        let composed = session::compose(
            &frames,
            &windows,
            frontmost_app.as_deref(),
            &selection,
            &settings.capture,
            settings.output.resolution,
        )?;
        tracing::info!(
            ms = t.elapsed().as_millis() as u64,
            width = composed.image.width(),
            height = composed.image.height(),
            "selection composed"
        );
        drop(frames);
        end(app);
        let t = Instant::now();
        let delivered = deliver_capture(app, &settings, action, composed, started_at);
        tracing::info!(
            ms = t.elapsed().as_millis() as u64,
            since_trigger_ms = triggered.elapsed().as_millis() as u64,
            "delivery finished"
        );
        delivered
    })();
    if let Err(e) = result {
        fail(app, &e);
    }
}

/// Colour-picker click in session `session_id`: copy the colour (the default
/// format, or the other one with `alternate`) and close the overlay.
pub fn pick_color(app: &AppHandle, session_id: u64, color: Rgb, alternate: bool) {
    if take_session(app, session_id).is_none() {
        return;
    }
    overlay::hide_all(app);
    end(app);
    let format = app.state::<AppState>().settings().capture.color_format;
    let format = if alternate { format.other() } else { format };
    let text = color.format(format);
    // Picked colours are not private (see Global Constraints).
    tracing::info!(color = %text, "colour picked");
    match app.clipboard().write_text(text.clone()) {
        Ok(()) => toast(app, &format!("Copied {text}")),
        Err(e) => {
            tracing::warn!(error = %e, "clipboard write failed");
            toast(app, "Could not copy to the clipboard.");
        }
    }
}

/// Esc in the overlay, or the overlay failed.
pub fn cancel(app: &AppHandle) {
    lock(&app.state::<AppState>().session).take();
    overlay::hide_all(app);
    end(app);
    abandon_insert(app);
}

/// Wait for the hidden editor to leave the screen before the screens are grabbed.
const EDITOR_HIDE_SETTLE: Duration = Duration::from_millis(200);

/// "Add capture" from editor doc `doc_id`: a normal capture of `action` whose
/// result goes into that doc. The caller hides the editor; it comes back with
/// the capture, or unchanged when the capture is cancelled or fails.
pub fn trigger_insert(
    app: &AppHandle,
    action: HotkeyAction,
    doc_id: u64,
) -> Result<(), &'static str> {
    if !insertable(action) || !registration::implemented(action) {
        return Err("That kind of capture cannot be added.");
    }
    let state = app.state::<AppState>();
    if state.busy.swap(true, Ordering::SeqCst) {
        return Err("Another capture is in progress.");
    }
    *lock(&state.insert_into) = Some(doc_id);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(EDITOR_HIDE_SETTLE);
        if let Err(e) = start(&app, action) {
            fail(&app, &e);
        }
    });
    Ok(())
}

/// Captures that "Add capture" can run: the ones that produce an image in one go.
pub fn insertable(action: HotkeyAction) -> bool {
    matches!(
        action,
        HotkeyAction::CaptureRegion
            | HotkeyAction::CaptureWindow
            | HotkeyAction::CaptureScreen
            | HotkeyAction::CaptureAllScreens
    )
}

/// The capture ended without an image: bring back the editor that asked for it.
fn abandon_insert(app: &AppHandle) {
    let doc_id = lock(&app.state::<AppState>().insert_into).take();
    if let Some(doc_id) = doc_id {
        crate::editor::reveal(app, doc_id);
    }
}

pub(crate) fn end(app: &AppHandle) {
    app.state::<AppState>().busy.store(false, Ordering::SeqCst);
    pause_media::resume(app);
}

fn fail(app: &AppHandle, e: &FlowError) {
    tracing::warn!(error = %e, "capture failed");
    lock(&app.state::<AppState>().session).take();
    overlay::hide_all(app);
    end(app);
    abandon_insert(app);
    toast(app, &format!("Capture failed: {e}"));
}

pub(crate) fn deliver_capture(
    app: &AppHandle,
    settings: &Settings,
    action: HotkeyAction,
    composed: Composed,
    at: DateTime<Local>,
) -> Result<(), FlowError> {
    let state = app.state::<AppState>();
    let route = dispatch::route(
        settings.effective_after_capture(action),
        state.handlers.capabilities(),
    );
    let steps = dispatch::steps(route, &settings.output, settings.history.enabled);
    let handler = state.handlers.get(route);
    let source = composed.source;
    let scale = composed.scale;
    // "Add capture" in an editor: the capture goes into that document only (no
    // copy, save, history entry or after-capture window).
    if let Some(doc_id) = lock(&state.insert_into).take() {
        crate::editor::add_part(app, doc_id, composed.image, scale);
        return Ok(());
    }
    let cap = Captured {
        image: Arc::new(composed.image),
        mode: composed.mode,
        app: composed.app,
        at,
    };
    let n = state.capture_count.fetch_add(1, Ordering::SeqCst) + 1;
    let stem = deliver::file_stem(
        &settings.output.filename_pattern,
        &cap,
        n,
        &random_digits(6),
    );
    let mut outcome = Outcome::default();

    if steps.copy {
        let t = Instant::now();
        let image =
            tauri::image::Image::new(cap.image.as_raw(), cap.image.width(), cap.image.height());
        match app.clipboard().write_image(&image) {
            Ok(()) => outcome.copied = true,
            Err(e) => {
                tracing::warn!(error = %e, "clipboard write failed");
                outcome.copy_failed = true;
            }
        }
        tracing::info!(ms = t.elapsed().as_millis() as u64, "clipboard written");
    }
    if steps.save {
        let folder = settings.output.save_folder.clone().or_else(|| {
            let picked = ask_folder(app);
            if let Some(dir) = &picked {
                remember_folder(app, dir);
            }
            picked
        });
        outcome.save = match folder {
            None => SaveOutcome::NoFolder,
            Some(dir) => {
                let t = Instant::now();
                let saved =
                    deliver::save_file(&dir, &stem, &cap.image, &settings.output.encode_options());
                tracing::info!(
                    ms = t.elapsed().as_millis() as u64,
                    "file encoded and written"
                );
                match saved {
                    Ok(_) => SaveOutcome::Saved,
                    Err(e) => {
                        tracing::warn!(error = %e, "saving the capture failed");
                        SaveOutcome::Failed
                    }
                }
            }
        };
    }
    // A window route opens its window first and writes history afterwards: the
    // PNG encode (100s of ms for a full screen) then overlaps the window loading.
    // The doc's history commands wait for the entry (`Docs::history_id`).
    let deferred = steps.history && handler.is_some();
    let mut history_id = None;
    if steps.history && !deferred {
        history_id = write_history(app, &cap, &stem, settings, &mut outcome);
    }
    let mut doc_id = None;
    if let Some(handler) = handler {
        let t = Instant::now();
        doc_id = handler(
            app,
            &Delivered {
                image: Arc::clone(&cap.image),
                history_id,
                history_pending: deferred,
                file_stem: stem.clone(),
                source,
                scale,
            },
        );
        tracing::info!(
            ms = t.elapsed().as_millis() as u64,
            route = ?route,
            "after-capture window opened"
        );
    }
    if deferred {
        history_id = write_history(app, &cap, &stem, settings, &mut outcome);
        if let Some(id) = doc_id
            && app.state::<Docs>().settle_history(id, history_id)
        {
            let _ = app.emit_to(
                crate::editor::label(id).as_str(),
                "editor:history",
                history_id,
            );
        }
    }
    tracing::info!(
        mode = cap.mode.as_str(),
        width = cap.image.width(),
        height = cap.image.height(),
        copied = outcome.copied,
        save = ?outcome.save,
        history = history_id.is_some(),
        "capture delivered"
    );
    let problem = outcome.copy_failed
        || outcome.history_failed
        || matches!(outcome.save, SaveOutcome::Failed | SaveOutcome::NoFolder);
    if (steps.toast || problem)
        && let Some(text) = dispatch::toast_text(&outcome)
    {
        toast(app, &text);
    }
    Ok(())
}

/// Encode and insert the history entry; `None` (and `history_failed`) on failure.
fn write_history(
    app: &AppHandle,
    cap: &Captured,
    stem: &str,
    settings: &Settings,
    outcome: &mut Outcome,
) -> Option<i64> {
    let t = Instant::now();
    let state = app.state::<AppState>();
    let mut guard = lock(&state.history);
    let added = guard
        .as_mut()
        .map(|store| deliver::add_to_history(store, cap, stem, settings.output.png_level));
    drop(guard);
    tracing::info!(
        ms = t.elapsed().as_millis() as u64,
        png_level = settings.output.png_level,
        "history entry encoded and written"
    );
    match added {
        Some(Ok(record)) => {
            let _ = app.emit("history:changed", ());
            Some(record.id)
        }
        Some(Err(e)) => {
            tracing::warn!(error = %e, "history insert failed");
            outcome.history_failed = true;
            None
        }
        None => {
            outcome.history_failed = true;
            None
        }
    }
}

/// No save folder chosen yet: ask once. The picked folder becomes the save folder
/// (owner decision 2026-11-26), so later captures save there without asking.
pub fn ask_folder(app: &AppHandle) -> Option<PathBuf> {
    app.dialog()
        .file()
        .set_title("Choose where SnapJaw saves screenshots")
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
}

/// Store a folder picked during a capture as the save folder and persist settings.
pub fn remember_folder(app: &AppHandle, dir: &std::path::Path) {
    let state = app.state::<AppState>();
    let mut settings = lock(&state.settings);
    settings.output.save_folder = Some(dir.to_path_buf());
    if let Err(e) = state.store.save(&settings) {
        tracing::warn!(error = %e, "settings could not be saved");
    }
}

pub fn toast(app: &AppHandle, text: &str) {
    if let Err(e) = app
        .notification()
        .builder()
        .title("SnapJaw")
        .body(text)
        .show()
    {
        tracing::warn!(error = %e, "notification failed");
    }
}

fn cursor_desktop(app: &AppHandle) -> Option<(i32, i32)> {
    let pos = app.cursor_position().ok()?;
    let primary_scale = app
        .primary_monitor()
        .ok()
        .flatten()
        .map_or(1.0, |m| m.scale_factor());
    Some(coords::cursor_to_desktop(
        pos.x,
        pos.y,
        Units::current(),
        primary_scale,
    ))
}
