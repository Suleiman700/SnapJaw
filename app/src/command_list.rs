/// Every IPC command SnapJaw registers. `build.rs` turns each into an
/// `allow-<name>` permission (Tauri app ACL); capability files grant them per
/// window. Keep in sync with `generate_handler!` in `lib.rs` (`acl_tests`).
pub const COMMANDS: &[&str] = &[
    "overlay_init",
    "overlay_ready",
    "overlay_finish",
    "overlay_cancel",
    "get_settings",
    "save_settings",
    "hotkey_status",
    "editor_init",
    "editor_set_notes",
    "editor_close",
    "editor_save",
    "editor_save_as",
    "editor_reveal",
    "editor_delete",
    "copy_png",
    "copy_text",
    "ocr_status",
    "ocr_recognize",
    "preview_init",
    "preview_open",
    "preview_dismiss",
];
