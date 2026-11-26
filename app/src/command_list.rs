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
];
