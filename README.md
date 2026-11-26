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

CLI (forwards to the running app): `snapjaw capture region|window|screen|all-screens`.

## Test the app on macOS

    scripts/dev-bundle.sh --open

This builds a debug `SnapJaw.app`, signs it and opens it. Create a self-signed
"SnapJaw Local Dev" code-signing certificate once (Keychain Access → Certificate
Assistant → Create a Certificate, type Code Signing) so Screen Recording permission
survives rebuilds. Without it the build is signed ad-hoc and macOS asks again after
every rebuild.
