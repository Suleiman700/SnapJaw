# SnapJaw 1c (UI windows): follow-ups

## Deferred: History window
- The History window (plan 1c-ii Tasks 3-4: `ui/history.html`, `ui/src/history/*`, `app/capabilities/history.json`) is not built. Its commands in `app/src/history_view.rs` exist, but every entry point is hidden behind `HISTORY_WINDOW_READY = false` (`app/src/history_view.rs`, mirrored in `ui/src/settings/api.ts`): tray items, the History hotkey and the Settings buttons.
- To re-enable: build the page, add `'history'` to `pages` in `vite.config.ts`, add the `history` capability to `acl_tests::CAPABILITIES`, flip both flags to `true`, and mention `{history}` (Alt+Shift+H) in `welcome.hotkeys`.

## For phase 2
- OCR: implement `ocr_status` / `ocr_recognize` in `app/src/ocr.rs`; the editor's OCR panel switches on by itself when `available` is true. It passes the crop (or `null` for the whole image) as the area.
- Pin window: set `AfterCaptureHandlers.pin` (`app/src/lib.rs`), enable the Pin buttons (editor toolbar, and history cards once History ships), add `PinLast` to `registration::implemented`.
- Colour picker and ruler overlay modes; "Also pause media" (its Capture-tab checkbox stays disabled until then).
- Translations: add `ui/src/lib/i18n/*.<lang>.ts`, extend `SUPPORTED`, enable the Language select; move Rust-side texts (toasts, native dialogs, window titles, tray menu, error strings) into a table.
- Resolved in phase 2 (plan 2026-11-26-snapjaw-2-tools.md): OCR, pin window (editor button, PinLast, after-capture), colour picker, ruler, also pause media. The History window Pin button waits for the History window.

## Known limitations
- Closing the settings window with unsaved changes discards them without asking.
- Folder names travel to the UI as UTF-8 (lossy): a folder whose name is not valid Unicode cannot be picked in Settings.
- Recording a shortcut that macOS reserves for a menu (for example Cmd+Q) may trigger that menu instead.
- First run: skipping the save folder means the first capture that saves asks once, and the picked folder becomes the save folder.
- Limitations of the History window (thumbnails of edited captures, reload after changes) apply once it is built.
- The copy-with-preview thumbnail always appears on the primary monitor.
