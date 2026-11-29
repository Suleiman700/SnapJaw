<p align="center">
  <img src="app/icons/128x128@2x.png" width="128" height="128" alt="SnapJaw icon">
</p>

<h1 align="center">SnapJaw</h1>

<p align="center">Free, open-source screenshot tool: capture, annotate and share in seconds.</p>

<p align="center">
  <img src="docs/screenshots/editor.png" width="820" alt="The SnapJaw editor with an arrow, text, numbered steps, a highlighter and a pixelated area on a sample dashboard">
</p>

SnapJaw runs on macOS (Windows and Linux builds are in progress). Status: early development.

## Features

- **Capture modes**: region, window, active screen, all screens, multi-capture (drag
  several areas, Enter captures them as one image) and scrolling capture (SnapJaw
  scrolls a window for you and stitches one tall image).
- **Freeze screen** while you select, so menus and tooltips stay put.
- **Editor**: arrows (several heads), lines, rectangles, ellipses, pen, highlighter,
  text, numbered steps with a pointer, effects (blur, pixelate, erase, erase text),
  spotlight and crop.
- **Expandable canvas**: annotate outside the capture, add padding and a
  background, or **add another capture** to the same image.
- **OCR**: copy the text from any part of the screen or of a capture.
- **Colour picker** with a magnifier (HEX or RGB) and an on-screen **ruler**.
- **Pin** a capture as an always-on-top floating image.
- **Settings**: global hotkeys, PNG, JPG or WebP output, compression and quality,
  native or standard resolution, file names with placeholders (`{app}`, `{date}`,
  `{time}`, `{n}`, ...), and pause playing media while capturing.

| Settings | Colour picker |
| --- | --- |
| <img src="docs/screenshots/settings-hotkeys.png" alt="Settings window, Hotkeys tab"> | <img src="docs/screenshots/color-picker.png" alt="Colour picker magnifier over a sample dashboard"> |

<details>
<summary>More screenshots</summary>

<img src="docs/screenshots/settings-output.png" width="640" alt="Settings window, Output tab">

<img src="docs/screenshots/editor-dark.png" width="820" alt="The editor in the dark theme">

</details>

The screenshots are rendered from SnapJaw's own UI with a made-up sample image
(`docs/screenshots/harness/`); no real screen content.

## Install

### macOS

1. Download `SnapJaw_<version>_universal.dmg` from
   [Releases](../../releases) and drag SnapJaw to Applications.
2. SnapJaw is not notarized by Apple yet (it is signed ad hoc), so macOS blocks the
   first launch. Right-click (or Control-click) SnapJaw in Applications and choose
   **Open**, then **Open** again. Or run once in Terminal:

       xattr -dr com.apple.quarantine /Applications/SnapJaw.app

3. Grant **Screen Recording** when asked (System Settings → Privacy & Security →
   Screen & System Audio Recording). Scrolling capture and "pause media" also need
   **Accessibility** (same place).

## Build from source

Needs Rust ≥ 1.90, Node 22 and pnpm 11.

    pnpm install
    pnpm build              # the app crate embeds ui/dist, so build the UI first
    cargo test --workspace
    pnpm test
    pnpm tauri dev          # run the app with the Vite dev server

Smoke test of the capture library on a real desktop:

    cargo run --release -p snapjaw-core --example grab -- /tmp/desktop.png
    cargo run --release -p snapjaw-core --example grab -- compare /tmp/snapjaw-compare

On macOS these need Screen Recording permission for your terminal (or for SnapJaw).

CLI (forwards to the running app): `snapjaw capture region|window|screen|all-screens|scrolling`.

### Scrolling capture

Drag over the part of a window that scrolls (for example a web page). SnapJaw
scrolls it for you, stitches the frames into one tall image and stops at the end,
at 30 000 px, or when you press Stop or Esc. Keep the pointer still while it runs.

- macOS: needs Accessibility permission (System Settings → Privacy & Security →
  Accessibility) in addition to Screen Recording. SnapJaw asks the first time.
- Windows: no permission needed.
- Linux: works on X11. On Wayland, apps cannot scroll other windows, so SnapJaw
  shows a message instead; log in with an X11 (Xorg) session to use it.
- Bind a shortcut in Settings → Hotkeys (it has none by default), or use the tray
  menu or `snapjaw capture scrolling`.

## Test the app on macOS

    scripts/dev-bundle.sh --open

This builds a debug `SnapJaw.app`, signs it and opens it. Create a self-signed
"SnapJaw Local Dev" code-signing certificate once (Keychain Access → Certificate
Assistant → Create a Certificate, type Code Signing) so Screen Recording permission
survives rebuilds. Without it the build is signed ad-hoc and macOS asks again after
every rebuild.

    scripts/dev-bundle.sh --release --open

builds and opens an optimised release `SnapJaw.app` instead (same signing), which
is what to use when judging capture speed.

### Release build (DMG)

    pnpm build
    pnpm tauri build --bundles dmg                                  # this Mac's architecture
    pnpm tauri build --target universal-apple-darwin --bundles dmg  # needs both Rust targets

Pushing a `v*` tag runs `.github/workflows/release.yml`, which builds the universal
DMG and attaches it with a SHA-256 checksum to the GitHub Release.

### Screenshots

    pnpm build && docs/screenshots/harness/render.sh

renders the README screenshots in headless Chrome from the built UI, with the
Tauri calls mocked and a sample image drawn by code.

## License

[MIT](LICENSE)
