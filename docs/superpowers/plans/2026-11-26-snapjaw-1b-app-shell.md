# SnapJaw 1b — App Shell (index)

> **For agentic workers:** this file only describes the split. Execute the two plans below in order with superpowers:subagent-driven-development (recommended) or superpowers:executing-plans.

Plan 1b is the Tauri 2 shell from spec §8 phase 1: tray, global hotkeys, single instance, settings and history wiring, the per-monitor freeze overlay with region / window / screen / all-screens selection and multi-capture, clipboard + file output, first-run save-folder prompt, CLI forwarding, a local rotating log and the macOS permission check. It also absorbs the 1a follow-ups marked "before 1b" and "fix in 1b". At 21 tasks it is split in two:

| Part | File | Tasks | Content |
|---|---|---|---|
| 1b-i | `2026-11-26-snapjaw-1b-i-app-shell-foundation.md` | 11 | Core fixes (macOS window list, parallel grab, seam-free crop + pixel-repeat upscale, `create_new` writer, stem cap, history and settings hardening, `HistorySettings.location`, hotkey conflict rules), toolchain bump, Vite/Svelte/vitest scaffold, Tauri crate scaffold, rotating log, paths, CLI parser, CI |
| 1b-ii | `2026-11-26-snapjaw-1b-ii-capture-overlay.md` | 10 | Hotkey registration plan, after-capture routing, save + history delivery, desktop units, capture session, app state and startup, the running shell (tray, hotkeys, single instance, flow, frame protocol, overlay windows, permission dialog), overlay logic and UI, Windows scaling check, follow-ups |

Both files carry the same Global Constraints. 1b-ii assumes every 1b-i task is done.

## Owner input needed before or during execution

- **Rust toolchain (blocks 1b-i Task 7):** Tauri 2.12 and its plugins require rustc ≥ 1.90. The `PATH` on the owner's Mac resolves Homebrew rustc 1.89; an unused rustup 1.99 toolchain sits in `~/.rustup`. The plan raises the workspace `rust-version` to 1.90 (the 1a follow-up asked for a 1.89 MSRV job; it becomes a 1.90 job). The owner chooses how to upgrade, e.g. `brew upgrade rust`.
- **CI helpers:** the workflow adds the GitHub-official `actions/setup-node@v4` and installs pnpm with `npm install -g pnpm@11`. No third-party actions.
- **OWNER RUN steps:** 1b-i Tasks 1, 2, 3 (grab example on the Mac); 1b-ii Task 7 (shell smoke test), Task 9 (overlay end-to-end on 3 monitors), Task 10 (Windows at 125 % and 150 %).

## Deliberately not in 1b

- **Separate `snapjaw-cli` crate (spec §3 tree):** not built. The app binary is the CLI (`snapjaw capture <mode>`); a second launch is forwarded to the running app by the approved single-instance plugin, so no extra IPC code or crate is needed. If the owner wants a separate small binary, it can wrap the same forwarding later.
- **Editor, copy + preview, pin routes:** plan 1c / phase 2. 1b routes them to Instant (copy/save/history + toast) through `dispatch::route`; 1c only sets `AfterCaptureHandlers.editor`/`.preview`.
- **Settings, history and permissions windows, "Move existing history / Start fresh", opening logs from Settings, red hotkey rows:** plan 1c. 1b provides `get_settings`, `save_settings`, `hotkey_status` and reopens history when its location changes.
- **Show cursor in captures, also pause media:** not in the 1b scope (cursor drawing is not available from xcap; media key is phase 2).
- **ScreenCaptureKit capture path:** only if the measured freeze time stays above 150 ms; recorded as a follow-up, needs its own approval.
