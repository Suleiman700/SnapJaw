include!("src/command_list.rs");

fn main() {
    // Each app command gets an `allow-<name>` permission; windows may only call
    // the commands their capability file grants.
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
