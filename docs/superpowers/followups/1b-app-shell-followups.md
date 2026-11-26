# SnapJaw 1b (app shell): follow-ups

## Owner runs (macOS, 2026-11-26)

- **Working:** region, all-screens and active-screen capture; clipboard copy, file save and history insert all work in a signed `SnapJaw.app`.
- **Grab time:** 415–556 ms in the debug app (target: under 150 ms). Re-measure in a release build, then consider ScreenCaptureKit.
- **Save folder:** the folder picker now remembers its choice (owner decision; commit cc2142c).
- **Signing:**
  - Test builds must be signed with a stable identity or macOS forgets Screen Recording permission.
  - Use `scripts/create-dev-cert.sh` (once), then `scripts/dev-bundle.sh --open`.
  - Unbundled `pnpm tauri dev` is not listed in Screen Recording settings.
- **Windows 125/150 % check:** pending; the owner runs it when at a Windows PC.

## For plan 1c
- Register the editor and preview windows in `AfterCaptureHandlers` (app/src/state.rs); `dispatch::route` then stops falling back to Instant.
- Settings window: hotkey rows from `hotkey_status`, conflicts from `snapjaw_core::hotkeys::find_conflicts`, save via `save_settings`.
- History location change: "Move existing history" / "Start fresh here" flow (1b only reopens the store at the new location).
- Tray: add "Open History…" and "Settings…" once those windows exist; register `OpenHistory`/`OpenLast` hotkeys (`registration::implemented`).

## Known limitations
- **Mixed-DPI drags:** a drag that leaves its starting monitor converts the pointer with that monitor's scale. On Windows with mixed DPI the far end can be off.
- **Multi-capture:** an area can only be removed (click) on the monitor where it was drawn.
- **Windows help text:** `snapjaw --help` prints nothing in Windows release builds (the GUI subsystem has no console).
- **Overlay frames:** copied once per monitor per capture (raw RGBA over `snapjaw://`). Revisit if the 150 ms target is missed.

## Resolved in 1c (2026-11-26)
- Editor and preview registered in `AfterCaptureHandlers`; "Open editor" and "Copy + preview" no longer fall back to Instant.
- Settings window: hotkey rows from `hotkey_status`, live conflicts from `find_conflicts`, saving via `save_settings`.
- History location: "Move existing history" (copy, verify, remove) / "Start fresh here".
- First run: the native dialogs are replaced by a welcome window (folder, permissions, hotkeys).
- Deferred: the History window and its tray items / `OpenHistory` hotkey (hidden behind `HISTORY_WINDOW_READY`; see 1c-ui-followups.md). `OpenLast` and "Settings…" are available.
