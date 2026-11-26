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
