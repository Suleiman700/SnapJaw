# SnapJaw

Free, open-source screenshot tool for macOS, Windows and Linux.

Status: early development. See `docs/superpowers/specs/2026-11-26-snapjaw-design.md`.

## Develop

    cargo test --workspace
    cargo run -p snapjaw-core --example grab -- /tmp/desktop.png

On macOS the example needs Screen Recording permission for your terminal.
