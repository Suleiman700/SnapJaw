# SnapJaw

Free, open-source screenshot tool for macOS, Windows and Linux.

Status: early development. See `docs/superpowers/specs/2026-11-26-snapjaw-design.md`.

## Develop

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
