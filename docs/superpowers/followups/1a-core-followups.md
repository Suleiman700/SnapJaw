# snapjaw-core (plan 1a): follow-ups for plans 1b/1c

These come from the final whole-branch review of `feat/core-library` (2026-11-26).

## Before 1b builds on capture coordinates

- **xcap units differ by OS.** macOS reports bounds in logical points; Windows (DPI-aware) and X11 report physical pixels. The contract is documented on `Rect`, `XcapSource` and `WindowInfo`. 1b must map overlay coordinates into these units and verify the result on Windows at 125% and 150% scaling.
- **Fractional-scale seam.** At fractional scales `crop` can leave a 1 px seam between monitors. Compute destination boxes from rounded edges.
- **CI has never run on Windows or Linux.** The repo has no remote yet. Once pushed, the Linux apt dependency list may need adjusting. Add an MSRV 1.89 CI job.

## Fix in 1b

- **File writing:** write saved files with `OpenOptions::create_new` rather than `exists()` + write.
- **Filenames:** cap stems at 199 bytes before the `_` prefix, so history and saved names stay identical.
- **Settings:**
  - `fsync` before rename.
  - Backup-rename and `.v<N>.bak` copy failures should not fail `load`.
  - Handle Windows sharing-violation errors on rename.
  - `normalize`: validate accelerators, clamp `stack_padding`, reject an empty filename pattern.
- **Hotkeys:**
  - Conflict detection should flag a duplicate action and every pair on the same key.
  - Reject `CmdOrCtrl` combined with `Ctrl` or `Super`.
  - Add more tests.
- **History database:**
  - Check `user_version` before stamping it, and set `busy_timeout`.
  - Decide whether month folders use UTC or local time; filename stamps use local time.
- **Capture:**
  - `grab_all` should collect monitor metadata first, then capture in a tight loop (150 ms freeze target).
  - Call `list_windows` once per freeze, because it is O(n²) on macOS.
- **Logging:** never `{:?}` a `WindowInfo` or `CaptureRecord` in logs, because titles and paths are private.
- **Settings model:** add `HistorySettings.location: Option<PathBuf>` (None = private app-data dir).
- **Repo:** `.gitignore` needs `!` rules once icons or fixtures are committed.
- **Re-exports:** add flat re-exports if 1b wants them.

## Kept deferred (low risk)

- `Rect` and padding integer overflow for absurd sizes.
- Crop-size upper bound.
- Thin tests: stack ordering, JPEG partial alpha, thumbnail edges, purge boundary/combined, hotkey aliases.
- `F05` canonical form.
- `{{app}}` re-expansion.
- Tampered history rows can't be deleted through the API.
- Symlinks inside the history root.

## Live smoke test results (owner's Mac, 2026-11-26)

- Three monitors: a built-in Retina display (1728×1117 points, scale 2.0) and two 1080p screens (scale 1.0), one at negative x. Bounds and scales are correct.
- The all-screens image is 11136×2234. That is correct: the output uses the highest scale (2.0), so the 1080p screens are upscaled.
- **The grab took 779 ms in a debug build and 306 ms in release (3 monitors, sequential), about 100 ms per monitor.** The target is under 150 ms. In 1b: capture monitors in parallel threads with metadata collected first, measure again, and if needed look at xcap's macOS capture path (or ScreenCaptureKit directly).
- **Window picking is wrong on macOS.** Only 2 pickable windows were found, and the frontmost app was "Window Server" (menu bar/system surfaces). Normal app windows are missing. Investigate in 1b: either xcap getters fail for most windows and `list_windows` drops them via `.ok()?`, or system-owned windows need filtering (e.g. by layer or owner). The window-capture mode and the `{app}` name both depend on this fix.

## Resolved in 1b (2026-11-26)

- **macOS window list:** read once from `CGWindowList`, layer-0 windows only, untitled windows kept. Owner run: 5 pickable windows, frontmost PhpStorm (previously only "Window Server").
- **Parallel grab:** metadata first, then threads. Owner runs: 260 ms release (grab example), 415–556 ms debug app. **Still above the 150 ms target.**
- **Capture output:**
  - Seam fix (edges rounded once) and pixel-repeat upscale for integer ratios. Native PNG went from 26.7 MB to 13.8 MB on the owner's 3 screens.
  - xcap unit mapping (`coords`): macOS verified by the owner. **Windows at 125/150 % is still pending an owner run.**
- **Files and settings:**
  - `create_new` writer and 199-byte stem cap.
  - Settings fsync and non-fatal backups.
  - `HistorySettings.location`.
- **History:**
  - `user_version` check and `busy_timeout`.
  - Local-time month folders.
  - Redacted `Debug`.
- **Hotkey conflict rules:** all pairs, duplicate action, `CmdOrCtrl` combined with `Ctrl`/`Super` rejected.
- **Build:** MSRV job is now 1.90. Local dev uses rustup stable via `rust-toolchain.toml`.
