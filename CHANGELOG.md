# Changelog

## 0.1.0

First public build (macOS, universal DMG, signed ad hoc, not notarized).

### Capture
- Region, window, active screen and all screens capture, with an optional delay.
- Multi-capture: drag several areas and capture them as one image (keep positions,
  stack vertically or in a grid).
- Scrolling capture: SnapJaw scrolls a window and stitches one tall image.
- Freeze the screen while selecting; optionally pause playing media while capturing.
- After a capture: open the editor, copy and save at once, preview, or pin.

### Editor
- Arrows (plain, fat, double, none), lines, rectangles, ellipses, pen, highlighter,
  text and numbered steps with a pointer.
- Effects: blur, pixelate, erase (fill with the surrounding colour) and erase text.
- Spotlight and crop.
- Expandable canvas with padding and background, and "Add capture" to place
  another capture in the same image.
- Copy, save, save as, pin; OCR of the capture; colour picker; undo and redo.

### Tools
- OCR: copy the text from any part of the screen.
- Colour picker with magnifier (HEX or RGB) and an on-screen ruler.
- Pin captures as always-on-top floating images.

### Settings
- Global hotkeys per action, with per-hotkey delay, freeze and after-capture choice.
- Output as PNG, JPG or WebP with compression or quality, native or standard (1×)
  resolution, save folder and file names with placeholders.
- Light, dark or system theme; launch at login; tray icon.
