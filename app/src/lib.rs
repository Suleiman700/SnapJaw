//! SnapJaw desktop shell (Tauri 2) on top of `snapjaw-core`.

pub mod cli;
pub mod coords;
pub mod deliver;
pub mod dispatch;
pub mod logging;
pub mod paths;
pub mod registration;
pub mod session;
pub mod startup;
pub mod state;

/// Starts the app. Plan 1b-ii fills in tray, hotkeys and the capture flow.
pub fn run() {
    tauri::Builder::default()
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
