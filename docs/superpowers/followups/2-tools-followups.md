# SnapJaw 2 (tools): follow-ups

## Owner runs
- macOS: OCR (overlay + editor), colour picker, ruler, pins, pause media — see plan 2 Tasks 5, 7, 8. Record results here.
- Windows: pending. Check OCR (needs a Windows language with the OCR feature), pause media (media sessions), pins at 125 %/150 % scaling, and that the Windows-only code compiles (`crates/snapjaw-core/src/ocr/winrt.rs`, `media/winrt.rs` were written without a Windows compiler).
- Linux: CI only. `tesseract` and `playerctl` are user-installed; without them the OCR panel and the pause-media toast explain what to install.

## Known limitations
- Windows OCR scales images above `OcrEngine::MaxImageDimension` (usually 2600 px) down, so very small text in very large captures can be missed.
- macOS "Also pause media" presses the play/pause key: there is no public API to know whether anything is playing, so with nothing playing it may start playback. Needs Accessibility permission.
- "Pin last capture" pins the original image (annotations are flattened only by the editor; open it in the editor and use Pin there for the annotated version).
- Pins are not restored after SnapJaw restarts. A pin's size uses the scale of the monitor it opened on; moving it to a monitor with another scale keeps its logical size.
- The ruler measures within one monitor's overlay; a drag cannot cross monitors.
- Editor OCR stores the recognised text (not later edits in the panel) in history; history search over it becomes visible once the History window ships.
- Tools have no default shortcuts (bind them in Settings → Hotkeys, or use the tray / CLI).

## Deferred
- History window Pin button (with the History window, see 1c-ui-followups.md).
- OCR language choice (all engines use the system/user languages; tesseract uses its default `eng`).
