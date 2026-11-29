//! SnapJaw desktop shell (Tauri 2) on top of `snapjaw-core`.

#[cfg(test)]
mod acl_tests;
pub mod actions;
pub mod cli;
pub mod clip;
pub mod command_list;
pub mod commands;
pub mod coords;
pub mod deliver;
pub mod dispatch;
pub mod docs;
pub mod editor;
pub mod flow;
pub mod frames;
pub mod history_view;
pub mod logging;
pub mod media;
pub mod ocr;
pub mod output_files;
pub mod overlay;
pub mod paths;
pub mod pause_media;
pub mod permissions;
pub mod pin;
pub mod preview;
pub mod registration;
pub mod reveal;
pub mod scrolling;
pub mod session;
pub mod settings_view;
pub mod shortcuts;
pub mod startup;
pub mod state;
pub mod tray;
pub mod welcome;
pub mod windows;
pub mod work;

use crate::cli::Cli;
use crate::paths::AppPaths;
use crate::state::AppState;
use snapjaw_core::settings::SettingsStore;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let initial = match cli::parse(&args) {
        Cli::Print(text) => {
            println!("{text}");
            return;
        }
        Cli::Fail(message) => {
            eprintln!("snapjaw: {message}\n\n{}", cli::USAGE);
            std::process::exit(2);
        }
        other => other,
    };

    tauri::Builder::default()
        // Must be first: a second launch forwards its arguments here and exits.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            match cli::parse(argv.get(1..).unwrap_or_default()) {
                Cli::Capture(action) => actions::run(app, action),
                // A second plain launch opens Settings (reachable without the tray icon).
                Cli::Start => settings_view::open_window(app),
                Cli::Print(_) | Cli::Fail(_) => {}
            }
        }))
        .plugin(shortcuts::plugin())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .register_asynchronous_uri_scheme_protocol(session::FRAME_SCHEME, frames::handle)
        .invoke_handler(tauri::generate_handler![
            commands::overlay_init,
            commands::overlay_ready,
            commands::overlay_finish,
            commands::overlay_cancel,
            commands::overlay_pick_color,
            commands::get_settings,
            commands::save_settings,
            commands::hotkey_status,
            editor::editor_init,
            editor::editor_set_notes,
            editor::editor_close,
            editor::editor_save,
            editor::editor_save_as,
            editor::editor_reveal,
            editor::editor_delete,
            editor::editor_keep,
            editor::editor_add_capture,
            preview::preview_init,
            preview::preview_open,
            preview::preview_dismiss,
            history_view::history_list,
            history_view::history_stats,
            history_view::history_set_starred,
            history_view::history_delete,
            history_view::history_clear,
            history_view::history_open,
            history_view::history_copy,
            history_view::history_annotations,
            settings_view::pick_folder,
            settings_view::filename_preview,
            settings_view::hotkey_check,
            settings_view::accelerator_check,
            settings_view::default_hotkeys,
            settings_view::hotkeys_suspend,
            settings_view::history_location,
            settings_view::inspect_history_folder,
            settings_view::change_history_location,
            settings_view::open_log_folder,
            settings_view::permissions_status,
            settings_view::open_permission_settings,
            settings_view::open_history,
            welcome::welcome_finish,
            welcome::open_settings,
            clip::copy_png,
            clip::copy_text,
            ocr::ocr_status,
            ocr::ocr_recognize,
            ocr::ocr_recognize_png,
            ocr::ocr_boxes,
            pin::pin_init,
            pin::pin_zoom,
            pin::pin_edit,
            pin::pin_close,
            pin::editor_pin,
            scrolling::scroll_progress,
            scrolling::scroll_stop,
            scrolling::scroll_cancel,
        ])
        .setup(move |app| {
            setup(app.handle(), initial)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the SnapJaw app")
        .run(|_app, event| {
            // SnapJaw lives in the tray: closing the last window must not quit.
            if let tauri::RunEvent::ExitRequested {
                api, code: None, ..
            } = event
            {
                api.prevent_exit();
            }
        });
}

fn setup(app: &tauri::AppHandle, initial: Cli) -> Result<(), Box<dyn std::error::Error>> {
    let resolver = app.path();
    let paths = AppPaths::from_dirs(
        &resolver.app_config_dir()?,
        &resolver.app_data_dir()?,
        &resolver.app_log_dir()?,
    );
    if let Err(e) = logging::init(&paths.log_dir) {
        eprintln!("SnapJaw: file logging is off: {e}");
    }
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "SnapJaw starting");
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory)?;

    let first_run = !paths.settings_file.exists();
    let store = SettingsStore::new(paths.settings_file.clone());
    let (settings, mut notices) = startup::load_settings(&store);
    let (history, history_notice) = startup::open_history(&paths, &settings);
    notices.extend(history_notice);
    let mut state = AppState::new(paths, store, settings.clone(), history);
    // Plan 1c: these windows take over after a capture (see dispatch::route).
    state.handlers.editor = Some(Box::new(editor::open_delivered));
    state.handlers.preview = Some(Box::new(preview::show_delivered));
    state.handlers.pin = Some(Box::new(pin::open_delivered));
    app.manage(state);
    app.manage(docs::Docs::default());
    app.manage(preview::Preview::default());
    app.manage(ocr::Ocr::default());
    app.manage(pin::Pins::default());
    app.manage(pause_media::MediaPause::default());
    app.manage(scrolling::ScrollControl::default());

    shortcuts::apply(app, &settings);
    startup::apply_autostart(app, settings.general.launch_at_login);
    if settings.general.show_tray_icon {
        tray::create(app)?;
    }
    let monitors = app.available_monitors().map_or(1, |m| m.len()).max(1);
    overlay::ensure(app, monitors)?;

    // Dialogs block, so they run off the main thread.
    let app = app.clone();
    std::thread::spawn(move || {
        for text in notices {
            flow::toast(&app, text);
        }
        if first_run {
            startup::first_run(&app);
        }
        if let Cli::Capture(action) = initial {
            flow::trigger(&app, action);
        }
    });
    Ok(())
}
