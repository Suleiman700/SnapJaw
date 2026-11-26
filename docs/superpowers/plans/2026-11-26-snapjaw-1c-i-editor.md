# SnapJaw 1c-i — Editor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** After a capture with the "Open editor" action, an editor window opens with the capture: 13 tools (select/move, arrow, line, rectangle, ellipse, pen, highlighter, text, numbered steps, blur/pixelate, spotlight, crop, colour picker), a style bar, a Notes + OCR side panel, Copy / Save / Save As / Pin (disabled) / Open folder / Delete, unlimited undo/redo, zoom and pan. Closing it stores the vector annotations and notes in the history item. Copy and Save use an image flattened at native resolution in the editor and encoded by Rust off the UI thread.

**Architecture:** The editor's logic is pure TypeScript under `ui/src/editor/model/` (shape model, hit-testing, undo, viewport, keymap, gestures) and `ui/src/editor/render.ts` (Canvas 2D drawing with pure helpers), all tested with vitest. Svelte components only wire events to those modules. Rust keeps each open capture as a "doc" in memory (`docs.rs`), serves its pixels over the existing `snapjaw://` scheme, and handles the editor's commands (`editor.rs`). Every IPC command is on a per-window allow-list (Tauri app ACL).

**Tech Stack:** as 1b (Tauri 2.12 + approved plugins, Svelte 5 runes, TypeScript, vitest). No drawing library.

**Spec:** `docs/superpowers/specs/2026-11-26-snapjaw-design.md` §3–§4 · **Before this:** `2026-11-26-snapjaw-1b-ii-capture-overlay.md` (all 10 tasks done) · **Index:** `2026-11-26-snapjaw-1c-ui-windows.md` · **After this:** `2026-11-26-snapjaw-1c-ii-windows.md`

## Global Constraints

- **Toolchain:** rustc ≥ 1.90. Run every cargo command as `PATH="$HOME/.cargo/bin:$PATH" cargo …` (the owner's default `PATH` resolves an older Homebrew rustc). Below, `cargo` always means that form.
- **Build order:** `pnpm build` before any workspace cargo command (the Tauri crate embeds `ui/dist`). Keep `svelte({ configFile })` in `vite.config.ts`.
- **Dependencies:** only those approved on 2026-11-26 (spec §9): Rust `tauri` 2 + `tauri-build`, the plugins global-shortcut, clipboard-manager, autostart, notification, single-instance, dialog; `xcap`, `image` (png/jpeg/webp), `rusqlite` (bundled), `serde`/`serde_json`, `thiserror`, `tracing`, `tracing-subscriber`, `chrono`, `objc2` + `objc2-*`, `windows`, `tempfile` (dev). JS: `svelte` 5, `vite`, `typescript`, `@sveltejs/vite-plugin-svelte`, `@tauri-apps/api` 2, `@tauri-apps/cli` 2, JS bindings of approved plugins, `vitest`. Anything else: stop and ask. No `svelte-check`: logic lives in `.ts` modules checked by `pnpm check` (tsc) and tested by vitest; `.svelte` files stay thin.
- **Privacy:** no network. Logs never contain pixels, OCR text, notes, annotation JSON, app names, window titles, file names or paths. Log counts, sizes, durations, error kinds. Never `{:?}` a `CaptureRecord`, `Doc` or `Relocation`. Error strings sent to the UI carry no paths.
- **Permissions:** never change permissions on a folder the user picked. SnapJaw-created history folders are 0700 and `history.db` 0600 (core already does this; keep it).
- **IPC least privilege:** every new `#[tauri::command]` is added to `app/src/command_list.rs` and to `generate_handler!` in `app/src/lib.rs`, and granted (`allow-<name-with-dashes>`) only in the capability files of the windows that call it. The ACL test (Task 2) enforces the first two and that every grant exists.
- **CSP:** unchanged from 1b (`default-src 'self'; img-src 'self' data: snapjaw: http://snapjaw.localhost; connect-src ipc: http://ipc.localhost snapjaw: http://snapjaw.localhost; style-src 'self' 'unsafe-inline'`). Images that end up on a canvas that is exported are always loaded with `fetch` (CORS `*` from the scheme handler) so the canvas is never tainted.
- **Windows creation:** IPC commands that create or destroy windows are `async` (a sync command that creates a window deadlocks on Windows).
- **UI text:** English, from `ui/src/lib/i18n/*.en.ts` via `t(key)`. CSS uses logical properties only (`margin-inline-start`, `inset-inline-end`, `text-align: start` …); the guard test from Task 3 fails on physical ones. Canvas stages are wrapped in `dir="ltr"` (pixel coordinates are not text).
- **OWNER RUN:** steps marked **OWNER RUN** need a live desktop. Implementers never launch the app (`pnpm tauri dev`, the built binary without `--help`, live tests). Stop there, hand the exact command and checklist to the controller, continue with the owner's result.
- **Before every commit:** `pnpm check && pnpm test && pnpm build`, then `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.
- **Commits:** conventional commits ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never push. Never skip hooks.

## Assumed from 1b-ii

Tasks 1–4 of 1b-ii are on the branch. Tasks 5–10 are implemented exactly as written in `2026-11-26-snapjaw-1b-ii-capture-overlay.md`; this plan relies on these items from them (if one differs when you start, stop and report):

- `app/src/state.rs`: `pub struct Delivered { pub image: RgbaImage, pub history_id: Option<i64>, pub file_stem: String }`; `pub type CaptureHandler = Box<dyn Fn(&AppHandle, &Delivered) + Send + Sync>`; `#[derive(Default)] pub struct AfterCaptureHandlers { pub editor, pub preview, pub pin: Option<CaptureHandler> }`; `pub struct AppState { pub paths: AppPaths, pub store: SettingsStore, pub settings: Mutex<Settings>, pub history: Mutex<Option<HistoryStore>>, …, pub hotkey_status: Mutex<BTreeMap<HotkeyAction, HotkeyStatus>>, pub handlers: AfterCaptureHandlers }`; `AppState::new(paths, store, settings, history) -> AppState`; `AppState::settings(&self) -> Settings`; `pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T>`.
- `app/src/flow.rs`: `pub fn trigger(app: &AppHandle, action: HotkeyAction)` starting with `if !registration::implemented(action) {`; private `fn ask_folder(app: &AppHandle) -> Option<PathBuf>`; `pub fn toast(app: &AppHandle, text: &str)`; in `deliver_capture` the arm `Some(Ok(record)) => history_id = Some(record.id),`; imports include `tauri::{AppHandle, Emitter, Manager}`.
- `app/src/frames.rs`: exactly the 1b-ii Task 7 text (`pub fn handle(ctx, request, responder)` + private `fn response(app, path) -> Response<Vec<u8>>`).
- `app/src/session.rs`: `pub const FRAME_SCHEME: &str = "snapjaw"`, `pub fn parse_frame_path(&str) -> Option<(u64, u32)>`.
- `app/src/shortcuts.rs`: `use crate::flow;` and, in the handler, `flow::trigger(app, action);`; `pub fn apply(app: &AppHandle, settings: &Settings)`.
- `app/src/registration.rs` as on the branch (`implemented`, `plan`, `HotkeyStatus`, test `defaults_register_the_four_capture_modes`).
- `app/src/commands.rs`: `overlay_init`, `overlay_ready`, `overlay_finish`, `overlay_cancel`, `get_settings`, `save_settings`, `hotkey_status` as in 1b-ii Task 7.
- `app/src/startup.rs`: `load_settings`, `open_history(&AppPaths, &Settings) -> (Option<HistoryStore>, Option<&'static str>)`, `apply_autostart`, `first_run(&AppHandle)`, `apply_changes(&AppHandle, &Settings, &Settings)`.
- `app/src/lib.rs`: the 1b-ii Task 7 text, in particular the single-instance closure calling `flow::trigger(app, action)`, the `generate_handler![ … ]` list of the seven commands above, and in `setup` the line `app.manage(AppState::new(paths, store, settings.clone(), history));`.
- `app/capabilities/overlay.json` as in 1b-ii Task 9 (`core:event:default`, `core:window:allow-set-focus`).
- `ui/src/overlay/*` as in 1b-ii Tasks 8–9; `vite.config.ts`, `svelte.config.js`, `tsconfig.json` as on the branch.

## File structure

```
crates/snapjaw-core/src/error.rs              # + Error::Relocate                         (T1)
crates/snapjaw-core/src/history/mod.rs        # + HistoryStats, stats(), clear()          (T1)
crates/snapjaw-core/src/history/relocate.rs   # copy_to + verify, Relocation              (T1)
app/build.rs                                  # app ACL: allow-<command> permissions      (T2)
app/src/command_list.rs                       # every IPC command name                    (T2, extended later)
app/src/acl_tests.rs                          # capabilities ↔ commands ↔ handler test     (T2)
app/src/docs.rs                               # open captures in memory                   (T2)
app/src/media.rs                              # snapjaw:// paths and URLs                 (T2)
app/src/frames.rs                             # serve frames, doc pixels, history files   (T2)
app/src/reveal.rs                             # open folder / reveal file / open URL      (T2)
app/src/output_files.rs                       # decode PNG, format by extension, replace  (T2)
app/src/windows.rs                            # open-or-focus regular windows             (T2)
app/src/work.rs                               # run blocking work off the IPC thread      (T7)
app/src/editor.rs                             # editor windows + commands                 (T7)
app/src/clip.rs                               # copy_png, copy_text                       (T7)
app/src/ocr.rs                                # phase-2 placeholder commands              (T7)
app/src/actions.rs                            # hotkey/tray/CLI action → behaviour        (T7)
app/capabilities/editor.json                                                              (T7)
ui/src/lib/…                                  # i18n, theme, page boot, images, icons,
                                              # ConfirmDialog, settings types, CSS guard  (T3)
ui/src/editor/model/{types,shapes,hittest,undo}.ts (+ tests)                              (T4)
ui/src/editor/model/{viewport,keymap,style,tools}.ts (+ tests)                            (T5)
ui/src/editor/render.ts, flatten.ts (+ tests)                                             (T6)
ui/editor.html, ui/src/editor/{main.ts,api.ts,Editor.svelte,Toolbar.svelte,
  StyleBar.svelte,SidePanel.svelte}                                                       (T8)
```

---
### Task 1: History stats, clear-all and verified relocation (core)

**Files:**
- Modify: `crates/snapjaw-core/src/error.rs`, `crates/snapjaw-core/src/history/mod.rs`, `crates/snapjaw-core/src/lib.rs`
- Create: `crates/snapjaw-core/src/history/relocate.rs`

**Interfaces:**
- Produces:
  - `Error::Relocate(&'static str)` (display `history move failed: <reason>`; reasons carry no paths)
  - `history::HistoryStats { count: u64, bytes: u64 }`, `HistoryStore::stats(&self) -> Result<HistoryStats>`
  - `HistoryStore::clear(&self, include_starred: bool) -> Result<PurgeReport>` (deletes rows + files; starred kept unless asked)
  - `HistoryStore::copy_to(&self, to_root: &Path) -> Result<Relocation>`: copies the index (`VACUUM INTO`) and every image/thumbnail into `to_root`, then **verifies**: the copied database opens and lists exactly the same `(id, image_path, thumb_path)` rows, and every copied file is byte-for-byte identical to its original. Refuses a folder that already has `history.db`, or one that overlaps the current root (either inside the other). On any failure it removes what it copied and returns the error; the old history is never touched.
  - `history::Relocation { pub captures: u64, pub bytes: u64, .. }` with `new_root(&self) -> &Path`, `remove_old(&self, remove_root_dir: bool) -> usize` (files that could not be removed; call only after the old `HistoryStore` is dropped) and `remove_copy(&self)` (undo the copy).
- Consumed by: 1c-ii Task 2 (history window: stats, clear) and 1c-ii Task 5 (settings: "Move existing history").

- [ ] **Step 1: Write the failing tests**

In `crates/snapjaw-core/src/error.rs`, add the variant at the end of `enum Error` (needed for the tests to compile):
```rust
    #[error("history move failed: {0}")]
    Relocate(&'static str),
```

Append to the end of `crates/snapjaw-core/src/history/mod.rs`:
```rust
#[cfg(test)]
mod stats_tests {
    use super::*;

    const NOV_2026: i64 = 1_795_000_000_000;

    fn add(store: &mut HistoryStore, stem: &str) -> i64 {
        store
            .insert(NewCapture {
                created_at: NOV_2026,
                mode: CaptureMode::Region,
                width: 4,
                height: 2,
                image_png: stem.as_bytes(),
                thumb_png: b"thumb",
                file_stem: stem,
                app: None,
            })
            .unwrap()
            .id
    }

    #[test]
    fn stats_count_rows_and_sum_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = HistoryStore::open(dir.path()).unwrap();
        assert_eq!(store.stats().unwrap(), HistoryStats { count: 0, bytes: 0 });
        add(&mut store, "one");
        add(&mut store, "three");
        assert_eq!(
            store.stats().unwrap(),
            HistoryStats {
                count: 2,
                bytes: ("one".len() + "three".len() + 2 * "thumb".len()) as u64,
            }
        );
    }

    #[test]
    fn clear_keeps_starred_unless_asked() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = HistoryStore::open(dir.path()).unwrap();
        let a = add(&mut store, "a");
        let b = add(&mut store, "b");
        let c = add(&mut store, "c");
        store.set_starred(b, true).unwrap();
        let a_image = store.get(a).unwrap().unwrap().image_path;

        let report = store.clear(false).unwrap();
        assert_eq!(report.deleted, 2);
        assert_eq!(report.freed_bytes, 2 * (1 + "thumb".len()) as u64);
        assert!(!a_image.exists());
        assert!(store.get(c).unwrap().is_none());
        assert!(store.get(b).unwrap().unwrap().starred);

        assert_eq!(store.clear(true).unwrap().deleted, 1);
        assert_eq!(store.stats().unwrap().count, 0);
    }
}
```

Create `crates/snapjaw-core/src/history/relocate.rs` with only the tests:
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{ListFilter, NewCapture};
    use crate::mode::CaptureMode;

    const NOV_2026: i64 = 1_795_000_000_000;

    fn add(store: &mut HistoryStore, stem: &str, at: i64) -> i64 {
        store
            .insert(NewCapture {
                created_at: at,
                mode: CaptureMode::Region,
                width: 4,
                height: 2,
                image_png: stem.as_bytes(),
                thumb_png: b"thumb",
                file_stem: stem,
                app: None,
            })
            .unwrap()
            .id
    }

    #[test]
    fn copies_verifies_and_removes_the_old_history() {
        let dir = tempfile::tempdir().unwrap();
        let old_root = dir.path().join("old");
        let new_root = dir.path().join("picked").join("history");
        let mut store = HistoryStore::open(&old_root).unwrap();
        let a = add(&mut store, "alpha", NOV_2026);
        let b = add(&mut store, "beta", NOV_2026 + 1_000);
        store.set_notes(a, "remember this").unwrap();
        store.set_starred(b, true).unwrap();
        store.set_annotations(b, Some("{\"version\":1}")).unwrap();

        let reloc = store.copy_to(&new_root).unwrap();
        assert_eq!(reloc.captures, 2);
        assert_eq!(
            reloc.bytes,
            ("alpha".len() + "beta".len() + 2 * "thumb".len()) as u64
        );
        assert_eq!(reloc.new_root(), new_root.as_path());
        // The old history stays complete until `remove_old`.
        assert_eq!(store.list(&ListFilter::default()).unwrap().len(), 2);

        let copied = HistoryStore::open(&new_root).unwrap();
        let rec = copied.get(a).unwrap().unwrap();
        assert_eq!(rec.notes, "remember this");
        assert_eq!(fs::read(&rec.image_path).unwrap(), b"alpha");
        let starred = copied.get(b).unwrap().unwrap();
        assert!(starred.starred);
        assert_eq!(starred.annotations.as_deref(), Some("{\"version\":1}"));
        drop(copied);

        let old_image = store.get(a).unwrap().unwrap().image_path;
        drop(store);
        assert_eq!(reloc.remove_old(true), 0);
        assert!(!old_image.exists());
        assert!(!old_root.exists());
        assert!(new_root.join("history.db").exists());
    }

    #[test]
    fn refuses_a_folder_with_a_history_or_an_overlapping_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("h");
        let mut store = HistoryStore::open(&root).unwrap();
        add(&mut store, "one", NOV_2026);
        let other = dir.path().join("other");
        drop(HistoryStore::open(&other).unwrap());

        assert!(matches!(store.copy_to(&other), Err(Error::Relocate(_))));
        assert!(matches!(
            store.copy_to(&root.join("inner")),
            Err(Error::Relocate(_))
        ));
        assert!(!root.join("inner").exists());
        assert!(matches!(store.copy_to(dir.path()), Err(Error::Relocate(_))));
    }

    #[test]
    fn a_failed_copy_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = HistoryStore::open(&dir.path().join("h")).unwrap();
        let id = add(&mut store, "gone", NOV_2026);
        // An image missing on disk makes the copy fail part-way.
        fs::remove_file(store.get(id).unwrap().unwrap().image_path).unwrap();
        let target = dir.path().join("new");
        assert!(store.copy_to(&target).is_err());
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    }

    #[test]
    fn remove_copy_undoes_a_verified_copy() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = HistoryStore::open(&dir.path().join("h")).unwrap();
        add(&mut store, "kept", NOV_2026);
        let target = dir.path().join("new");
        let reloc = store.copy_to(&target).unwrap();
        reloc.remove_copy();
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
        assert_eq!(store.stats().unwrap().count, 1);
    }
}
```

In `history/mod.rs`, under `mod purge;` add:
```rust
mod relocate;
pub use relocate::Relocation;
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p snapjaw-core history`
Expected: compile errors (`HistoryStats`, `stats`, `clear`, `copy_to`, `Relocation` missing).

- [ ] **Step 3: Implement stats and clear**

In `history/mod.rs`, after the `ListFilter` `Default` impl, add:
```rust
/// Number of captures and their total size on disk (image + thumbnail).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HistoryStats {
    pub count: u64,
    pub bytes: u64,
}
```
Inside `impl HistoryStore`, after `total_size`, add:
```rust
    pub fn stats(&self) -> Result<HistoryStats> {
        let (count, bytes): (i64, i64) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(size_bytes), 0) FROM captures",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(HistoryStats {
            count: count.max(0) as u64,
            bytes: bytes.max(0) as u64,
        })
    }

    /// Delete every capture and its files; starred ones only with `include_starred`
    /// (spec §4: "Clear all" with an "also delete starred" checkbox).
    pub fn clear(&self, include_starred: bool) -> Result<PurgeReport> {
        let sql = if include_starred {
            "SELECT id FROM captures"
        } else {
            "SELECT id FROM captures WHERE starred = 0"
        };
        let ids: Vec<i64> = {
            let mut stmt = self.conn.prepare(sql)?;
            stmt.query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        let mut report = PurgeReport::default();
        for id in ids {
            report.freed_bytes += self.delete(id)?;
            report.deleted += 1;
        }
        Ok(report)
    }
```

In `crates/snapjaw-core/src/lib.rs`, extend the history re-export:
```rust
pub use history::{
    CaptureRecord, HistoryStats, HistoryStore, ListFilter, NewCapture, PurgePolicy, PurgeReport,
    Relocation,
};
```

- [ ] **Step 4: Implement relocation**

Above the tests in `history/relocate.rs`:
```rust
//! Moving history to another folder (spec §3, owner decision 2026-11-26): copy
//! everything, verify the copy, and only then remove the old files.
//!
//! "Verified" means: the copied database opens and lists exactly the same
//! `(id, image_path, thumb_path)` rows as the original, and every copied image and
//! thumbnail is byte-for-byte identical to its original.

use super::{HistoryStore, create_owned_dir, remove_quietly, stored_path};
use crate::error::{Error, Result};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const DB_FILE: &str = "history.db";
/// SQLite side files that may sit next to the database.
const DB_SIDE_FILES: [&str; 3] = ["history.db-journal", "history.db-wal", "history.db-shm"];

/// One capture's files, relative to the history root.
type Row = (i64, PathBuf, PathBuf);

/// A verified copy of a history. Until [`Relocation::remove_old`] runs, the old
/// history is untouched and complete.
pub struct Relocation {
    old_root: PathBuf,
    new_root: PathBuf,
    /// Copied files relative to either root: the database, then images/thumbnails.
    files: Vec<PathBuf>,
    /// Month folders this copy created under the new root.
    created_dirs: Vec<PathBuf>,
    pub captures: u64,
    pub bytes: u64,
}

/// Never prints paths (they are private).
impl std::fmt::Debug for Relocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Relocation")
            .field("captures", &self.captures)
            .field("bytes", &self.bytes)
            .finish_non_exhaustive()
    }
}

impl HistoryStore {
    /// Copy this history into `to_root` and verify the copy (see module docs).
    ///
    /// Fails with [`Error::Relocate`] if `to_root` already holds a history or
    /// overlaps the current root. On any failure everything copied so far is
    /// removed again; the current history is never modified.
    pub fn copy_to(&self, to_root: &Path) -> Result<Relocation> {
        if to_root.join(DB_FILE).exists() {
            return Err(Error::Relocate("the folder already contains a SnapJaw history"));
        }
        if overlaps(&self.root, to_root)? {
            return Err(Error::Relocate("the new folder overlaps the current one"));
        }
        let rows = self.stored_rows()?;
        if let Some(parent) = to_root.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        create_owned_dir(to_root)?;
        let mut copy = Relocation {
            old_root: self.root.clone(),
            new_root: to_root.to_path_buf(),
            files: Vec::new(),
            created_dirs: Vec::new(),
            captures: rows.len() as u64,
            bytes: 0,
        };
        match self.copy_into(&mut copy, &rows) {
            Ok(()) => Ok(copy),
            Err(e) => {
                copy.remove_copy();
                Err(e)
            }
        }
    }

    /// Every row's id and relative file paths, rejecting tampered paths.
    fn stored_rows(&self) -> Result<Vec<Row>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, image_path, thumb_path FROM captures ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, image, thumb) = row?;
            // Same rule as reading: only plain relative paths inside the root.
            stored_path(&self.root, &image, 1)
                .and_then(|_| stored_path(&self.root, &thumb, 2))
                .map_err(|_| Error::Relocate("the history has damaged entries"))?;
            out.push((id, PathBuf::from(image), PathBuf::from(thumb)));
        }
        Ok(out)
    }

    fn copy_into(&self, copy: &mut Relocation, rows: &[Row]) -> Result<()> {
        let db = copy.new_root.join(DB_FILE);
        let db_text = db
            .to_str()
            .ok_or(Error::Relocate("the folder name is not valid Unicode"))?
            .to_string();
        copy.files.push(PathBuf::from(DB_FILE));
        // A consistent snapshot of the index, taken through the open connection.
        self.conn.execute("VACUUM INTO ?1", [db_text])?;
        for (_, image, thumb) in rows {
            for rel in [image, thumb] {
                if let Some(dir) = rel.parent().filter(|d| !d.as_os_str().is_empty()) {
                    let target = copy.new_root.join(dir);
                    if !target.is_dir() {
                        create_owned_dir(&target)?;
                        copy.created_dirs.push(dir.to_path_buf());
                    }
                }
                copy.bytes += copy_new(&self.root.join(rel), &copy.new_root.join(rel))?;
                copy.files.push(rel.clone());
            }
        }
        let copied = HistoryStore::open(&copy.new_root)?.stored_rows()?;
        if copied.as_slice() != rows {
            return Err(Error::Relocate("the copied index does not match"));
        }
        for rel in copy.files.iter().filter(|f| f.as_os_str() != DB_FILE) {
            if !same_contents(&self.root.join(rel), &copy.new_root.join(rel))? {
                return Err(Error::Relocate("a copied file does not match"));
            }
        }
        Ok(())
    }
}

impl Relocation {
    pub fn new_root(&self) -> &Path {
        &self.new_root
    }

    /// Remove the old history after switching to the copy. Call only once the old
    /// `HistoryStore` is dropped (Windows cannot delete an open database). Removes
    /// only what SnapJaw wrote: the listed images and thumbnails, the database and
    /// its side files, then month folders and (with `remove_root_dir`) the root,
    /// each only if empty. Returns how many files could not be removed.
    pub fn remove_old(&self, remove_root_dir: bool) -> usize {
        let mut left = 0;
        for rel in &self.files {
            if !remove_file(&self.old_root.join(rel)) {
                left += 1;
            }
        }
        for side in DB_SIDE_FILES {
            remove_file(&self.old_root.join(side));
        }
        for dir in self.month_dirs() {
            let _ = fs::remove_dir(self.old_root.join(dir));
        }
        if remove_root_dir {
            let _ = fs::remove_dir(&self.old_root);
        }
        left
    }

    /// Undo the copy (for example when the new location cannot be saved). The old
    /// history is not touched.
    pub fn remove_copy(&self) {
        for rel in &self.files {
            remove_quietly(&self.new_root.join(rel));
        }
        for side in DB_SIDE_FILES {
            remove_quietly(&self.new_root.join(side));
        }
        for dir in self.created_dirs.iter().rev() {
            let _ = fs::remove_dir(self.new_root.join(dir));
        }
    }

    fn month_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = self
            .files
            .iter()
            .filter_map(|f| f.parent())
            .filter(|d| !d.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        dirs.sort();
        dirs.dedup();
        dirs
    }
}

/// Copy `from` to the new file `to` (never overwriting) and flush it to disk.
fn copy_new(from: &Path, to: &Path) -> Result<u64> {
    let bytes = fs::read(from)?;
    let mut file = match OpenOptions::new().write(true).create_new(true).open(to) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            return Err(Error::Relocate(
                "a file with the same name already exists in the new folder",
            ));
        }
        Err(e) => return Err(e.into()),
    };
    if let Err(e) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
        drop(file);
        remove_quietly(to);
        return Err(e.into());
    }
    Ok(bytes.len() as u64)
}

fn same_contents(a: &Path, b: &Path) -> Result<bool> {
    if fs::metadata(a)?.len() != fs::metadata(b)?.len() {
        return Ok(false);
    }
    Ok(fs::read(a)? == fs::read(b)?)
}

/// `true` when the file is gone (removed now or already missing).
fn remove_file(path: &Path) -> bool {
    match fs::remove_file(path) {
        Ok(()) => true,
        Err(e) if e.kind() == ErrorKind::NotFound => true,
        Err(e) => {
            tracing::warn!(kind = ?e.kind(), "could not remove an old history file");
            false
        }
    }
}

/// `a` inside `b`, `b` inside `a`, or the same folder.
fn overlaps(a: &Path, b: &Path) -> Result<bool> {
    let (a, b) = (resolve(a)?, resolve(b)?);
    Ok(a.starts_with(&b) || b.starts_with(&a))
}

/// Canonical form of a path that may not exist yet: canonicalise the nearest
/// existing ancestor and append the rest.
fn resolve(path: &Path) -> Result<PathBuf> {
    let mut existing = path.to_path_buf();
    let mut rest = Vec::new();
    while !existing.exists() {
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                existing = parent.to_path_buf();
            }
            _ => break,
        }
    }
    let mut out = if existing.as_os_str().is_empty() {
        std::env::current_dir()?
    } else {
        existing.canonicalize()?
    };
    for name in rest.iter().rev() {
        out.push(name);
    }
    Ok(out)
}
```

- [ ] **Step 5: Run and confirm they pass**

Run: `cargo test -p snapjaw-core history`
Expected: all history tests pass, including `stats_tests::*` (2) and `relocate::tests::*` (4).

- [ ] **Step 6: Lint and commit**

```bash
pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/snapjaw-core
git commit -m "feat(core): Add history stats, clear-all and verified relocation

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 2: App plumbing — command ACL, docs, media paths, reveal, file helpers

**Files:**
- Modify: `app/build.rs`, `app/src/lib.rs`, `app/src/frames.rs`, `app/capabilities/overlay.json`, `.gitignore`
- Create: `app/src/command_list.rs`, `app/src/acl_tests.rs`, `app/src/docs.rs`, `app/src/media.rs`, `app/src/reveal.rs`, `app/src/output_files.rs`, `app/src/windows.rs`

**Interfaces:**
- Produces:
  - `command_list::COMMANDS: &[&str]` — every registered command; `build.rs` generates `allow-<name>` permissions from it, so Tauri denies any SnapJaw command a window's capability does not grant.
  - `docs::Doc { image: Arc<RgbaImage>, history_id: Option<i64>, file_stem: String, saved_path: Option<PathBuf>, annotations: Option<String>, notes: String }`, `Doc::new(image, history_id, file_stem)`; `docs::Docs` (managed state) with `insert(Doc) -> u64`, `with(id, FnOnce(&mut Doc) -> R) -> Option<R>`, `remove(id) -> Option<Doc>`, `image(id) -> Option<Arc<RgbaImage>>`, `find_history(history_id) -> Option<u64>`
  - `media::Part { Image, Thumb }`, `media::MediaPath { Frame { session, monitor }, Doc { id, part }, History { id, part } }`, `media::parse(&str) -> Option<MediaPath>`, `media::doc_path(u64, Part)`, `media::history_path(i64, Part)`, `media::url(windows_os, path) -> String`
  - `snapjaw://localhost/doc/<id>/image` (raw RGBA), `/doc/<id>/thumb` (PNG, longest side 320), `/history/<id>/image` and `/history/<id>/thumb` (the stored PNG files)
  - `reveal::Target { Select(PathBuf), Open(PathBuf), Url(String) }`, `reveal::Os`, `reveal::command(Os, &Target) -> (&'static str, Vec<OsString>)`, `reveal::run(&Target) -> io::Result<()>`
  - `output_files::decode_png(&[u8]) -> ImageResult<RgbaImage>`, `format_for_path(&Path, ImageFormat) -> (PathBuf, ImageFormat)`, `save_filters(ImageFormat) -> Vec<(&'static str, &'static [&'static str])>`, `replace_file(&Path, &[u8]) -> io::Result<()>`
  - `windows::Spec`, `windows::{EDITOR, HISTORY, SETTINGS, WELCOME}`, `windows::{HISTORY_LABEL, SETTINGS_LABEL, WELCOME_LABEL}`, `windows::focus(&WebviewWindow)`, `windows::open(&AppHandle, label, &Spec) -> tauri::Result<(WebviewWindow, bool /* created */)>`

- [ ] **Step 1: Write the failing tests**

`app/src/command_list.rs`:
```rust
/// Every IPC command SnapJaw registers. `build.rs` turns each into an
/// `allow-<name>` permission (Tauri app ACL); capability files grant them per
/// window. Keep in sync with `generate_handler!` in `lib.rs` (`acl_tests`).
pub const COMMANDS: &[&str] = &[
    "overlay_init",
    "overlay_ready",
    "overlay_finish",
    "overlay_cancel",
    "get_settings",
    "save_settings",
    "hotkey_status",
];
```

`app/src/acl_tests.rs`:
```rust
//! The command allow-list, the capability files and `generate_handler!` agree.

use crate::command_list::COMMANDS;
use std::collections::BTreeSet;

/// Every capability file. Add new windows here.
const CAPABILITIES: &[(&str, &str)] = &[("overlay", include_str!("../capabilities/overlay.json"))];

fn granted_commands(json: &str) -> Vec<String> {
    let value: serde_json::Value = serde_json::from_str(json).expect("capability is JSON");
    value["permissions"]
        .as_array()
        .expect("permissions array")
        .iter()
        .filter_map(|p| p.as_str())
        .filter_map(|p| p.strip_prefix("allow-"))
        .map(|p| p.replace('-', "_"))
        .collect()
}

#[test]
fn every_grant_exists_and_every_command_is_granted() {
    let mut granted = BTreeSet::new();
    for (name, json) in CAPABILITIES {
        for command in granted_commands(json) {
            assert!(
                COMMANDS.contains(&command.as_str()),
                "capability {name} grants unknown command {command}"
            );
            granted.insert(command);
        }
    }
    for command in COMMANDS {
        assert!(granted.contains(*command), "no window may call {command}");
    }
}

#[test]
fn every_registered_command_is_listed() {
    let src = include_str!("lib.rs");
    let open = "generate_handler![";
    let start = src.find(open).expect("generate_handler! in lib.rs") + open.len();
    let end = start + src[start..].find(']').expect("closing bracket");
    let registered: BTreeSet<&str> = src[start..end]
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.rsplit("::").next().unwrap_or(s))
        .collect();
    let listed: BTreeSet<&str> = COMMANDS.iter().copied().collect();
    assert_eq!(registered, listed);
}
```

`app/src/docs.rs` (tests only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn doc(history_id: Option<i64>) -> Doc {
        Doc::new(
            Arc::new(RgbaImage::from_pixel(3, 2, Rgba([1, 2, 3, 255]))),
            history_id,
            "shot".into(),
        )
    }

    #[test]
    fn insert_with_find_and_remove() {
        let docs = Docs::default();
        let a = docs.insert(doc(Some(7)));
        let b = docs.insert(doc(None));
        assert_ne!(a, b);
        assert_eq!(docs.find_history(7), Some(a));
        assert_eq!(docs.find_history(8), None);
        docs.with(b, |d| d.notes = "n".into());
        assert_eq!(docs.with(b, |d| d.notes.clone()).as_deref(), Some("n"));
        assert_eq!(docs.image(a).map(|i| i.dimensions()), Some((3, 2)));
        assert!(docs.remove(a).is_some());
        assert!(docs.with(a, |_| ()).is_none());
        assert!(docs.image(a).is_none());
    }
}
```

`app/src/media.rs` (tests only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_media_path() {
        assert_eq!(
            parse("/frame/3/7"),
            Some(MediaPath::Frame {
                session: 3,
                monitor: 7
            })
        );
        assert_eq!(
            parse("/doc/5/image"),
            Some(MediaPath::Doc {
                id: 5,
                part: Part::Image
            })
        );
        assert_eq!(
            parse("/history/12/thumb"),
            Some(MediaPath::History {
                id: 12,
                part: Part::Thumb
            })
        );
        for bad in [
            "",
            "/doc/5",
            "/doc/x/image",
            "/history/1/raw",
            "/history/1/thumb/x",
            "/other/1/image",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn urls_use_the_platform_form() {
        assert_eq!(doc_path(4, Part::Thumb), "/doc/4/thumb");
        assert_eq!(history_path(9, Part::Image), "/history/9/image");
        assert_eq!(url(false, "/doc/1/image"), "snapjaw://localhost/doc/1/image");
        assert_eq!(url(true, "/doc/1/image"), "http://snapjaw.localhost/doc/1/image");
    }
}
```

`app/src/reveal.rs` (tests only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn commands_per_platform() {
        let file = PathBuf::from("/shots/a.png");
        let dir = PathBuf::from("/shots");
        assert_eq!(
            command(Os::MacOs, &Target::Select(file.clone())),
            ("open", args(&["-R", "/shots/a.png"]))
        );
        assert_eq!(
            command(Os::MacOs, &Target::Open(dir.clone())),
            ("open", args(&["/shots"]))
        );
        assert_eq!(
            command(Os::MacOs, &Target::Url("x-apple.systempreferences:x".into())),
            ("open", args(&["x-apple.systempreferences:x"]))
        );
        assert_eq!(
            command(Os::Windows, &Target::Select(file.clone())),
            ("explorer", args(&["/select,/shots/a.png"]))
        );
        assert_eq!(
            command(Os::Windows, &Target::Open(dir.clone())),
            ("explorer", args(&["/shots"]))
        );
        assert_eq!(
            command(Os::Linux, &Target::Select(file)),
            ("xdg-open", args(&["/shots"]))
        );
        assert_eq!(
            command(Os::Linux, &Target::Open(dir)),
            ("xdg-open", args(&["/shots"]))
        );
    }
}
```

`app/src/output_files.rs` (tests only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use snapjaw_core::output::{EncodeOptions, encode};

    #[test]
    fn decodes_what_encode_wrote() {
        let img = RgbaImage::from_pixel(5, 3, Rgba([9, 8, 7, 128]));
        let png = encode(&img, &EncodeOptions::default()).unwrap();
        assert_eq!(decode_png(&png).unwrap(), img);
        assert!(decode_png(b"not a png").is_err());
    }

    #[test]
    fn format_comes_from_the_extension() {
        let f = |p: &str| format_for_path(Path::new(p), ImageFormat::Png);
        assert_eq!(f("/a/x.PNG"), (PathBuf::from("/a/x.PNG"), ImageFormat::Png));
        assert_eq!(f("/a/x.jpeg"), (PathBuf::from("/a/x.jpeg"), ImageFormat::Jpeg));
        assert_eq!(f("/a/x.jpg"), (PathBuf::from("/a/x.jpg"), ImageFormat::Jpeg));
        assert_eq!(f("/a/x.webp"), (PathBuf::from("/a/x.webp"), ImageFormat::Webp));
        assert_eq!(f("/a/x"), (PathBuf::from("/a/x.png"), ImageFormat::Png));
        assert_eq!(
            format_for_path(Path::new("/a/x.gif"), ImageFormat::Jpeg),
            (PathBuf::from("/a/x.gif.jpg"), ImageFormat::Jpeg)
        );
    }

    #[test]
    fn default_format_filter_comes_first() {
        let names = |f| {
            save_filters(f)
                .into_iter()
                .map(|(n, _)| n)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(ImageFormat::Png), ["PNG", "JPEG", "WebP"]);
        assert_eq!(names(ImageFormat::Webp), ["WebP", "PNG", "JPEG"]);
    }

    #[test]
    fn replace_file_overwrites_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.png");
        replace_file(&path, b"one").unwrap();
        replace_file(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
```

`app/src/windows.rs` (test only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_point_at_their_pages() {
        for (spec, page) in [
            (&EDITOR, "editor.html"),
            (&HISTORY, "history.html"),
            (&SETTINGS, "settings.html"),
            (&WELCOME, "welcome.html"),
        ] {
            assert_eq!(spec.page, page);
            assert!(spec.size.0 >= spec.min_size.0 && spec.size.1 >= spec.min_size.1);
        }
    }
}
```

In `app/src/lib.rs`, add to the module list (keep it alphabetical):
```rust
#[cfg(test)]
mod acl_tests;
pub mod command_list;
pub mod docs;
pub mod media;
pub mod output_files;
pub mod reveal;
pub mod windows;
```

- [ ] **Step 2: Run and confirm they fail**

Run: `pnpm build && cargo test -p snapjaw-app`
Expected: compile errors (the new modules' items are missing).

- [ ] **Step 3: Implement the modules**

Above the tests in `app/src/docs.rs`:
```rust
//! Captures open in an editor or the preview ("docs"), kept in memory by id. The
//! editor gets the pixels over `snapjaw://localhost/doc/<id>/image`.

use crate::state::lock;
use image::RgbaImage;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub struct Doc {
    pub image: Arc<RgbaImage>,
    /// The history row this capture belongs to, if history was on.
    pub history_id: Option<i64>,
    /// File name without extension, used by Save.
    pub file_stem: String,
    /// Set by the first Save / Save As; later Saves overwrite this file.
    pub saved_path: Option<PathBuf>,
    /// The editor's vector document (JSON), as last stored.
    pub annotations: Option<String>,
    pub notes: String,
}

impl Doc {
    pub fn new(image: Arc<RgbaImage>, history_id: Option<i64>, file_stem: String) -> Self {
        Self {
            image,
            history_id,
            file_stem,
            saved_path: None,
            annotations: None,
            notes: String::new(),
        }
    }
}

#[derive(Default)]
pub struct Docs {
    next: AtomicU64,
    map: Mutex<HashMap<u64, Doc>>,
}

impl Docs {
    pub fn insert(&self, doc: Doc) -> u64 {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        lock(&self.map).insert(id, doc);
        id
    }

    pub fn with<R>(&self, id: u64, f: impl FnOnce(&mut Doc) -> R) -> Option<R> {
        lock(&self.map).get_mut(&id).map(f)
    }

    pub fn remove(&self, id: u64) -> Option<Doc> {
        lock(&self.map).remove(&id)
    }

    pub fn image(&self, id: u64) -> Option<Arc<RgbaImage>> {
        self.with(id, |d| Arc::clone(&d.image))
    }

    /// The open doc showing history row `history_id`, if any.
    pub fn find_history(&self, history_id: i64) -> Option<u64> {
        lock(&self.map)
            .iter()
            .find(|(_, d)| d.history_id == Some(history_id))
            .map(|(id, _)| *id)
    }
}
```

Above the tests in `app/src/media.rs`:
```rust
//! Paths served over the `snapjaw://` scheme (see `frames.rs`). Frames and doc
//! pixels are raw RGBA (the page knows the size); thumbnails and history files are
//! PNG. Ids only: no file names or folders appear in these URLs.

use crate::session::{FRAME_SCHEME, parse_frame_path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Image,
    Thumb,
}

impl Part {
    fn as_str(self) -> &'static str {
        match self {
            Part::Image => "image",
            Part::Thumb => "thumb",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaPath {
    Frame { session: u64, monitor: u32 },
    Doc { id: u64, part: Part },
    History { id: i64, part: Part },
}

pub fn parse(path: &str) -> Option<MediaPath> {
    if let Some((session, monitor)) = parse_frame_path(path) {
        return Some(MediaPath::Frame { session, monitor });
    }
    let mut parts = path.trim_start_matches('/').split('/');
    let (kind, id, part) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let part = match part {
        "image" => Part::Image,
        "thumb" => Part::Thumb,
        _ => return None,
    };
    match kind {
        "doc" => Some(MediaPath::Doc {
            id: id.parse().ok()?,
            part,
        }),
        "history" => Some(MediaPath::History {
            id: id.parse().ok()?,
            part,
        }),
        _ => None,
    }
}

pub fn doc_path(id: u64, part: Part) -> String {
    format!("/doc/{id}/{}", part.as_str())
}

pub fn history_path(id: i64, part: Part) -> String {
    format!("/history/{id}/{}", part.as_str())
}

/// Windows' WebView2 serves custom schemes as `http://<scheme>.localhost/`.
pub fn url(windows_os: bool, path: &str) -> String {
    if windows_os {
        format!("http://{FRAME_SCHEME}.localhost{path}")
    } else {
        format!("{FRAME_SCHEME}://localhost{path}")
    }
}
```

Above the tests in `app/src/reveal.rs`:
```rust
//! Open a folder, reveal a file, or open a URL (macOS System Settings panes) with
//! the operating system's own tool. Paths are never logged.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Show the file selected in its folder.
    Select(PathBuf),
    /// Open a folder (or file) with the default app.
    Open(PathBuf),
    Url(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    MacOs,
    Windows,
    Linux,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Os::MacOs
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

pub fn command(os: Os, target: &Target) -> (&'static str, Vec<OsString>) {
    match (os, target) {
        (Os::MacOs, Target::Select(p)) => ("open", vec!["-R".into(), p.into()]),
        (Os::MacOs, Target::Open(p)) => ("open", vec![p.into()]),
        (Os::MacOs, Target::Url(u)) => ("open", vec![u.into()]),
        (Os::Windows, Target::Select(p)) => {
            let mut arg = OsString::from("/select,");
            arg.push(p);
            ("explorer", vec![arg])
        }
        (Os::Windows, Target::Open(p)) => ("explorer", vec![p.into()]),
        (Os::Windows, Target::Url(u)) => ("explorer", vec![u.into()]),
        // Linux file managers have no common "select" flag: open the folder.
        (Os::Linux, Target::Select(p)) => (
            "xdg-open",
            vec![p.parent().map_or_else(|| p.clone(), Path::to_path_buf).into()],
        ),
        (Os::Linux, Target::Open(p)) => ("xdg-open", vec![p.into()]),
        (Os::Linux, Target::Url(u)) => ("xdg-open", vec![u.into()]),
    }
}

pub fn run(target: &Target) -> std::io::Result<()> {
    let (program, args) = command(Os::current(), target);
    let mut child = std::process::Command::new(program).args(args).spawn()?;
    // Reap the helper so it does not linger as a zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
```

Above the tests in `app/src/output_files.rs`:
```rust
//! Files written from the editor: decode the PNG the editor sends, pick the format
//! from a chosen file name, and replace files without a half-written state.

use image::RgbaImage;
use snapjaw_core::output::ImageFormat;
use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const FILTERS: [(ImageFormat, &str, &[&str]); 3] = [
    (ImageFormat::Png, "PNG", &["png"]),
    (ImageFormat::Jpeg, "JPEG", &["jpg", "jpeg"]),
    (ImageFormat::Webp, "WebP", &["webp"]),
];

pub fn decode_png(bytes: &[u8]) -> image::ImageResult<RgbaImage> {
    Ok(image::load_from_memory_with_format(bytes, image::ImageFormat::Png)?.to_rgba8())
}

/// The format a file name asks for; an unknown or missing extension gets
/// `fallback`'s extension appended.
pub fn format_for_path(path: &Path, fallback: ImageFormat) -> (PathBuf, ImageFormat) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("png") => (path.to_path_buf(), ImageFormat::Png),
        Some("jpg" | "jpeg") => (path.to_path_buf(), ImageFormat::Jpeg),
        Some("webp") => (path.to_path_buf(), ImageFormat::Webp),
        _ => {
            let mut s = path.as_os_str().to_owned();
            s.push(".");
            s.push(fallback.extension());
            (PathBuf::from(s), fallback)
        }
    }
}

/// Save-dialog filters, the default format first.
pub fn save_filters(default: ImageFormat) -> Vec<(&'static str, &'static [&'static str])> {
    let first = FILTERS.iter().filter(|(f, _, _)| *f == default);
    let rest = FILTERS.iter().filter(|(f, _, _)| *f != default);
    first.chain(rest).map(|(_, n, e)| (*n, *e)).collect()
}

/// Write `bytes` to `path`, replacing an existing file only once the new data is
/// fully on disk (temp file in the same folder, then rename).
pub fn replace_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "no file name"))?;
    let mut tmp_name = OsString::from(".");
    tmp_name.push(name);
    tmp_name.push(".snapjaw-tmp");
    let tmp = path.with_file_name(tmp_name);
    let result = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
```

Above the test in `app/src/windows.rs`:
```rust
//! SnapJaw's regular windows (editor, history, settings, first run): one window
//! per label; opening one that is already open brings it to the front.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub struct Spec {
    pub page: &'static str,
    pub title: &'static str,
    /// Logical size.
    pub size: (f64, f64),
    pub min_size: (f64, f64),
}

pub const EDITOR: Spec = Spec {
    page: "editor.html",
    title: "SnapJaw Editor",
    size: (1100.0, 760.0),
    min_size: (640.0, 420.0),
};
pub const HISTORY: Spec = Spec {
    page: "history.html",
    title: "SnapJaw History",
    size: (980.0, 700.0),
    min_size: (560.0, 400.0),
};
pub const SETTINGS: Spec = Spec {
    page: "settings.html",
    title: "SnapJaw Settings",
    size: (860.0, 660.0),
    min_size: (680.0, 500.0),
};
pub const WELCOME: Spec = Spec {
    page: "welcome.html",
    title: "Welcome to SnapJaw",
    size: (560.0, 560.0),
    min_size: (480.0, 460.0),
};

pub const HISTORY_LABEL: &str = "history";
pub const SETTINGS_LABEL: &str = "settings";
pub const WELCOME_LABEL: &str = "welcome";

pub fn focus(window: &WebviewWindow) -> tauri::Result<()> {
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

/// Open (or focus) the window `label`. The flag is `true` when it was created now,
/// so the caller can attach its event handlers once.
pub fn open(app: &AppHandle, label: &str, spec: &Spec) -> tauri::Result<(WebviewWindow, bool)> {
    if let Some(window) = app.get_webview_window(label) {
        focus(&window)?;
        return Ok((window, false));
    }
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App(spec.page.into()))
        .title(spec.title)
        .inner_size(spec.size.0, spec.size.1)
        .min_inner_size(spec.min_size.0, spec.min_size.1)
        .center()
        .resizable(true)
        .focused(true)
        .build()?;
    focus(&window)?;
    Ok((window, true))
}
```

- [ ] **Step 4: Serve doc pixels and history files**

Replace the body of `app/src/frames.rs` from `fn response` to the end of the file with:
```rust
fn response(app: &AppHandle, path: &str) -> Response<Vec<u8>> {
    let body = match media::parse(path) {
        Some(MediaPath::Frame { session, monitor }) => {
            frame_rgba(app, session, monitor).map(|b| (b, RAW))
        }
        Some(MediaPath::Doc {
            id,
            part: Part::Image,
        }) => app
            .state::<Docs>()
            .image(id)
            .map(|img| (img.as_raw().clone(), RAW)),
        Some(MediaPath::Doc {
            id,
            part: Part::Thumb,
        }) => app.state::<Docs>().image(id).and_then(|img| {
            let fast = EncodeOptions {
                png_level: 1,
                ..EncodeOptions::default()
            };
            encode(&thumbnail(&img, THUMB_SIDE), &fast)
                .ok()
                .map(|b| (b, PNG))
        }),
        Some(MediaPath::History { id, part }) => history_file(app, id, part).map(|b| (b, PNG)),
        None => None,
    };
    let builder = Response::builder()
        // The pages' origin differs from this scheme's.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CACHE_CONTROL, "no-store");
    let built = match body {
        Some((bytes, content_type)) => builder
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, content_type)
            .body(bytes),
        None => builder.status(StatusCode::NOT_FOUND).body(Vec::new()),
    };
    built.unwrap_or_else(|_| Response::new(Vec::new()))
}

const RAW: &str = "application/octet-stream";
const PNG: &str = "image/png";

fn frame_rgba(app: &AppHandle, session_id: u64, monitor_id: u32) -> Option<Vec<u8>> {
    let state = app.state::<AppState>();
    let guard = lock(&state.session);
    let session = guard.as_ref().filter(|s| s.id == session_id)?;
    let frame = session
        .frames
        .frames
        .iter()
        .find(|f| f.monitor_id == monitor_id)?;
    Some(frame.image.as_raw().clone())
}

/// The stored PNG of a history item. The lock is released before reading the file.
fn history_file(app: &AppHandle, id: i64, part: Part) -> Option<Vec<u8>> {
    let path = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        let record = guard.as_ref()?.get(id).ok()??;
        match part {
            Part::Image => record.image_path,
            Part::Thumb => record.thumb_path,
        }
    };
    std::fs::read(path).ok()
}
```
and replace its `use` lines with:
```rust
use crate::deliver::THUMB_SIDE;
use crate::docs::Docs;
use crate::media::{self, MediaPath, Part};
use crate::state::{AppState, lock};
use snapjaw_core::output::{EncodeOptions, encode, thumbnail};
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{AppHandle, Manager, UriSchemeContext, UriSchemeResponder, Wry};
```
Update the module doc comment at the top of `frames.rs` to:
```rust
//! The `snapjaw://` scheme: frozen frames and open docs as raw RGBA, doc
//! thumbnails and history files as PNG (paths in `media.rs`).
```

In `app/src/lib.rs` `setup`, directly after `app.manage(AppState::new(paths, store, settings.clone(), history));` add:
```rust
    app.manage(docs::Docs::default());
```

- [ ] **Step 5: Turn on the command ACL**

Replace `app/build.rs` with:
```rust
include!("src/command_list.rs");

fn main() {
    // Each app command gets an `allow-<name>` permission; windows may only call
    // the commands their capability file grants.
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
```

Replace `app/capabilities/overlay.json` with:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "overlay",
  "description": "Capture overlays: events, focusing the overlay under the pointer, and the overlay's own commands.",
  "windows": ["overlay-*"],
  "permissions": [
    "core:event:default",
    "core:window:allow-set-focus",
    "allow-overlay-init",
    "allow-overlay-ready",
    "allow-overlay-finish",
    "allow-overlay-cancel"
  ]
}
```
`get_settings`, `save_settings` and `hotkey_status` stay ungranted until their windows exist, so temporarily add them to the overlay grant check exemption: in `acl_tests.rs`, change the second loop to skip them until Task 7 grants `get_settings` to the editor and 1c-ii Task 5 grants the other two to the settings window:
```rust
    // Granted by windows added later in plan 1c (removed from this list as they land).
    const NOT_YET_GRANTED: &[&str] = &["get_settings", "save_settings", "hotkey_status"];
    for command in COMMANDS {
        if NOT_YET_GRANTED.contains(command) {
            continue;
        }
        assert!(granted.contains(*command), "no window may call {command}");
    }
```

Append to the repository `.gitignore`:
```
# Generated by app/build.rs (Tauri app ACL)
app/permissions/autogenerated/
```

- [ ] **Step 6: Build and test**

```bash
pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
pnpm tauri build --debug --no-bundle
```
Expected: clean lint; new tests pass (`acl_tests` 2, `docs` 1, `media` 2, `reveal` 1, `output_files` 4, `windows` 1); the Tauri build accepts the capability (it validates `allow-overlay-*` against the generated permissions). If `tauri-build` reports a duplicate or unknown permission, stop and report the exact message.

- [ ] **Step 7: Commit**

```bash
git add .gitignore app/build.rs app/capabilities app/src
git commit -m "feat(app): Add command ACL, docs store, media paths and file helpers

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 3: UI foundation — pages, strings, theme, RTL guard, shared components

**Files:**
- Modify: `vite.config.ts`
- Create: `ui/src/lib/i18n/index.ts`, `ui/src/lib/i18n/common.en.ts`, `ui/src/lib/i18n/i18n.test.ts`, `ui/src/lib/theme.ts`, `ui/src/lib/theme.css`, `ui/src/lib/page.ts`, `ui/src/lib/images.ts`, `ui/src/lib/format.ts`, `ui/src/lib/format.test.ts`, `ui/src/lib/icons.ts`, `ui/src/lib/Icon.svelte`, `ui/src/lib/ConfirmDialog.svelte`, `ui/src/lib/settings-types.ts`, `ui/src/lib/node-shim.d.ts`, `ui/src/lib/logical-css.test.ts`

**Interfaces:**
- Produces (TS):
  - `i18n`: `t(key: StringKey, params?) -> string`, `format(text, params) -> string` (unknown `{x}` stays literal), `resolveLanguage(lang) -> 'en'`, `direction(lang) -> 'ltr' | 'rtl'`, `applyLocale(root, lang)`. Strings live in `ui/src/lib/i18n/<area>.en.ts` objects merged in `index.ts`; later tasks add `editor`, `preview`, `history`, `settings`, `welcome`.
  - `theme`: `ThemeSetting`, `applyTheme(root, theme)` (sets `data-theme`; `theme.css` maps `system` to `prefers-color-scheme`)
  - `page`: `boot(Component)` — imports `theme.css`, applies theme + language from `get_settings`, re-applies on the `settings:changed` event, mounts into `#app`
  - `images`: `loadRgba(url, width, height) -> Promise<HTMLCanvasElement>`, `loadPng(url) -> Promise<HTMLCanvasElement>` (both via `fetch`, so canvases stay exportable)
  - `format`: `formatBytes(n)`, `formatDateTime(ms, locale)`
  - `icons`: `IconName`, `ICONS`; `Icon.svelte` (`name`, `size`, `filled`)
  - `ConfirmDialog.svelte` (`open`, `title`, `message`, `confirmLabel`, `danger`, `checkboxLabel`, `onconfirm(checked)`, `oncancel()`)
  - `settings-types`: TS mirror of `snapjaw_core::settings::Settings` (snake_case JSON) and its enums, `HOTKEY_ACTIONS`, `CAPTURE_MODES`
- `vite.config.ts` builds one HTML page per entry of `pages`; each window task appends its page.

- [ ] **Step 1: Write the failing tests**

`ui/src/lib/i18n/i18n.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { direction, format, resolveLanguage, t } from './index';

describe('i18n', () => {
  it('looks up strings and fills placeholders', () => {
    expect(t('common.cancel')).toBe('Cancel');
    expect(format('{n} of {total}', { n: 2, total: 5 })).toBe('2 of 5');
    expect(format('{app}_{stamp}', { n: 1 })).toBe('{app}_{stamp}');
  });

  it('knows right-to-left languages', () => {
    expect(direction('he')).toBe('rtl');
    expect(direction('ar-EG')).toBe('rtl');
    expect(direction('en')).toBe('ltr');
  });

  it('falls back to English', () => {
    expect(resolveLanguage('fr')).toBe('en');
    expect(resolveLanguage('en')).toBe('en');
  });
});
```

`ui/src/lib/format.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { formatBytes } from './format';

describe('formatBytes', () => {
  it('picks a readable unit', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(1536)).toBe('1.5 KB');
    expect(formatBytes(10 * 1024 * 1024)).toBe('10 MB');
    expect(formatBytes(2048 * 1024 * 1024)).toBe('2.0 GB');
  });
});
```

`ui/src/lib/node-shim.d.ts`:
```ts
// Minimal types for the Node APIs the CSS guard test uses (no @types/node).
declare module 'node:fs' {
  export function readFileSync(path: string, encoding: 'utf8'): string;
  export function readdirSync(path: string, options: { recursive: true }): string[];
}
declare module 'node:url' {
  export function fileURLToPath(url: URL): string;
}
```

`ui/src/lib/logical-css.test.ts`:
```ts
import { readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

// RTL-ready layout (spec §4): window styles use logical properties only.
const SRC = fileURLToPath(new URL('..', import.meta.url));
const CHECKED = ['lib', 'editor', 'history', 'settings', 'preview', 'welcome'];
const PHYSICAL =
  /(?:margin|padding|border)-(?:left|right)\b|(?:^|[\s;{"'])(?:left|right)\s*:|text-align\s*:\s*(?:left|right)|float\s*:\s*(?:left|right)/m;

function styleFiles(): string[] {
  const out: string[] = [];
  for (const dir of CHECKED) {
    let entries: string[];
    try {
      entries = readdirSync(SRC + dir, { recursive: true });
    } catch {
      continue; // that window does not exist yet
    }
    for (const entry of entries) {
      if (entry.endsWith('.svelte') || entry.endsWith('.css')) out.push(`${dir}/${entry}`);
    }
  }
  return out;
}

describe('RTL-ready CSS', () => {
  it('uses logical properties only', () => {
    const offenders = styleFiles().filter((f) => PHYSICAL.test(readFileSync(SRC + f, 'utf8')));
    expect(offenders).toEqual([]);
  });

  it('catches physical properties', () => {
    for (const bad of ['margin-left: 4px', 'a { left: 0 }', 'text-align: right', 'padding-right:1px', 'border-left: 1px solid']) {
      expect(PHYSICAL.test(bad)).toBe(true);
    }
    for (const ok of ['margin-inline-start: 4px', 'inset-inline-start: 0', 'text-align: start', 'justify-content: flex-end']) {
      expect(PHYSICAL.test(ok)).toBe(false);
    }
  });
});
```

- [ ] **Step 2: Run and confirm they fail**

Run: `pnpm test`
Expected: the i18n and format suites fail to import (`./index`, `./format` missing); the CSS guard passes (no files yet).

- [ ] **Step 3: Strings, theme, formatting**

`ui/src/lib/i18n/common.en.ts`:
```ts
export const common = {
  'common.cancel': 'Cancel',
  'common.close': 'Close',
  'common.save': 'Save',
  'common.revert': 'Revert',
  'common.choose': 'Choose…',
  'common.clear': 'Clear',
  'common.delete': 'Delete',
  'common.open': 'Open',
  'common.copy': 'Copy',
  'common.loading': 'Loading…',
  'common.default': 'Default',
  'common.on': 'On',
  'common.off': 'Off',
  'common.later': 'Coming in a later version',
  'common.failed': 'Something went wrong: {reason}',
  'mode.region': 'Region',
  'mode.window': 'Window',
  'mode.screen': 'Screen',
  'mode.all_screens': 'All screens',
  'mode.multi': 'Multi-area',
  'mode.scrolling': 'Scrolling',
} as const;
```

`ui/src/lib/i18n/index.ts`:
```ts
// Externalised UI strings (spec §4: English only at launch, RTL-ready).
import { common } from './common.en';

const en = { ...common } as const;

export type StringKey = keyof typeof en;
export type Params = Record<string, string | number>;

const SUPPORTED = ['en'] as const;
const RTL = new Set(['ar', 'fa', 'he', 'ur']);

/** Replace `{name}` with `params.name`; unknown placeholders stay as written. */
export function format(text: string, params: Params): string {
  return text.replace(/\{(\w+)\}/g, (match, name: string) => (name in params ? String(params[name]) : match));
}

export function t(key: StringKey, params?: Params): string {
  const text: string = en[key];
  return params ? format(text, params) : text;
}

export function resolveLanguage(lang: string): (typeof SUPPORTED)[number] {
  return (SUPPORTED as readonly string[]).includes(lang) ? (lang as 'en') : 'en';
}

export function direction(lang: string): 'ltr' | 'rtl' {
  return RTL.has(lang.split('-')[0].toLowerCase()) ? 'rtl' : 'ltr';
}

export function applyLocale(root: HTMLElement, lang: string): void {
  const resolved = resolveLanguage(lang);
  root.lang = resolved;
  root.dir = direction(resolved);
}
```

`ui/src/lib/theme.ts`:
```ts
export type ThemeSetting = 'system' | 'light' | 'dark';

/** `theme.css` maps `system` to the OS preference. */
export function applyTheme(root: HTMLElement, theme: ThemeSetting): void {
  root.dataset.theme = theme;
}
```

`ui/src/lib/theme.css`:
```css
/* SnapJaw's shared look. Logical properties only (RTL-ready). */
:root {
  --bg: #f5f6f8;
  --surface: #ffffff;
  --surface-2: #eceef1;
  --surface-3: #e1e4e8;
  --border: #d5d9de;
  --text: #1b1f24;
  --text-muted: #5f6670;
  --accent: #0a66e4;
  --accent-soft: #0a66e41f;
  --accent-text: #ffffff;
  --danger: #cf2b31;
  --danger-soft: #cf2b311a;
  --warning: #a35a00;
  --warning-soft: #a35a001a;
  --ok: #23863b;
  --canvas: #d9dce1;
  --shadow: 0 10px 30px rgb(0 0 0 / 0.18);
  --radius: 8px;
  --radius-sm: 5px;
  --font: system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', sans-serif;
  color-scheme: light;
}

:root[data-theme='dark'] {
  --bg: #17191c;
  --surface: #1f2226;
  --surface-2: #272b30;
  --surface-3: #31363c;
  --border: #3a4047;
  --text: #e8eaed;
  --text-muted: #9aa1aa;
  --accent: #3b8cff;
  --accent-soft: #3b8cff29;
  --danger: #ff5c61;
  --danger-soft: #ff5c6122;
  --warning: #f0a648;
  --warning-soft: #f0a64822;
  --ok: #4cc26a;
  --canvas: #0f1113;
  --shadow: 0 10px 30px rgb(0 0 0 / 0.5);
  color-scheme: dark;
}

@media (prefers-color-scheme: dark) {
  :root[data-theme='system'] {
    --bg: #17191c;
    --surface: #1f2226;
    --surface-2: #272b30;
    --surface-3: #31363c;
    --border: #3a4047;
    --text: #e8eaed;
    --text-muted: #9aa1aa;
    --accent: #3b8cff;
    --accent-soft: #3b8cff29;
    --danger: #ff5c61;
    --danger-soft: #ff5c6122;
    --warning: #f0a648;
    --warning-soft: #f0a64822;
    --ok: #4cc26a;
    --canvas: #0f1113;
    --shadow: 0 10px 30px rgb(0 0 0 / 0.5);
    color-scheme: dark;
  }
}

*,
*::before,
*::after {
  box-sizing: border-box;
}

html,
body,
#app {
  margin: 0;
  block-size: 100%;
}

body {
  font: 13px/1.45 var(--font);
  color: var(--text);
  background: var(--bg);
  -webkit-font-smoothing: antialiased;
  user-select: none;
}

h1,
h2,
h3,
p {
  margin: 0;
}

h1 {
  font-size: 18px;
  font-weight: 600;
}

h2 {
  font-size: 15px;
  font-weight: 600;
}

h3 {
  font-size: 13px;
  font-weight: 600;
}

button,
input,
select,
textarea {
  font: inherit;
  color: inherit;
}

button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-block-size: 28px;
  padding-block: 4px;
  padding-inline: 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--surface);
  cursor: default;
}

button:hover:not(:disabled) {
  background: var(--surface-2);
}

button:disabled {
  opacity: 0.45;
}

button.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--accent-text);
}

button.primary:hover:not(:disabled) {
  background: var(--accent);
  filter: brightness(1.08);
}

button.danger {
  background: var(--danger);
  border-color: var(--danger);
  color: #ffffff;
}

button.danger:hover:not(:disabled) {
  background: var(--danger);
  filter: brightness(1.08);
}

button.ghost {
  border-color: transparent;
  background: transparent;
}

button.ghost:hover:not(:disabled) {
  background: var(--surface-2);
}

button.icon {
  padding-inline: 6px;
  min-inline-size: 30px;
}

button[aria-pressed='true'] {
  background: var(--accent-soft);
  border-color: var(--accent);
  color: var(--accent);
}

input[type='text'],
input[type='search'],
input[type='number'],
input[type='date'],
select,
textarea {
  min-block-size: 28px;
  padding-block: 4px;
  padding-inline: 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--surface);
  user-select: text;
}

textarea {
  resize: vertical;
}

input[type='checkbox'],
input[type='radio'],
input[type='range'] {
  accent-color: var(--accent);
  margin: 0;
}

:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}

.muted {
  color: var(--text-muted);
}

.error {
  color: var(--danger);
}

.badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding-block: 1px;
  padding-inline: 6px;
  border-radius: 999px;
  font-size: 11px;
  background: var(--surface-3);
  white-space: nowrap;
}

.badge.danger {
  background: var(--danger-soft);
  color: var(--danger);
}

.badge.warning {
  background: var(--warning-soft);
  color: var(--warning);
}

.badge.ok {
  color: var(--ok);
}
```

`ui/src/lib/format.ts`:
```ts
export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let value = bytes / 1024;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i += 1;
  }
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[i]}`;
}

export function formatDateTime(ms: number, locale = 'en'): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' }).format(new Date(ms));
}
```

- [ ] **Step 4: Page boot, images, settings types**

`ui/src/lib/settings-types.ts`:
```ts
// Mirror of snapjaw_core::settings::Settings as JSON (snake_case, like serde).

import type { ThemeSetting } from './theme';

export type HotkeyAction =
  | 'capture_region'
  | 'capture_window'
  | 'capture_screen'
  | 'capture_all_screens'
  | 'scrolling_capture'
  | 'ocr'
  | 'color_picker'
  | 'ruler'
  | 'pin_last'
  | 'open_last'
  | 'open_history';

export const HOTKEY_ACTIONS: HotkeyAction[] = [
  'capture_region',
  'capture_window',
  'capture_screen',
  'capture_all_screens',
  'scrolling_capture',
  'ocr',
  'color_picker',
  'ruler',
  'pin_last',
  'open_last',
  'open_history',
];

export type AfterCapture = 'open_editor' | 'instant' | 'copy_with_preview' | 'pin';
export type GapFill = 'black' | 'transparent' | 'white';
export type MultiLayout = 'keep_positions' | 'stack_vertical' | 'stack_grid';
export type ImageFormat = 'png' | 'jpeg' | 'webp';
export type OutputResolution = 'native' | 'standard';
export type CaptureMode = 'region' | 'window' | 'screen' | 'all_screens' | 'multi' | 'scrolling';

export const CAPTURE_MODES: CaptureMode[] = ['region', 'window', 'screen', 'all_screens', 'multi', 'scrolling'];

export interface HotkeyBinding {
  action: HotkeyAction;
  accelerator: string | null;
  delay_secs: number;
  freeze: boolean | null;
  after_capture: AfterCapture | null;
}

export interface Settings {
  version: number;
  general: {
    launch_at_login: boolean;
    show_tray_icon: boolean;
    theme: ThemeSetting;
    language: string;
  };
  capture: {
    freeze: boolean;
    pause_media: boolean;
    multi_capture: boolean;
    gap_fill: GapFill;
    multi_layout: MultiLayout;
    stack_padding: number;
    show_cursor: boolean;
    magnifier_zoom: number;
    screen_confirm: boolean;
  };
  hotkeys: HotkeyBinding[];
  output: {
    default_action: AfterCapture;
    copy_to_clipboard: boolean;
    save_to_file: boolean;
    save_folder: string | null;
    filename_pattern: string;
    format: ImageFormat;
    png_level: number;
    jpeg_quality: number;
    resolution: OutputResolution;
  };
  history: {
    enabled: boolean;
    location: string | null;
    max_age_days: number | null;
    max_size_mb: number | null;
  };
}
```

`ui/src/lib/page.ts`:
```ts
import './theme.css';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { mount, type Component } from 'svelte';
import { applyLocale } from './i18n';
import { applyTheme } from './theme';
import type { Settings } from './settings-types';

/** Mount a window's root component with the user's theme and language, and keep
 *  both in sync when settings change in another window. */
export async function boot(component: Component): Promise<void> {
  const root = document.documentElement;
  const apply = (s: Settings) => {
    applyTheme(root, s.general.theme);
    applyLocale(root, s.general.language);
  };
  applyTheme(root, 'system');
  applyLocale(root, 'en');
  try {
    apply(await invoke<Settings>('get_settings'));
  } catch {
    // Keep the defaults; the window still works.
  }
  void listen<Settings>('settings:changed', (e) => apply(e.payload));
  mount(component, { target: document.getElementById('app')! });
}
```

`ui/src/lib/images.ts`:
```ts
// Images for canvases. Always fetched (the scheme answers with CORS `*`), never
// drawn from <img>, so canvases that use them can still be exported.

export async function loadRgba(url: string, width: number, height: number): Promise<HTMLCanvasElement> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`image request failed (${response.status})`);
  const bytes = new Uint8ClampedArray(await response.arrayBuffer());
  if (bytes.length !== width * height * 4) throw new Error('image size does not match');
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  canvas.getContext('2d')!.putImageData(new ImageData(bytes, width, height), 0, 0);
  return canvas;
}

export async function loadPng(url: string): Promise<HTMLCanvasElement> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`image request failed (${response.status})`);
  const bitmap = await createImageBitmap(await response.blob());
  const canvas = document.createElement('canvas');
  canvas.width = bitmap.width;
  canvas.height = bitmap.height;
  canvas.getContext('2d')!.drawImage(bitmap, 0, 0);
  bitmap.close();
  return canvas;
}
```

- [ ] **Step 5: Icons and dialog**

`ui/src/lib/icons.ts`:
```ts
// SnapJaw's own 24×24 stroke icons (path data).
export const ICONS = {
  select: 'M6 3l12 8-5.5 1.3L10 18z',
  arrow: 'M5 19L19 5M19 5h-8M19 5v8',
  line: 'M5 19L19 5',
  rect: 'M4 6h16v12H4z',
  ellipse: 'M12 6c4.4 0 8 2.7 8 6s-3.6 6-8 6-8-2.7-8-6 3.6-6 8-6z',
  pen: 'M4 20l4-1L19 8l-3-3L5 16zM14 7l3 3',
  highlighter: 'M8 15l8-11 4 3-8 11zM8 15l-3 5h6l1-2M4 21h16',
  text: 'M5 5h14M12 5v14M9 19h6',
  step: 'M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16zM11 9l2-1v8',
  blur: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
  spotlight: 'M3 3h18v18H3zM12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8z',
  crop: 'M6 2v16h16M2 6h16v16',
  picker: 'M14 4l6 6-2 2-6-6zM12 6l-8 8v4h4l8-8',
  undo: 'M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3',
  redo: 'M15 14l5-5-5-5M20 9H10a6 6 0 0 0 0 12h3',
  copy: 'M8 8h12v12H8zM4 16V4h12',
  save: 'M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6',
  saveAs: 'M5 4h11l3 3v5M5 4v16h6M8 4v5h7V4M14 18h7M18 15l3 3-3 3',
  pin: 'M9 4h6l-1 6 3 3H7l3-3zM12 13v7',
  folder: 'M3 6h6l2 2h10v11H3z',
  trash: 'M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3',
  star: 'M12 3l2.8 5.9 6.2.8-4.6 4.3 1.2 6.2L12 17.3 6.4 20.2l1.2-6.2L3 9.7l6.2-.8z',
  zoomIn: 'M11 5a6 6 0 1 0 0 12a6 6 0 1 0 0-12zM20 20l-4.5-4.5M8 11h6M11 8v6',
  zoomOut: 'M11 5a6 6 0 1 0 0 12a6 6 0 1 0 0-12zM20 20l-4.5-4.5M8 11h6',
  fit: 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5',
  close: 'M6 6l12 12M18 6L6 18',
  panel: 'M3 4h18v16H3zM15 4v16',
  check: 'M5 12l5 5 9-10',
  search: 'M11 5a6 6 0 1 0 0 12a6 6 0 1 0 0-12zM20 20l-4.5-4.5',
  history: 'M4 12a8 8 0 1 0 2.3-5.7M4 4v4h4M12 8v4l3 2',
  settings: 'M12 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6zM12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1',
} as const;

export type IconName = keyof typeof ICONS;
```

`ui/src/lib/Icon.svelte`:
```svelte
<script lang="ts">
  import { ICONS, type IconName } from './icons';

  let { name, size = 18, filled = false }: { name: IconName; size?: number; filled?: boolean } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={filled ? 'currentColor' : 'none'}
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={ICONS[name]} />
</svg>
```

`ui/src/lib/ConfirmDialog.svelte`:
```svelte
<script lang="ts">
  import { t } from './i18n';

  let {
    open,
    title,
    message,
    confirmLabel,
    danger = false,
    checkboxLabel = null,
    onconfirm,
    oncancel,
  }: {
    open: boolean;
    title: string;
    message: string;
    confirmLabel: string;
    danger?: boolean;
    checkboxLabel?: string | null;
    onconfirm: (checked: boolean) => void;
    oncancel: () => void;
  } = $props();

  let checked = $state(false);
  let cancelButton = $state<HTMLButtonElement>();

  $effect(() => {
    if (open) {
      checked = false;
      queueMicrotask(() => cancelButton?.focus());
    }
  });

  function onKey(e: KeyboardEvent) {
    if (open && e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      oncancel();
    }
  }
</script>

<svelte:window onkeydowncapture={onKey} />

{#if open}
  <div class="backdrop">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="confirm-title" aria-describedby="confirm-message">
      <h2 id="confirm-title">{title}</h2>
      <p id="confirm-message">{message}</p>
      {#if checkboxLabel}
        <label class="check"><input type="checkbox" bind:checked /> {checkboxLabel}</label>
      {/if}
      <div class="buttons">
        <button bind:this={cancelButton} onclick={oncancel}>{t('common.cancel')}</button>
        <button class={danger ? 'danger' : 'primary'} onclick={() => onconfirm(checked)}>{confirmLabel}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgb(0 0 0 / 0.35);
    z-index: 100;
  }

  .dialog {
    display: grid;
    gap: 12px;
    inline-size: min(420px, calc(100vw - 48px));
    padding: 20px;
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: var(--shadow);
  }

  .check {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
```

- [ ] **Step 6: One HTML page per window in the Vite build**

Replace `vite.config.ts` with:
```ts
import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { fileURLToPath } from 'node:url';

// One HTML page per window. Each window task appends its page.
const pages = ['overlay'];

// Tauri serves `ui/dist` in release builds and this dev server in `tauri dev`.
export default defineConfig({
  root: 'ui',
  plugins: [svelte({ configFile: fileURLToPath(new URL('./svelte.config.js', import.meta.url)) })],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'es2022',
    rollupOptions: {
      input: Object.fromEntries(pages.map((p) => [p, fileURLToPath(new URL(`./ui/${p}.html`, import.meta.url))])),
    },
  },
  test: {
    include: ['src/**/*.test.ts'],
    environment: 'node',
  },
});
```

- [ ] **Step 7: Run and confirm everything passes**

```bash
pnpm check && pnpm test && pnpm build
```
Expected: no TypeScript errors; i18n (3), format (1) and CSS guard (2) tests pass along with the overlay tests; the build still emits `dist/overlay.html`.

- [ ] **Step 8: Commit**

```bash
git add vite.config.ts ui/src/lib
git commit -m "feat(ui): Add shared strings, theme, page boot and dialog for the app windows

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 4: Editor model — shapes, hit-testing, undo

**Files:**
- Create: `ui/src/editor/model/types.ts`, `ui/src/editor/model/shapes.ts`, `ui/src/editor/model/shapes.test.ts`, `ui/src/editor/model/hittest.ts`, `ui/src/editor/model/hittest.test.ts`, `ui/src/editor/model/undo.ts`, `ui/src/editor/model/undo.test.ts`

**Interfaces:**
- Produces (TS, all coordinates in **image pixels** of the capture):
  - `types.ts`: `Point`, `Box`, `Tool` (13 tools), `BlurMode`, `Style { color, width, fontSize, fill, blurMode }`, `Shape` (union: `arrow|line {a,b,color,width}`, `rect|ellipse {box,color,width,fill}`, `pen|highlighter {points,color,width}`, `text {box,text,color,fontSize}`, `step {at,color,radius}`, `blur {box,mode,block}`, `spotlight {box}`; every shape has `id`), `Doc { version: 1, width, height, shapes, crop: Box | null }` (this is the stored "annotations" JSON), `Handle`
  - `shapes.ts`: `emptyDoc`, `boxFromPoints`, `grow`, `nextId`, `bounds`, `translate`, `handlePoints`, `resize`, `addShape`, `replaceShape`, `removeShape`, `findShape`, `clampBox`, `setCrop`, `stepNumber` (1-based order among steps, so numbers close up after a delete), `isEmpty`, `serialize`, `parseDoc` (invalid or mismatched JSON → empty doc), `applyStyle`, `hasBox`/`isSegment`/`isStroke`, `stepRadius`
  - `hittest.ts`: `distToSegment`, `inBox`, `hitShape(shape, p, tol)`, `hitTest(doc, p, tol) -> id | null` (topmost first), `handleHit(shape, p, tol) -> Handle | null`
  - `undo.ts`: `History<T> { past, present, future }`, `start`, `commit` (same object = no-op), `undo`, `redo`, `canUndo`, `canRedo` — unlimited

- [ ] **Step 1: Write the failing tests**

`ui/src/editor/model/shapes.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import type { Shape } from './types';
import {
  addShape,
  applyStyle,
  bounds,
  boxFromPoints,
  clampBox,
  emptyDoc,
  handlePoints,
  isEmpty,
  nextId,
  parseDoc,
  removeShape,
  resize,
  serialize,
  setCrop,
  stepNumber,
  translate,
} from './shapes';

const rect: Shape = { id: 's1', kind: 'rect', box: { x: 10, y: 10, width: 20, height: 10 }, color: '#f00', width: 4, fill: false };
const arrow: Shape = { id: 's2', kind: 'arrow', a: { x: 0, y: 0 }, b: { x: 30, y: 40 }, color: '#f00', width: 2 };
const pen: Shape = { id: 's3', kind: 'pen', points: [{ x: 5, y: 5 }, { x: 15, y: 25 }], color: '#000', width: 2 };
const step = (id: string): Shape => ({ id, kind: 'step', at: { x: 50, y: 50 }, color: '#f00', radius: 12 });

describe('shapes', () => {
  it('normalises boxes from any drag direction', () => {
    expect(boxFromPoints({ x: 30, y: 40 }, { x: 10, y: 5 })).toEqual({ x: 10, y: 5, width: 20, height: 35 });
  });

  it('bounds include stroke width', () => {
    expect(bounds(rect)).toEqual({ x: 10, y: 10, width: 20, height: 10 });
    expect(bounds(pen)).toEqual({ x: 4, y: 4, width: 12, height: 22 });
    expect(bounds(step('s9'))).toEqual({ x: 38, y: 38, width: 24, height: 24 });
  });

  it('translates every kind', () => {
    expect(translate(rect, 5, -5)).toMatchObject({ box: { x: 15, y: 5 } });
    expect(translate(arrow, 1, 1)).toMatchObject({ a: { x: 1, y: 1 }, b: { x: 31, y: 41 } });
    expect(translate(pen, 0, 10)).toMatchObject({ points: [{ x: 5, y: 15 }, { x: 15, y: 35 }] });
    expect(translate(step('s4'), 2, 3)).toMatchObject({ at: { x: 52, y: 53 } });
  });

  it('resizes boxes from any handle and segments from their ends', () => {
    expect(resize(rect, 'se', { x: 50, y: 40 })).toMatchObject({ box: { x: 10, y: 10, width: 40, height: 30 } });
    expect(resize(rect, 'nw', { x: 40, y: 30 })).toMatchObject({ box: { x: 30, y: 20, width: 10, height: 10 } });
    expect(resize(rect, 'e', { x: 0, y: 999 })).toMatchObject({ box: { x: 0, y: 10, width: 10, height: 10 } });
    expect(resize(arrow, 'b', { x: 9, y: 9 })).toMatchObject({ b: { x: 9, y: 9 } });
    expect(handlePoints(rect)).toHaveLength(8);
    expect(handlePoints(arrow).map((h) => h.handle)).toEqual(['a', 'b']);
    expect(handlePoints(pen)).toEqual([]);
  });

  it('numbers steps by their order, closing gaps after a delete', () => {
    let doc = emptyDoc(100, 100);
    doc = addShape(doc, step('s1'));
    doc = addShape(doc, rect);
    doc = addShape(doc, step('s3'));
    doc = addShape(doc, step('s4'));
    expect([stepNumber(doc, 's1'), stepNumber(doc, 's3'), stepNumber(doc, 's4')]).toEqual([1, 2, 3]);
    doc = removeShape(doc, 's3');
    expect(stepNumber(doc, 's4')).toBe(2);
    expect(nextId(doc)).toBe('s5');
  });

  it('clamps the crop to the image and rounds it', () => {
    const doc = emptyDoc(100, 50);
    expect(clampBox({ x: -10.4, y: 20.6, width: 50, height: 100 }, doc)).toEqual({ x: 0, y: 21, width: 40, height: 29 });
    expect(clampBox({ x: 200, y: 0, width: 10, height: 10 }, doc)).toBeNull();
    expect(setCrop(doc, { x: 10, y: 10, width: 20, height: 20 }).crop).toEqual({ x: 10, y: 10, width: 20, height: 20 });
    expect(isEmpty(doc)).toBe(true);
    expect(isEmpty(setCrop(doc, { x: 10, y: 10, width: 20, height: 20 }))).toBe(false);
  });

  it('round-trips through JSON and rejects mismatched documents', () => {
    const doc = addShape(addShape(emptyDoc(100, 50), rect), arrow);
    expect(parseDoc(serialize(doc), 100, 50)).toEqual(doc);
    expect(parseDoc(serialize(doc), 200, 50)).toEqual(emptyDoc(200, 50));
    expect(parseDoc('{nope', 100, 50)).toEqual(emptyDoc(100, 50));
    expect(parseDoc(null, 100, 50)).toEqual(emptyDoc(100, 50));
    const junk = JSON.stringify({ ...doc, shapes: [rect, { id: 'x', kind: 'teleport' }, 42] });
    expect(parseDoc(junk, 100, 50).shapes).toEqual([rect]);
  });

  it('applies style changes that fit the shape', () => {
    expect(applyStyle(rect, { color: '#00f', fill: true, fontSize: 99 })).toMatchObject({ color: '#00f', fill: true, width: 4 });
    expect(applyStyle(arrow, { width: 8 })).toMatchObject({ width: 8 });
    expect(applyStyle(step('s1'), { fontSize: 40 })).toMatchObject({ radius: 30 });
    const blur: Shape = { id: 'b', kind: 'blur', box: { x: 0, y: 0, width: 5, height: 5 }, mode: 'pixelate', block: 12 };
    expect(applyStyle(blur, { blurMode: 'blur', color: '#fff' })).toEqual({ ...blur, mode: 'blur' });
  });
});
```

`ui/src/editor/model/hittest.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import type { Shape } from './types';
import { addShape, emptyDoc } from './shapes';
import { distToSegment, handleHit, hitShape, hitTest } from './hittest';

const outline: Shape = { id: 's1', kind: 'rect', box: { x: 10, y: 10, width: 100, height: 50 }, color: '#f00', width: 4, fill: false };
const filled: Shape = { ...outline, id: 's2', fill: true };
const ellipse: Shape = { id: 's3', kind: 'ellipse', box: { x: 0, y: 0, width: 100, height: 50 }, color: '#f00', width: 2, fill: false };
const line: Shape = { id: 's4', kind: 'line', a: { x: 0, y: 0 }, b: { x: 100, y: 0 }, color: '#f00', width: 4 };
const pen: Shape = { id: 's5', kind: 'pen', points: [{ x: 0, y: 0 }, { x: 0, y: 100 }, { x: 100, y: 100 }], color: '#f00', width: 2 };
const step: Shape = { id: 's6', kind: 'step', at: { x: 50, y: 50 }, color: '#f00', radius: 10 };

describe('hit-testing', () => {
  it('measures distance to a segment', () => {
    expect(distToSegment({ x: 50, y: 10 }, { x: 0, y: 0 }, { x: 100, y: 0 })).toBe(10);
    expect(distToSegment({ x: -3, y: 4 }, { x: 0, y: 0 }, { x: 100, y: 0 })).toBe(5);
    expect(distToSegment({ x: 3, y: 4 }, { x: 0, y: 0 }, { x: 0, y: 0 })).toBe(5);
  });

  it('outlined rectangles hit on the edge only, filled ones inside', () => {
    expect(hitShape(outline, { x: 10, y: 30 }, 2)).toBe(true);
    expect(hitShape(outline, { x: 60, y: 35 }, 2)).toBe(false);
    expect(hitShape(filled, { x: 60, y: 35 }, 2)).toBe(true);
  });

  it('ellipses hit near the outline', () => {
    expect(hitShape(ellipse, { x: 100, y: 25 }, 2)).toBe(true);
    expect(hitShape(ellipse, { x: 50, y: 25 }, 2)).toBe(false);
    expect(hitShape({ ...ellipse, fill: true }, { x: 50, y: 25 }, 2)).toBe(true);
  });

  it('lines, strokes and steps', () => {
    expect(hitShape(line, { x: 50, y: 3 }, 2)).toBe(true);
    expect(hitShape(line, { x: 50, y: 6 }, 2)).toBe(false);
    expect(hitShape(pen, { x: 50, y: 101 }, 2)).toBe(true);
    expect(hitShape(pen, { x: 50, y: 50 }, 2)).toBe(false);
    expect(hitShape(step, { x: 58, y: 50 }, 0)).toBe(true);
    expect(hitShape(step, { x: 70, y: 50 }, 2)).toBe(false);
  });

  it('returns the topmost shape', () => {
    const doc = addShape(addShape(emptyDoc(200, 200), filled), step);
    expect(hitTest(doc, { x: 50, y: 50 }, 2)).toBe('s6');
    expect(hitTest(doc, { x: 100, y: 20 }, 2)).toBe('s2');
    expect(hitTest(doc, { x: 190, y: 190 }, 2)).toBeNull();
  });

  it('finds resize handles', () => {
    expect(handleHit(outline, { x: 111, y: 61 }, 3)).toBe('se');
    expect(handleHit(outline, { x: 60, y: 9 }, 3)).toBe('n');
    expect(handleHit(outline, { x: 60, y: 35 }, 3)).toBeNull();
    expect(handleHit(line, { x: 99, y: 1 }, 3)).toBe('b');
  });
});
```

`ui/src/editor/model/undo.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { canRedo, canUndo, commit, redo, start, undo } from './undo';

describe('undo', () => {
  it('walks back and forth without limit', () => {
    let h = start(0);
    for (let i = 1; i <= 500; i += 1) h = commit(h, i);
    expect(h.present).toBe(500);
    for (let i = 0; i < 500; i += 1) h = undo(h);
    expect(h.present).toBe(0);
    expect(canUndo(h)).toBe(false);
    h = redo(redo(h));
    expect(h.present).toBe(2);
  });

  it('a new commit drops the redo branch', () => {
    let h = commit(commit(start('a'), 'b'), 'c');
    h = commit(undo(h), 'd');
    expect(h.present).toBe('d');
    expect(canRedo(h)).toBe(false);
    expect(undo(h).present).toBe('b');
  });

  it('ignores no-op commits and empty undo/redo', () => {
    const value = { x: 1 };
    const h = start(value);
    expect(commit(h, value)).toBe(h);
    expect(undo(h)).toBe(h);
    expect(redo(h)).toBe(h);
  });
});
```

- [ ] **Step 2: Run and confirm they fail**

Run: `pnpm test`
Expected: the three new suites fail to import.

- [ ] **Step 3: Implement**

`ui/src/editor/model/types.ts`:
```ts
// The editor's vector document. Coordinates are image pixels of the capture.
// `Doc` is what the history stores as `annotations` (JSON) for re-editing.

export interface Point {
  x: number;
  y: number;
}

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type Tool =
  | 'select'
  | 'arrow'
  | 'line'
  | 'rect'
  | 'ellipse'
  | 'pen'
  | 'highlighter'
  | 'text'
  | 'step'
  | 'blur'
  | 'spotlight'
  | 'crop'
  | 'picker';

export const TOOLS: Tool[] = [
  'select',
  'arrow',
  'line',
  'rect',
  'ellipse',
  'pen',
  'highlighter',
  'text',
  'step',
  'blur',
  'spotlight',
  'crop',
  'picker',
];

export type BlurMode = 'blur' | 'pixelate';

export interface Style {
  color: string;
  /** Stroke width in image pixels. */
  width: number;
  /** Text size in image pixels; also sizes step badges. */
  fontSize: number;
  fill: boolean;
  blurMode: BlurMode;
}

export type Shape =
  | { id: string; kind: 'arrow' | 'line'; a: Point; b: Point; color: string; width: number }
  | { id: string; kind: 'rect' | 'ellipse'; box: Box; color: string; width: number; fill: boolean }
  | { id: string; kind: 'pen' | 'highlighter'; points: Point[]; color: string; width: number }
  | { id: string; kind: 'text'; box: Box; text: string; color: string; fontSize: number }
  | { id: string; kind: 'step'; at: Point; color: string; radius: number }
  | { id: string; kind: 'blur'; box: Box; mode: BlurMode; block: number }
  | { id: string; kind: 'spotlight'; box: Box };

export type ShapeKind = Shape['kind'];

export const SHAPE_KINDS: ShapeKind[] = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter', 'text', 'step', 'blur', 'spotlight'];

export interface Doc {
  version: 1;
  width: number;
  height: number;
  /** Bottom to top. */
  shapes: Shape[];
  /** Output area; `null` = whole image. */
  crop: Box | null;
}

export type Handle = 'a' | 'b' | 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w';
```

`ui/src/editor/model/shapes.ts`:
```ts
import { SHAPE_KINDS, type Box, type Doc, type Handle, type Point, type Shape, type Style } from './types';

export type BoxShape = Extract<Shape, { box: Box }>;
export type SegmentShape = Extract<Shape, { a: Point }>;
export type StrokeShape = Extract<Shape, { points: Point[] }>;

export const hasBox = (s: Shape): s is BoxShape => 'box' in s;
export const isSegment = (s: Shape): s is SegmentShape => 'a' in s;
export const isStroke = (s: Shape): s is StrokeShape => 'points' in s;

/** Step badge radius for a text size. */
export const stepRadius = (fontSize: number): number => Math.round(fontSize * 0.75);

export function emptyDoc(width: number, height: number): Doc {
  return { version: 1, width, height, shapes: [], crop: null };
}

export function boxFromPoints(a: Point, b: Point): Box {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(b.x - a.x),
    height: Math.abs(b.y - a.y),
  };
}

export function grow(b: Box, d: number): Box {
  return { x: b.x - d, y: b.y - d, width: b.width + 2 * d, height: b.height + 2 * d };
}

/** `s<n>` with n one above the highest id in use. */
export function nextId(doc: Doc): string {
  let max = 0;
  for (const s of doc.shapes) {
    const n = Number(s.id.slice(1));
    if (Number.isFinite(n) && n > max) max = n;
  }
  return `s${max + 1}`;
}

export function bounds(s: Shape): Box {
  switch (s.kind) {
    case 'arrow':
    case 'line':
      return grow(boxFromPoints(s.a, s.b), s.width / 2);
    case 'pen':
    case 'highlighter': {
      const xs = s.points.map((p) => p.x);
      const ys = s.points.map((p) => p.y);
      const box = { x: Math.min(...xs), y: Math.min(...ys), width: Math.max(...xs) - Math.min(...xs), height: Math.max(...ys) - Math.min(...ys) };
      return grow(box, s.width / 2);
    }
    case 'step':
      return { x: s.at.x - s.radius, y: s.at.y - s.radius, width: s.radius * 2, height: s.radius * 2 };
    default:
      return s.box;
  }
}

export function translate(s: Shape, dx: number, dy: number): Shape {
  const move = (p: Point): Point => ({ x: p.x + dx, y: p.y + dy });
  if (isSegment(s)) return { ...s, a: move(s.a), b: move(s.b) };
  if (isStroke(s)) return { ...s, points: s.points.map(move) };
  if (s.kind === 'step') return { ...s, at: move(s.at) };
  return { ...s, box: { ...s.box, x: s.box.x + dx, y: s.box.y + dy } };
}

const BOX_HANDLES: Handle[] = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'];

function boxHandle(b: Box, h: Handle): Point {
  const x = h.includes('w') ? b.x : h.includes('e') ? b.x + b.width : b.x + b.width / 2;
  const y = h.includes('n') ? b.y : h.includes('s') ? b.y + b.height : b.y + b.height / 2;
  return { x, y };
}

/** Resize handles; text, steps and strokes only move. */
export function handlePoints(s: Shape): { handle: Handle; at: Point }[] {
  if (isSegment(s)) {
    return [
      { handle: 'a', at: s.a },
      { handle: 'b', at: s.b },
    ];
  }
  if (s.kind === 'rect' || s.kind === 'ellipse' || s.kind === 'blur' || s.kind === 'spotlight') {
    return BOX_HANDLES.map((handle) => ({ handle, at: boxHandle(s.box, handle) }));
  }
  return [];
}

export function resize(s: Shape, h: Handle, p: Point): Shape {
  if (isSegment(s)) {
    if (h === 'a') return { ...s, a: p };
    if (h === 'b') return { ...s, b: p };
    return s;
  }
  if (s.kind !== 'rect' && s.kind !== 'ellipse' && s.kind !== 'blur' && s.kind !== 'spotlight') return s;
  let x1 = s.box.x;
  let y1 = s.box.y;
  let x2 = s.box.x + s.box.width;
  let y2 = s.box.y + s.box.height;
  if (h.includes('w')) x1 = p.x;
  if (h.includes('e')) x2 = p.x;
  if (h.includes('n')) y1 = p.y;
  if (h.includes('s')) y2 = p.y;
  return { ...s, box: boxFromPoints({ x: x1, y: y1 }, { x: x2, y: y2 }) };
}

export const addShape = (doc: Doc, s: Shape): Doc => ({ ...doc, shapes: [...doc.shapes, s] });

export const replaceShape = (doc: Doc, s: Shape): Doc => ({
  ...doc,
  shapes: doc.shapes.map((x) => (x.id === s.id ? s : x)),
});

export const removeShape = (doc: Doc, id: string): Doc => ({
  ...doc,
  shapes: doc.shapes.filter((x) => x.id !== id),
});

export const findShape = (doc: Doc, id: string): Shape | undefined => doc.shapes.find((s) => s.id === id);

/** `b` limited to the image and rounded to whole pixels; `null` if nothing is left. */
export function clampBox(b: Box, doc: Doc): Box | null {
  const x1 = Math.max(0, Math.round(b.x));
  const y1 = Math.max(0, Math.round(b.y));
  const x2 = Math.min(doc.width, Math.round(b.x + b.width));
  const y2 = Math.min(doc.height, Math.round(b.y + b.height));
  return x2 > x1 && y2 > y1 ? { x: x1, y: y1, width: x2 - x1, height: y2 - y1 } : null;
}

export const setCrop = (doc: Doc, crop: Box | null): Doc => ({ ...doc, crop: crop && clampBox(crop, doc) });

/** 1-based position among the step badges, so numbers stay consecutive. */
export function stepNumber(doc: Doc, id: string): number {
  let n = 0;
  for (const s of doc.shapes) {
    if (s.kind !== 'step') continue;
    n += 1;
    if (s.id === id) return n;
  }
  return 0;
}

export const isEmpty = (doc: Doc): boolean => doc.shapes.length === 0 && doc.crop === null;

export const serialize = (doc: Doc): string => JSON.stringify(doc);

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null;
const isNum = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);
const isPoint = (v: unknown): boolean => isObject(v) && isNum(v.x) && isNum(v.y);
const isBox = (v: unknown): v is Box => isObject(v) && isNum(v.x) && isNum(v.y) && isNum(v.width) && isNum(v.height);

function isShape(v: unknown): v is Shape {
  if (!isObject(v) || typeof v.id !== 'string' || !SHAPE_KINDS.includes(v.kind as Shape['kind'])) return false;
  switch (v.kind) {
    case 'arrow':
    case 'line':
      return isPoint(v.a) && isPoint(v.b) && isNum(v.width);
    case 'pen':
    case 'highlighter':
      return Array.isArray(v.points) && v.points.length > 0 && v.points.every(isPoint) && isNum(v.width);
    case 'step':
      return isPoint(v.at) && isNum(v.radius);
    case 'text':
      return isBox(v.box) && typeof v.text === 'string' && isNum(v.fontSize);
    default:
      return isBox(v.box);
  }
}

/** A stored document for an image of `width`×`height`; anything unusable gives an empty one. */
export function parseDoc(json: string | null, width: number, height: number): Doc {
  if (!json) return emptyDoc(width, height);
  try {
    const v: unknown = JSON.parse(json);
    if (isObject(v) && v.version === 1 && v.width === width && v.height === height && Array.isArray(v.shapes)) {
      return { version: 1, width, height, shapes: v.shapes.filter(isShape), crop: isBox(v.crop) ? v.crop : null };
    }
  } catch {
    // fall through
  }
  return emptyDoc(width, height);
}

/** The parts of a style change that apply to `s`. Text boxes are re-measured by the caller. */
export function applyStyle(s: Shape, patch: Partial<Style>): Shape {
  switch (s.kind) {
    case 'arrow':
    case 'line':
    case 'pen':
    case 'highlighter':
      return { ...s, color: patch.color ?? s.color, width: patch.width ?? s.width };
    case 'rect':
    case 'ellipse':
      return { ...s, color: patch.color ?? s.color, width: patch.width ?? s.width, fill: patch.fill ?? s.fill };
    case 'text':
      return { ...s, color: patch.color ?? s.color, fontSize: patch.fontSize ?? s.fontSize };
    case 'step':
      return {
        ...s,
        color: patch.color ?? s.color,
        radius: patch.fontSize === undefined ? s.radius : stepRadius(patch.fontSize),
      };
    case 'blur':
      return { ...s, mode: patch.blurMode ?? s.mode };
    case 'spotlight':
      return s;
  }
}
```

`ui/src/editor/model/hittest.ts`:
```ts
import type { Box, Doc, Handle, Point, Shape } from './types';
import { grow, handlePoints } from './shapes';

export function distToSegment(p: Point, a: Point, b: Point): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len2 = dx * dx + dy * dy;
  const t = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2));
  return Math.hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy));
}

export const inBox = (b: Box, p: Point): boolean =>
  p.x >= b.x && p.x <= b.x + b.width && p.y >= b.y && p.y <= b.y + b.height;

export function hitShape(s: Shape, p: Point, tol: number): boolean {
  switch (s.kind) {
    case 'arrow':
    case 'line':
      return distToSegment(p, s.a, s.b) <= tol + s.width / 2;
    case 'pen':
    case 'highlighter': {
      const reach = tol + s.width / 2;
      if (s.points.length === 1) return Math.hypot(p.x - s.points[0].x, p.y - s.points[0].y) <= reach;
      for (let i = 1; i < s.points.length; i += 1) {
        if (distToSegment(p, s.points[i - 1], s.points[i]) <= reach) return true;
      }
      return false;
    }
    case 'rect': {
      if (s.fill) return inBox(grow(s.box, tol), p);
      const reach = tol + s.width / 2;
      const inner = grow(s.box, -reach);
      const inside = inner.width > 0 && inner.height > 0 && inBox(inner, p);
      return inBox(grow(s.box, reach), p) && !inside;
    }
    case 'ellipse': {
      const rx = s.box.width / 2;
      const ry = s.box.height / 2;
      const reach = tol + s.width / 2;
      if (rx === 0 || ry === 0) {
        const a = { x: s.box.x, y: s.box.y };
        const b = { x: s.box.x + s.box.width, y: s.box.y + s.box.height };
        return distToSegment(p, a, b) <= reach;
      }
      const d = Math.hypot((p.x - s.box.x - rx) / rx, (p.y - s.box.y - ry) / ry);
      if (s.fill && d <= 1) return true;
      return Math.abs(d - 1) * Math.min(rx, ry) <= reach;
    }
    case 'step':
      return Math.hypot(p.x - s.at.x, p.y - s.at.y) <= s.radius + tol;
    default:
      return inBox(grow(s.box, tol), p);
  }
}

/** Id of the topmost shape under `p`. */
export function hitTest(doc: Doc, p: Point, tol: number): string | null {
  for (let i = doc.shapes.length - 1; i >= 0; i -= 1) {
    if (hitShape(doc.shapes[i], p, tol)) return doc.shapes[i].id;
  }
  return null;
}

export function handleHit(s: Shape, p: Point, tol: number): Handle | null {
  for (const { handle, at } of handlePoints(s)) {
    if (Math.abs(p.x - at.x) <= tol && Math.abs(p.y - at.y) <= tol) return handle;
  }
  return null;
}
```

`ui/src/editor/model/undo.ts`:
```ts
// Unlimited undo/redo over immutable values (spec §4).

export interface History<T> {
  past: T[];
  present: T;
  future: T[];
}

export const start = <T>(present: T): History<T> => ({ past: [], present, future: [] });

export function commit<T>(h: History<T>, next: T): History<T> {
  if (next === h.present) return h;
  return { past: [...h.past, h.present], present: next, future: [] };
}

export function undo<T>(h: History<T>): History<T> {
  if (h.past.length === 0) return h;
  return { past: h.past.slice(0, -1), present: h.past[h.past.length - 1], future: [h.present, ...h.future] };
}

export function redo<T>(h: History<T>): History<T> {
  if (h.future.length === 0) return h;
  return { past: [...h.past, h.present], present: h.future[0], future: h.future.slice(1) };
}

export const canUndo = <T>(h: History<T>): boolean => h.past.length > 0;
export const canRedo = <T>(h: History<T>): boolean => h.future.length > 0;
```

- [ ] **Step 4: Run and confirm they pass**

Run: `pnpm check && pnpm test`
Expected: no TypeScript errors; `shapes` (8), `hittest` (6) and `undo` (3) pass.

- [ ] **Step 5: Commit**

```bash
git add ui/src/editor/model
git commit -m "feat(editor): Add the annotation shape model, hit-testing and undo

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 5: Editor interaction — viewport, keymap, style, gestures

**Files:**
- Create: `ui/src/editor/model/viewport.ts`, `viewport.test.ts`, `keymap.ts`, `keymap.test.ts`, `style.ts`, `style.test.ts`, `tools.ts`, `tools.test.ts` (all in `ui/src/editor/model/`)

**Interfaces:**
- Produces (TS):
  - `viewport.ts`: `View { zoom, panX, panY }` (screen CSS px = image px × zoom + pan), `MIN_ZOOM`, `MAX_ZOOM`, `clampZoom`, `fit(imgW, imgH, viewW, viewH, maxZoom, margin?)`, `centered(zoom, imgW, imgH, viewW, viewH)`, `toImage`, `toScreen`, `zoomAt(view, factor, sx, sy)` (keeps the point under the cursor fixed), `panBy`
  - `keymap.ts`: `KeyLike`, `Command`, `commandFor(e, isMac) -> Command | null`. Tools: V select, A arrow, L line, R rect, E ellipse, P pen, H highlighter, T text, N step, B blur, S spotlight, C crop, I picker. Primary (⌘ on macOS, Ctrl elsewhere) + Z undo, + Shift+Z redo, Ctrl+Y redo (not macOS), + C copy, + S save, + Shift+S save as, + = / − zoom, + 0 fit, + 1 actual size, + W close; Delete/Backspace delete; Esc escape.
  - `style.ts`: `PALETTE`, `defaultStyle(density)`, `widthOptions(density)`, `fontOptions(density)`, `blurBlock(width)`, `HIGHLIGHTER_FACTOR`, `LINE_HEIGHT`, `FONT_FAMILY`, `fontFor(size)`, `layoutText(text, fontSize, measure)`, `toHex(r, g, b)`
  - `tools.ts`: `Gesture` (`idle | create | move | resize | crop`), `IDLE`, `MIN_DRAG`, `begin(doc, tool, style, p, selected, tol) -> { gesture, selected, doc? }` (select: handle → resize, shape → move, empty → deselect; step: adds a badge at once; text/picker: handled by the UI), `drag(g, p, shift)` (Shift: 45° lines, square boxes), `end(doc, g) -> { doc, selected } | null` (too-small drafts are dropped), `preview(doc, g) -> Doc` (what to draw mid-gesture), `snap45`, `square`

- [ ] **Step 1: Write the failing tests**

`ui/src/editor/model/viewport.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { MAX_ZOOM, centered, fit, panBy, toImage, toScreen, zoomAt } from './viewport';

describe('viewport', () => {
  it('fits and centres, never above maxZoom', () => {
    const v = fit(2000, 1000, 1048, 1048, 1);
    expect(v.zoom).toBeCloseTo(0.5);
    expect(v.panX).toBeCloseTo(24);
    expect(v.panY).toBeCloseTo(274);
    expect(fit(100, 100, 1000, 1000, 0.5).zoom).toBe(0.5);
  });

  it('maps both ways', () => {
    const v = { zoom: 2, panX: 10, panY: -20 };
    expect(toScreen(v, 5, 5)).toEqual({ x: 20, y: -10 });
    expect(toImage(v, 20, -10)).toEqual({ x: 5, y: 5 });
  });

  it('zooms around the cursor and clamps', () => {
    const v = { zoom: 1, panX: 0, panY: 0 };
    const z = zoomAt(v, 2, 100, 50);
    expect(toImage(z, 100, 50)).toEqual(toImage(v, 100, 50));
    expect(z.zoom).toBe(2);
    expect(zoomAt({ zoom: MAX_ZOOM, panX: 0, panY: 0 }, 2, 0, 0).zoom).toBe(MAX_ZOOM);
  });

  it('centres at a given zoom and pans', () => {
    expect(centered(1, 100, 50, 300, 150)).toEqual({ zoom: 1, panX: 100, panY: 50 });
    expect(panBy({ zoom: 1, panX: 1, panY: 2 }, 3, 4)).toEqual({ zoom: 1, panX: 4, panY: 6 });
  });
});
```

`ui/src/editor/model/keymap.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { commandFor, type KeyLike } from './keymap';

const key = (code: string, mods: Partial<KeyLike> = {}): KeyLike => ({
  key: mods.key ?? '',
  code,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  ...mods,
});

describe('keymap', () => {
  it('maps single letters to tools', () => {
    expect(commandFor(key('KeyA'), true)).toEqual({ kind: 'tool', tool: 'arrow' });
    expect(commandFor(key('KeyN'), false)).toEqual({ kind: 'tool', tool: 'step' });
    expect(commandFor(key('KeyQ'), false)).toBeNull();
    expect(commandFor(key('KeyA', { shiftKey: true }), false)).toBeNull();
  });

  it('uses Cmd on macOS and Ctrl elsewhere', () => {
    expect(commandFor(key('KeyZ', { metaKey: true }), true)).toEqual({ kind: 'undo' });
    expect(commandFor(key('KeyZ', { ctrlKey: true }), true)).toBeNull();
    expect(commandFor(key('KeyZ', { ctrlKey: true, shiftKey: true }), false)).toEqual({ kind: 'redo' });
    expect(commandFor(key('KeyY', { ctrlKey: true }), false)).toEqual({ kind: 'redo' });
    expect(commandFor(key('KeyY', { metaKey: true }), true)).toBeNull();
    expect(commandFor(key('KeyS', { ctrlKey: true, shiftKey: true }), false)).toEqual({ kind: 'saveAs' });
    expect(commandFor(key('KeyC', { metaKey: true }), true)).toEqual({ kind: 'copy' });
    expect(commandFor(key('Digit0', { metaKey: true }), true)).toEqual({ kind: 'zoomFit' });
  });

  it('handles delete and escape', () => {
    expect(commandFor(key('Backspace', { key: 'Backspace' }), true)).toEqual({ kind: 'delete' });
    expect(commandFor(key('Escape', { key: 'Escape' }), false)).toEqual({ kind: 'escape' });
  });
});
```

`ui/src/editor/model/style.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { defaultStyle, fontOptions, layoutText, toHex, widthOptions } from './style';

describe('style', () => {
  it('scales defaults with screen density', () => {
    expect(defaultStyle(1)).toMatchObject({ width: 3, fontSize: 20, fill: false, blurMode: 'pixelate' });
    expect(defaultStyle(2)).toMatchObject({ width: 6, fontSize: 40 });
    expect(defaultStyle(9).width).toBe(12);
    expect(widthOptions(2)).toEqual([2, 4, 6, 10, 16]);
    expect(fontOptions(1)).toEqual([14, 20, 28, 40, 56]);
  });

  it('lays out multi-line text', () => {
    const lay = layoutText('ab\nabcd', 20, (line) => line.length * 10);
    expect(lay).toEqual({ lines: ['ab', 'abcd'], width: 40, height: 50, lineHeight: 25 });
  });

  it('formats colours as hex', () => {
    expect(toHex(255, 0, 16)).toBe('#ff0010');
  });
});
```

`ui/src/editor/model/tools.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import type { Shape, Style } from './types';
import { addShape, emptyDoc, findShape } from './shapes';
import { IDLE, begin, drag, end, preview, snap45, square } from './tools';

const style: Style = { color: '#e5484d', width: 4, fontSize: 20, fill: false, blurMode: 'pixelate' };
const rect: Shape = { id: 's1', kind: 'rect', box: { x: 10, y: 10, width: 40, height: 40 }, color: '#000', width: 4, fill: true };

describe('gestures', () => {
  it('draws a rectangle and drops tiny drafts', () => {
    const doc = emptyDoc(200, 200);
    const b = begin(doc, 'rect', style, { x: 10, y: 10 }, null, 2);
    const g = drag(b.gesture, { x: 60, y: 30 }, false);
    expect(preview(doc, g).shapes).toHaveLength(1);
    const done = end(doc, g)!;
    expect(done.doc.shapes[0]).toMatchObject({ kind: 'rect', box: { x: 10, y: 10, width: 50, height: 20 }, color: '#e5484d' });
    expect(done.selected).toBe('s1');
    const tiny = drag(begin(doc, 'rect', style, { x: 10, y: 10 }, null, 2).gesture, { x: 11, y: 11 }, false);
    expect(end(doc, tiny)).toBeNull();
  });

  it('shift keeps squares and 45° lines', () => {
    expect(square({ x: 0, y: 0 }, { x: 30, y: -10 })).toEqual({ x: 30, y: -30 });
    const p = snap45({ x: 0, y: 0 }, { x: 100, y: 90 });
    expect(p.x).toBeCloseTo(p.y);
    const doc = emptyDoc(200, 200);
    const g = drag(begin(doc, 'line', style, { x: 0, y: 0 }, null, 2).gesture, { x: 100, y: 3 }, true);
    expect(end(doc, g)!.doc.shapes[0]).toMatchObject({ b: { y: 0 } });
  });

  it('pen collects points; highlighter is wider', () => {
    const doc = emptyDoc(200, 200);
    let g = begin(doc, 'highlighter', style, { x: 0, y: 0 }, null, 2).gesture;
    g = drag(g, { x: 5, y: 5 }, false);
    g = drag(g, { x: 9, y: 2 }, false);
    const shape = end(doc, g)!.doc.shapes[0];
    expect(shape).toMatchObject({ kind: 'highlighter', width: 20 });
    expect(shape.kind === 'highlighter' && shape.points).toHaveLength(3);
  });

  it('select moves the shape under the pointer and resizes by handles', () => {
    const doc = addShape(emptyDoc(200, 200), rect);
    const moving = begin(doc, 'select', style, { x: 20, y: 20 }, null, 2);
    expect(moving.selected).toBe('s1');
    const moved = end(doc, drag(moving.gesture, { x: 30, y: 25 }, false))!;
    expect(findShape(moved.doc, 's1')).toMatchObject({ box: { x: 20, y: 15 } });

    const resizing = begin(doc, 'select', style, { x: 50, y: 50 }, 's1', 2);
    expect(resizing.gesture.kind).toBe('resize');
    const resized = end(doc, drag(resizing.gesture, { x: 90, y: 70 }, false))!;
    expect(findShape(resized.doc, 's1')).toMatchObject({ box: { width: 80, height: 60 } });

    expect(begin(doc, 'select', style, { x: 150, y: 150 }, 's1', 2)).toEqual({ gesture: IDLE, selected: null });
    expect(end(doc, moving.gesture)).toBeNull(); // a click without moving changes nothing
  });

  it('step badges are added on click', () => {
    const r = begin(emptyDoc(100, 100), 'step', style, { x: 40, y: 40 }, null, 2);
    expect(r.doc!.shapes[0]).toMatchObject({ kind: 'step', at: { x: 40, y: 40 }, radius: 15 });
    expect(r.gesture).toEqual(IDLE);
  });

  it('crop drags set the document crop', () => {
    const doc = emptyDoc(100, 100);
    const g = drag(begin(doc, 'crop', style, { x: 10, y: 10 }, null, 2).gesture, { x: 60.4, y: 200 }, false);
    expect(end(doc, g)!.doc.crop).toEqual({ x: 10, y: 10, width: 50, height: 90 });
  });
});
```

- [ ] **Step 2: Run and confirm they fail**

Run: `pnpm test`
Expected: the four new suites fail to import.

- [ ] **Step 3: Implement**

`ui/src/editor/model/viewport.ts`:
```ts
import type { Point } from './types';

/** Screen (CSS px, relative to the canvas) = image px × zoom + pan. */
export interface View {
  zoom: number;
  panX: number;
  panY: number;
}

export const MIN_ZOOM = 0.05;
export const MAX_ZOOM = 32;

export const clampZoom = (z: number): number => Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));

/** Whole image visible and centred; never larger than `maxZoom`. */
export function fit(imgW: number, imgH: number, viewW: number, viewH: number, maxZoom: number, margin = 24): View {
  const availW = Math.max(1, viewW - 2 * margin);
  const availH = Math.max(1, viewH - 2 * margin);
  const zoom = clampZoom(Math.min(availW / imgW, availH / imgH, maxZoom));
  return centered(zoom, imgW, imgH, viewW, viewH);
}

export function centered(zoom: number, imgW: number, imgH: number, viewW: number, viewH: number): View {
  return { zoom, panX: (viewW - imgW * zoom) / 2, panY: (viewH - imgH * zoom) / 2 };
}

export const toImage = (v: View, sx: number, sy: number): Point => ({
  x: (sx - v.panX) / v.zoom,
  y: (sy - v.panY) / v.zoom,
});

export const toScreen = (v: View, ix: number, iy: number): Point => ({
  x: ix * v.zoom + v.panX,
  y: iy * v.zoom + v.panY,
});

/** Zoom by `factor`, keeping the image point under (sx, sy) where it is. */
export function zoomAt(v: View, factor: number, sx: number, sy: number): View {
  const zoom = clampZoom(v.zoom * factor);
  const k = zoom / v.zoom;
  return { zoom, panX: sx - (sx - v.panX) * k, panY: sy - (sy - v.panY) * k };
}

export const panBy = (v: View, dx: number, dy: number): View => ({ ...v, panX: v.panX + dx, panY: v.panY + dy });
```

`ui/src/editor/model/keymap.ts`:
```ts
import type { Tool } from './types';

export interface KeyLike {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
}

export type Command =
  | { kind: 'tool'; tool: Tool }
  | {
      kind:
        | 'undo'
        | 'redo'
        | 'copy'
        | 'save'
        | 'saveAs'
        | 'delete'
        | 'zoomIn'
        | 'zoomOut'
        | 'zoomFit'
        | 'zoomActual'
        | 'escape'
        | 'close';
    };

/** Physical keys (`code`), so layouts and Option-combinations do not matter. */
export const TOOL_KEYS: Record<string, Tool> = {
  KeyV: 'select',
  KeyA: 'arrow',
  KeyL: 'line',
  KeyR: 'rect',
  KeyE: 'ellipse',
  KeyP: 'pen',
  KeyH: 'highlighter',
  KeyT: 'text',
  KeyN: 'step',
  KeyB: 'blur',
  KeyS: 'spotlight',
  KeyC: 'crop',
  KeyI: 'picker',
};

export function commandFor(e: KeyLike, isMac: boolean): Command | null {
  const primary = isMac ? e.metaKey : e.ctrlKey;
  const other = isMac ? e.ctrlKey : e.metaKey;
  if (primary && !e.altKey && !other) {
    switch (e.code) {
      case 'KeyZ':
        return { kind: e.shiftKey ? 'redo' : 'undo' };
      case 'KeyY':
        return isMac ? null : { kind: 'redo' };
      case 'KeyC':
        return e.shiftKey ? null : { kind: 'copy' };
      case 'KeyS':
        return { kind: e.shiftKey ? 'saveAs' : 'save' };
      case 'Equal':
      case 'NumpadAdd':
        return { kind: 'zoomIn' };
      case 'Minus':
      case 'NumpadSubtract':
        return { kind: 'zoomOut' };
      case 'Digit0':
        return { kind: 'zoomFit' };
      case 'Digit1':
        return { kind: 'zoomActual' };
      case 'KeyW':
        return { kind: 'close' };
      default:
        return null;
    }
  }
  if (e.metaKey || e.ctrlKey || e.altKey) return null;
  if (e.key === 'Escape') return { kind: 'escape' };
  if (e.key === 'Delete' || e.key === 'Backspace') return { kind: 'delete' };
  if (e.shiftKey) return null;
  const tool = TOOL_KEYS[e.code];
  return tool ? { kind: 'tool', tool } : null;
}
```

`ui/src/editor/model/style.ts`:
```ts
import type { Style } from './types';

export const PALETTE = ['#e5484d', '#f76b15', '#ffc53d', '#46a758', '#0090ff', '#8e4ec6', '#ffffff', '#1c2024'];

/** The highlighter is this many times the stroke width. */
export const HIGHLIGHTER_FACTOR = 5;
export const LINE_HEIGHT = 1.25;
export const FONT_FAMILY = 'system-ui, -apple-system, "Segoe UI", Roboto, sans-serif';

const scale = (density: number): number => Math.max(1, Math.min(4, density));

/** Defaults in image pixels; `density` ≈ image pixels per screen point. */
export function defaultStyle(density: number): Style {
  const d = scale(density);
  return { color: PALETTE[0], width: Math.round(3 * d), fontSize: Math.round(20 * d), fill: false, blurMode: 'pixelate' };
}

export const widthOptions = (density: number): number[] => [1, 2, 3, 5, 8].map((w) => Math.round(w * scale(density)));
export const fontOptions = (density: number): number[] => [14, 20, 28, 40, 56].map((f) => Math.round(f * scale(density)));

/** Pixel block size of a new blur area. */
export const blurBlock = (width: number): number => Math.max(6, width * 4);

export const fontFor = (size: number): string => `600 ${size}px ${FONT_FAMILY}`;

export interface TextLayout {
  lines: string[];
  width: number;
  height: number;
  lineHeight: number;
}

export function layoutText(text: string, fontSize: number, measure: (line: string) => number): TextLayout {
  const lines = text.split('\n');
  const lineHeight = fontSize * LINE_HEIGHT;
  const width = Math.max(1, ...lines.map(measure));
  return { lines, width: Math.ceil(width), height: Math.ceil(lines.length * lineHeight), lineHeight };
}

export function toHex(r: number, g: number, b: number): string {
  return `#${[r, g, b].map((v) => v.toString(16).padStart(2, '0')).join('')}`;
}
```

`ui/src/editor/model/tools.ts`:
```ts
// Pointer gestures as pure state transitions: begin → drag* → end.

import type { Box, Doc, Handle, Point, Shape, Style, Tool } from './types';
import { addShape, boxFromPoints, findShape, hasBox, isSegment, isStroke, nextId, replaceShape, resize, setCrop, stepRadius, translate } from './shapes';
import { handleHit, hitTest } from './hittest';
import { HIGHLIGHTER_FACTOR, blurBlock } from './style';

export type Gesture =
  | { kind: 'idle' }
  | { kind: 'create'; start: Point; shape: Shape }
  | { kind: 'move'; start: Point; base: Shape; shape: Shape }
  | { kind: 'resize'; handle: Handle; base: Shape; shape: Shape }
  | { kind: 'crop'; start: Point; box: Box };

export const IDLE: Gesture = { kind: 'idle' };

/** Smaller drafts (image px) are treated as stray clicks. */
export const MIN_DRAG = 2;

export interface Begin {
  gesture: Gesture;
  selected: string | null;
  /** Set when the press itself changed the document (step badges). */
  doc?: Doc;
}

export function begin(doc: Doc, tool: Tool, style: Style, p: Point, selected: string | null, tol: number): Begin {
  switch (tool) {
    case 'select': {
      const current = selected ? findShape(doc, selected) : undefined;
      const handle = current ? handleHit(current, p, tol) : null;
      if (current && handle) return { gesture: { kind: 'resize', handle, base: current, shape: current }, selected };
      const id = hitTest(doc, p, tol);
      const base = id ? findShape(doc, id) : undefined;
      if (!id || !base) return { gesture: IDLE, selected: null };
      return { gesture: { kind: 'move', start: p, base, shape: base }, selected: id };
    }
    case 'step': {
      const shape: Shape = { id: nextId(doc), kind: 'step', at: p, color: style.color, radius: stepRadius(style.fontSize) };
      return { gesture: IDLE, selected: shape.id, doc: addShape(doc, shape) };
    }
    case 'crop':
      return { gesture: { kind: 'crop', start: p, box: { x: p.x, y: p.y, width: 0, height: 0 } }, selected: null };
    case 'text':
    case 'picker':
      return { gesture: IDLE, selected };
    default:
      return { gesture: { kind: 'create', start: p, shape: draft(doc, tool, style, p) }, selected: null };
  }
}

function draft(doc: Doc, tool: Tool, style: Style, p: Point): Shape {
  const id = nextId(doc);
  const box = { x: p.x, y: p.y, width: 0, height: 0 };
  switch (tool) {
    case 'arrow':
    case 'line':
      return { id, kind: tool, a: p, b: p, color: style.color, width: style.width };
    case 'rect':
    case 'ellipse':
      return { id, kind: tool, box, color: style.color, width: style.width, fill: style.fill };
    case 'pen':
      return { id, kind: 'pen', points: [p], color: style.color, width: style.width };
    case 'highlighter':
      return { id, kind: 'highlighter', points: [p], color: style.color, width: style.width * HIGHLIGHTER_FACTOR };
    case 'blur':
      return { id, kind: 'blur', box, mode: style.blurMode, block: blurBlock(style.width) };
    case 'spotlight':
      return { id, kind: 'spotlight', box };
    default:
      throw new Error(`the ${tool} tool does not draw shapes`);
  }
}

/** Snap `p` so the line from `a` runs at a multiple of 45°. */
export function snap45(a: Point, p: Point): Point {
  const len = Math.hypot(p.x - a.x, p.y - a.y);
  const step = Math.PI / 4;
  const angle = Math.round(Math.atan2(p.y - a.y, p.x - a.x) / step) * step;
  return { x: a.x + len * Math.cos(angle), y: a.y + len * Math.sin(angle) };
}

/** Corner opposite `a` for a square towards `p`. */
export function square(a: Point, p: Point): Point {
  const dx = p.x - a.x;
  const dy = p.y - a.y;
  const side = Math.max(Math.abs(dx), Math.abs(dy));
  return { x: a.x + Math.sign(dx || 1) * side, y: a.y + Math.sign(dy || 1) * side };
}

function extend(s: Shape, start: Point, p: Point, shift: boolean): Shape {
  if (isSegment(s)) return { ...s, b: shift ? snap45(start, p) : p };
  if (isStroke(s)) return { ...s, points: [...s.points, p] };
  if (hasBox(s)) return { ...s, box: boxFromPoints(start, shift ? square(start, p) : p) };
  return s;
}

export function drag(g: Gesture, p: Point, shift: boolean): Gesture {
  switch (g.kind) {
    case 'create':
      return { ...g, shape: extend(g.shape, g.start, p, shift) };
    case 'move':
      return { ...g, shape: translate(g.base, p.x - g.start.x, p.y - g.start.y) };
    case 'resize':
      return { ...g, shape: resize(g.base, g.handle, p) };
    case 'crop':
      return { ...g, box: boxFromPoints(g.start, shift ? square(g.start, p) : p) };
    default:
      return g;
  }
}

function tooSmall(s: Shape): boolean {
  if (isSegment(s)) return Math.hypot(s.b.x - s.a.x, s.b.y - s.a.y) < MIN_DRAG;
  if (isStroke(s)) return s.points.length < 2;
  if (hasBox(s)) return s.box.width < MIN_DRAG || s.box.height < MIN_DRAG;
  return false;
}

export function end(doc: Doc, g: Gesture): { doc: Doc; selected: string | null } | null {
  switch (g.kind) {
    case 'create':
      return tooSmall(g.shape) ? null : { doc: addShape(doc, g.shape), selected: g.shape.id };
    case 'move':
    case 'resize':
      return g.shape === g.base ? null : { doc: replaceShape(doc, g.shape), selected: g.shape.id };
    case 'crop':
      if (g.box.width < MIN_DRAG || g.box.height < MIN_DRAG) return null;
      return { doc: setCrop(doc, g.box), selected: null };
    default:
      return null;
  }
}

/** The document as it should look while the gesture is in progress. */
export function preview(doc: Doc, g: Gesture): Doc {
  switch (g.kind) {
    case 'create':
      return addShape(doc, g.shape);
    case 'move':
    case 'resize':
      return replaceShape(doc, g.shape);
    default:
      return doc;
  }
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `pnpm check && pnpm test`
Expected: no TypeScript errors; `viewport` (4), `keymap` (3), `style` (3), `tools` (6) pass.

- [ ] **Step 5: Commit**

```bash
git add ui/src/editor/model
git commit -m "feat(editor): Add viewport, keyboard map, styles and pointer gestures

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 6: Rendering and flattening

**Files:**
- Create: `ui/src/editor/render.ts`, `ui/src/editor/render.test.ts`, `ui/src/editor/flatten.ts`

**Interfaces:**
- Produces (TS):
  - Pure, tested: `arrowGeometry(a, b, width) -> { shaftEnd, head: [tip, left, right] }`, `intersect(a, b) -> Box | null`, `complementRects(outer, holes) -> Box[]` (the area outside every hole as non-overlapping rectangles; used for spotlight dimming and crop shading), `blurPlan(box, block, mode) -> { sw, sh, smooth }`, `layers(doc) -> { blurs, spotlights, marks }`, `outputBox(doc)`
  - Canvas 2D (checked in the owner run): `drawAnnotations(ctx, base, doc, scratch)` in image coordinates — order: blur/pixelate areas (sampling the **original capture**, so a blur always hides the screenshot underneath), then one spotlight dim layer, then every other shape bottom to top; `drawCropShade(ctx, doc, crop, zoom)`; `drawSelection(ctx, shape, view)` in CSS pixels
  - `flatten.ts`: `flattenPng(doc, base) -> Promise<Uint8Array>` — draws at the capture's native size on an offscreen canvas, applies the crop, returns PNG bytes

- [ ] **Step 1: Write the failing tests**

`ui/src/editor/render.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import type { Box, Shape } from './model/types';
import { addShape, emptyDoc, setCrop } from './model/shapes';
import { arrowGeometry, blurPlan, complementRects, intersect, layers, outputBox } from './render';

const area = (boxes: Box[]) => boxes.reduce((sum, b) => sum + b.width * b.height, 0);
const overlaps = (a: Box, b: Box) => intersect(a, b) !== null;

describe('render helpers', () => {
  it('builds a symmetric arrow head ending at the tip', () => {
    const g = arrowGeometry({ x: 0, y: 0 }, { x: 100, y: 0 }, 5);
    const [tip, left, right] = g.head;
    expect(tip).toEqual({ x: 100, y: 0 });
    expect(left.x).toBeCloseTo(right.x);
    expect(left.y).toBeCloseTo(-right.y);
    expect(left.x).toBeCloseTo(100 - 20 * Math.cos(Math.PI / 7));
    expect(g.shaftEnd.y).toBeCloseTo(0);
    expect(g.shaftEnd.x).toBeGreaterThan(left.x);
    expect(g.shaftEnd.x).toBeLessThan(100);
  });

  it('covers exactly the area outside the holes', () => {
    const outer = { x: 0, y: 0, width: 100, height: 100 };
    expect(complementRects(outer, [])).toEqual([outer]);
    const one = complementRects(outer, [{ x: 25, y: 25, width: 50, height: 50 }]);
    expect(area(one)).toBe(10_000 - 2_500);
    expect(one.some((r) => overlaps(r, { x: 25, y: 25, width: 50, height: 50 }))).toBe(false);
    const two = complementRects(outer, [
      { x: 0, y: 0, width: 60, height: 60 },
      { x: 40, y: 40, width: 60, height: 60 },
    ]);
    expect(area(two)).toBe(10_000 - (3_600 + 3_600 - 400));
    expect(complementRects(outer, [{ x: -10, y: -10, width: 200, height: 200 }])).toEqual([]);
  });

  it('plans blur sizes', () => {
    expect(blurPlan({ x: 0, y: 0, width: 100, height: 45 }, 10, 'pixelate')).toEqual({ sw: 10, sh: 5, smooth: false });
    expect(blurPlan({ x: 0, y: 0, width: 3, height: 3 }, 10, 'blur')).toEqual({ sw: 1, sh: 1, smooth: true });
  });

  it('orders layers: blurs, spotlights, then marks', () => {
    const blur: Shape = { id: 's1', kind: 'blur', box: { x: 0, y: 0, width: 9, height: 9 }, mode: 'blur', block: 6 };
    const spot: Shape = { id: 's2', kind: 'spotlight', box: { x: 1, y: 1, width: 5, height: 5 } };
    const line: Shape = { id: 's3', kind: 'line', a: { x: 0, y: 0 }, b: { x: 5, y: 5 }, color: '#000', width: 2 };
    const doc = [line, spot, blur].reduce(addShape, emptyDoc(10, 10));
    const l = layers(doc);
    expect(l.blurs.map((b) => b.id)).toEqual(['s1']);
    expect(l.spotlights).toEqual([spot.box]);
    expect(l.marks.map((m) => m.id)).toEqual(['s3']);
  });

  it('outputs the crop or the whole image', () => {
    const doc = emptyDoc(100, 50);
    expect(outputBox(doc)).toEqual({ x: 0, y: 0, width: 100, height: 50 });
    expect(outputBox(setCrop(doc, { x: 5, y: 5, width: 10, height: 10 }))).toEqual({ x: 5, y: 5, width: 10, height: 10 });
  });
});
```

- [ ] **Step 2: Run and confirm it fails**

Run: `pnpm test`
Expected: `render.test.ts` fails to import.

- [ ] **Step 3: Implement**

`ui/src/editor/render.ts`:
```ts
// Canvas 2D drawing of the annotation document (no drawing library). Shapes are
// drawn in image coordinates: the caller sets the transform (zoom/pan on screen,
// identity when flattening).

import type { BlurMode, Box, Doc, Point, Shape } from './model/types';
import { bounds, handlePoints, stepNumber } from './model/shapes';
import { FONT_FAMILY, LINE_HEIGHT, fontFor } from './model/style';
import { toScreen, type View } from './model/viewport';

export const SPOTLIGHT_DIM = 'rgba(0, 0, 0, 0.55)';
export const CROP_SHADE = 'rgba(0, 0, 0, 0.6)';
export const SELECTION = '#0a84ff';

type BlurShape = Extract<Shape, { kind: 'blur' }>;

export function arrowGeometry(a: Point, b: Point, width: number): { shaftEnd: Point; head: [Point, Point, Point] } {
  const angle = Math.atan2(b.y - a.y, b.x - a.x);
  const length = Math.max(10, width * 4);
  const spread = Math.PI / 7;
  const left = { x: b.x - length * Math.cos(angle - spread), y: b.y - length * Math.sin(angle - spread) };
  const right = { x: b.x - length * Math.cos(angle + spread), y: b.y - length * Math.sin(angle + spread) };
  // Stop the shaft inside the head so its round cap does not poke through the tip.
  const back = length * Math.cos(spread) * 0.9;
  return { shaftEnd: { x: b.x - back * Math.cos(angle), y: b.y - back * Math.sin(angle) }, head: [b, left, right] };
}

export function intersect(a: Box, b: Box): Box | null {
  const x1 = Math.max(a.x, b.x);
  const y1 = Math.max(a.y, b.y);
  const x2 = Math.min(a.x + a.width, b.x + b.width);
  const y2 = Math.min(a.y + a.height, b.y + b.height);
  return x2 > x1 && y2 > y1 ? { x: x1, y: y1, width: x2 - x1, height: y2 - y1 } : null;
}

/** `outer` minus the union of `holes`, as non-overlapping rectangles (grid cells). */
export function complementRects(outer: Box, holes: Box[]): Box[] {
  const hs = holes.map((h) => intersect(h, outer)).filter((h): h is Box => h !== null);
  if (hs.length === 0) return [outer];
  const xs = [...new Set([outer.x, outer.x + outer.width, ...hs.flatMap((h) => [h.x, h.x + h.width])])].sort((a, b) => a - b);
  const ys = [...new Set([outer.y, outer.y + outer.height, ...hs.flatMap((h) => [h.y, h.y + h.height])])].sort((a, b) => a - b);
  const out: Box[] = [];
  for (let j = 0; j + 1 < ys.length; j += 1) {
    for (let i = 0; i + 1 < xs.length; i += 1) {
      const cx = (xs[i] + xs[i + 1]) / 2;
      const cy = (ys[j] + ys[j + 1]) / 2;
      const covered = hs.some((h) => cx > h.x && cx < h.x + h.width && cy > h.y && cy < h.y + h.height);
      if (!covered) out.push({ x: xs[i], y: ys[j], width: xs[i + 1] - xs[i], height: ys[j + 1] - ys[j] });
    }
  }
  return out;
}

/** Downscale size for a blur/pixelate area; `smooth` = bilinear upscale (blur). */
export function blurPlan(box: Box, block: number, mode: BlurMode): { sw: number; sh: number; smooth: boolean } {
  return {
    sw: Math.max(1, Math.ceil(box.width / block)),
    sh: Math.max(1, Math.ceil(box.height / block)),
    smooth: mode === 'blur',
  };
}

export interface Layers {
  blurs: BlurShape[];
  spotlights: Box[];
  marks: Shape[];
}

export function layers(doc: Doc): Layers {
  const out: Layers = { blurs: [], spotlights: [], marks: [] };
  for (const s of doc.shapes) {
    if (s.kind === 'blur') out.blurs.push(s);
    else if (s.kind === 'spotlight') out.spotlights.push(s.box);
    else out.marks.push(s);
  }
  return out;
}

export const outputBox = (doc: Doc): Box => doc.crop ?? { x: 0, y: 0, width: doc.width, height: doc.height };

const imageBox = (doc: Doc): Box => ({ x: 0, y: 0, width: doc.width, height: doc.height });

/** Everything in `doc` on top of the already-drawn capture. `scratch` is a spare canvas. */
export function drawAnnotations(ctx: CanvasRenderingContext2D, base: CanvasImageSource, doc: Doc, scratch: HTMLCanvasElement): void {
  const { blurs, spotlights, marks } = layers(doc);
  for (const b of blurs) drawBlur(ctx, base, doc, b, scratch);
  if (spotlights.length > 0) {
    ctx.save();
    ctx.fillStyle = SPOTLIGHT_DIM;
    for (const r of complementRects(imageBox(doc), spotlights)) ctx.fillRect(r.x, r.y, r.width, r.height);
    ctx.restore();
  }
  for (const s of marks) drawMark(ctx, doc, s);
}

function drawBlur(ctx: CanvasRenderingContext2D, base: CanvasImageSource, doc: Doc, s: BlurShape, scratch: HTMLCanvasElement): void {
  // Source rectangles outside the image draw nothing in some engines: clip first.
  const box = intersect(s.box, imageBox(doc));
  if (!box) return;
  const plan = blurPlan(box, s.block, s.mode);
  scratch.width = plan.sw;
  scratch.height = plan.sh;
  const small = scratch.getContext('2d')!;
  small.imageSmoothingEnabled = true;
  small.clearRect(0, 0, plan.sw, plan.sh);
  small.drawImage(base, box.x, box.y, box.width, box.height, 0, 0, plan.sw, plan.sh);
  ctx.save();
  ctx.imageSmoothingEnabled = plan.smooth;
  ctx.drawImage(scratch, 0, 0, plan.sw, plan.sh, box.x, box.y, box.width, box.height);
  ctx.restore();
}

function strokePath(ctx: CanvasRenderingContext2D, points: Point[]): void {
  ctx.beginPath();
  ctx.moveTo(points[0].x, points[0].y);
  if (points.length === 1) ctx.lineTo(points[0].x, points[0].y);
  for (const p of points.slice(1)) ctx.lineTo(p.x, p.y);
  ctx.stroke();
}

function drawMark(ctx: CanvasRenderingContext2D, doc: Doc, s: Shape): void {
  ctx.save();
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  switch (s.kind) {
    case 'line':
      ctx.strokeStyle = s.color;
      ctx.lineWidth = s.width;
      strokePath(ctx, [s.a, s.b]);
      break;
    case 'arrow': {
      const g = arrowGeometry(s.a, s.b, s.width);
      ctx.strokeStyle = s.color;
      ctx.fillStyle = s.color;
      ctx.lineWidth = s.width;
      strokePath(ctx, [s.a, g.shaftEnd]);
      ctx.beginPath();
      ctx.moveTo(g.head[0].x, g.head[0].y);
      ctx.lineTo(g.head[1].x, g.head[1].y);
      ctx.lineTo(g.head[2].x, g.head[2].y);
      ctx.closePath();
      ctx.fill();
      break;
    }
    case 'rect':
      if (s.fill) {
        ctx.fillStyle = s.color;
        ctx.fillRect(s.box.x, s.box.y, s.box.width, s.box.height);
      } else {
        ctx.strokeStyle = s.color;
        ctx.lineWidth = s.width;
        ctx.lineJoin = 'miter';
        ctx.strokeRect(s.box.x, s.box.y, s.box.width, s.box.height);
      }
      break;
    case 'ellipse': {
      const { x, y, width, height } = s.box;
      ctx.beginPath();
      ctx.ellipse(x + width / 2, y + height / 2, width / 2, height / 2, 0, 0, Math.PI * 2);
      if (s.fill) {
        ctx.fillStyle = s.color;
        ctx.fill();
      } else {
        ctx.strokeStyle = s.color;
        ctx.lineWidth = s.width;
        ctx.stroke();
      }
      break;
    }
    case 'pen':
    case 'highlighter':
      if (s.kind === 'highlighter') {
        ctx.globalAlpha = 0.4;
        ctx.globalCompositeOperation = 'multiply';
      }
      ctx.strokeStyle = s.color;
      ctx.lineWidth = s.width;
      strokePath(ctx, s.points);
      break;
    case 'text': {
      const lineHeight = s.fontSize * LINE_HEIGHT;
      ctx.fillStyle = s.color;
      ctx.font = fontFor(s.fontSize);
      ctx.textBaseline = 'top';
      s.text.split('\n').forEach((line, i) => {
        ctx.fillText(line, s.box.x, s.box.y + i * lineHeight + (lineHeight - s.fontSize) / 2);
      });
      break;
    }
    case 'step': {
      ctx.beginPath();
      ctx.arc(s.at.x, s.at.y, s.radius, 0, Math.PI * 2);
      ctx.fillStyle = s.color;
      ctx.fill();
      ctx.lineWidth = Math.max(1, s.radius * 0.12);
      ctx.strokeStyle = '#ffffff';
      ctx.stroke();
      ctx.fillStyle = '#ffffff';
      ctx.font = `700 ${Math.round(s.radius * 1.1)}px ${FONT_FAMILY}`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(String(stepNumber(doc, s.id)), s.at.x, s.at.y + s.radius * 0.05);
      break;
    }
    default:
      break; // blur and spotlight are drawn as layers
  }
  ctx.restore();
}

/** Dim everything outside `crop` and outline it (editor view only, not flattened). */
export function drawCropShade(ctx: CanvasRenderingContext2D, doc: Doc, crop: Box, zoom: number): void {
  ctx.save();
  ctx.fillStyle = CROP_SHADE;
  for (const r of complementRects(imageBox(doc), [crop])) ctx.fillRect(r.x, r.y, r.width, r.height);
  ctx.strokeStyle = '#ffffff';
  ctx.lineWidth = 1 / zoom;
  ctx.setLineDash([6 / zoom, 4 / zoom]);
  ctx.strokeRect(crop.x, crop.y, crop.width, crop.height);
  ctx.restore();
}

/** Dashed bounds and square handles, in CSS pixels (identity × dpr transform). */
export function drawSelection(ctx: CanvasRenderingContext2D, s: Shape, view: View): void {
  const b = bounds(s);
  const tl = toScreen(view, b.x, b.y);
  const br = toScreen(view, b.x + b.width, b.y + b.height);
  ctx.save();
  ctx.strokeStyle = SELECTION;
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 3]);
  ctx.strokeRect(tl.x - 0.5, tl.y - 0.5, br.x - tl.x + 1, br.y - tl.y + 1);
  ctx.setLineDash([]);
  for (const { at } of handlePoints(s)) {
    const p = toScreen(view, at.x, at.y);
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(p.x - 4, p.y - 4, 8, 8);
    ctx.strokeRect(p.x - 4, p.y - 4, 8, 8);
  }
  ctx.restore();
}
```

`ui/src/editor/flatten.ts`:
```ts
// Flatten at the capture's native resolution (spec §3): draw everything on an
// offscreen canvas of the image's size, crop, and hand PNG bytes to Rust, which
// encodes them with the user's output settings.

import type { Doc } from './model/types';
import { drawAnnotations, outputBox } from './render';

export async function flattenPng(doc: Doc, base: HTMLCanvasElement): Promise<Uint8Array> {
  const full = document.createElement('canvas');
  full.width = doc.width;
  full.height = doc.height;
  const ctx = full.getContext('2d')!;
  ctx.drawImage(base, 0, 0);
  drawAnnotations(ctx, base, doc, document.createElement('canvas'));

  let target = full;
  if (doc.crop) {
    const out = outputBox(doc);
    target = document.createElement('canvas');
    target.width = out.width;
    target.height = out.height;
    target.getContext('2d')!.drawImage(full, out.x, out.y, out.width, out.height, 0, 0, out.width, out.height);
  }
  const blob = await new Promise<Blob>((resolve, reject) => {
    target.toBlob((b) => (b ? resolve(b) : reject(new Error('the image could not be encoded'))), 'image/png');
  });
  return new Uint8Array(await blob.arrayBuffer());
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `pnpm check && pnpm test`
Expected: no TypeScript errors; `render` (5) passes.

- [ ] **Step 5: Commit**

```bash
git add ui/src/editor/render.ts ui/src/editor/render.test.ts ui/src/editor/flatten.ts
git commit -m "feat(editor): Draw annotations with Canvas 2D and flatten them to PNG

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 7: Editor backend — window, commands, "Open editor" handler, "Open last capture"

**Files:**
- Create: `app/src/work.rs`, `app/src/editor.rs`, `app/src/clip.rs`, `app/src/ocr.rs`, `app/src/actions.rs`, `app/capabilities/editor.json`
- Modify: `app/src/lib.rs`, `app/src/command_list.rs`, `app/src/acl_tests.rs`, `app/src/flow.rs`, `app/src/shortcuts.rs`, `app/src/registration.rs`

**Interfaces:**
- Consumes: `docs::Docs`, `media`, `output_files`, `reveal`, `windows` (Task 2); 1b-ii `state`, `flow`, `deliver`.
- Produces:
  - `editor::label(doc_id) -> "editor-<id>"`, `editor::doc_id_of(&str)`, `editor::show(&AppHandle, doc_id) -> tauri::Result<()>`, `editor::open_delivered(&AppHandle, &Delivered)` (the `AfterCaptureHandlers.editor` handler), `editor::open_history_item(&AppHandle, history_id)`, `editor::open_last(&AppHandle)`
  - Commands (editor windows only; the doc is always the calling window's, from its label):
    - `editor_init() -> Option<EditorInit { width, height, imageUrl, historyId, annotations, notes, saved }>`
    - `editor_set_notes(notes)`; `editor_close(annotations: Option<String>, notes)` stores both in the history item (if any) and destroys the window
    - `editor_save(<PNG bytes as raw body>) -> SaveReply` (`{status: "saved" | "no_folder" | "cancelled"}`): first Save writes `<save folder>/<file stem>.<ext>` (folder picker when no folder is set), later Saves replace that file; `editor_save_as(<PNG>)` asks with a save dialog (format from the chosen extension)
    - `editor_reveal()`, `editor_delete()` (history item + window)
    - `copy_png(<PNG>)`, `copy_text(text)` (clipboard)
    - `ocr_status() -> { available: false }`, `ocr_recognize(area: Option<Rect>) -> Err("…later version.")` — placeholders; phase 2 replaces their bodies
  - Event Rust → editor: `editor:close-requested` (first close click; the editor answers with `editor_close`; a second click or 3 s without an answer closes anyway)
  - Event Rust → all: `history:changed` after a capture is stored, an editor stores changes, or a capture is deleted
  - `actions::run(&AppHandle, HotkeyAction)`: `OpenLast` opens the newest history item in the editor; capture actions go to `flow::trigger`
  - `work::blocking(FnOnce() -> Result<T, String>) -> Result<T, String>` (async; runs on the blocking pool)
- Behaviour change: with these handlers registered, the "Open editor" after-capture action (the default) opens the editor instead of falling back to Instant. Copy and Save then happen from the editor (1b `dispatch::steps`).

- [ ] **Step 1: Write the failing tests**

`app/src/editor.rs` (tests only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip() {
        assert_eq!(label(12), "editor-12");
        assert_eq!(doc_id_of("editor-12"), Some(12));
        assert_eq!(doc_id_of("editor-x"), None);
        assert_eq!(doc_id_of("history"), None);
    }

    #[test]
    fn save_reply_serializes_for_the_ui() {
        assert_eq!(
            serde_json::to_string(&SaveReply::NoFolder).unwrap(),
            r#"{"status":"no_folder"}"#
        );
    }
}
```

In `app/src/registration.rs` tests, add:
```rust
    #[test]
    fn open_last_registers_when_bound() {
        let s = Settings {
            hotkeys: vec![HotkeyBinding::new(
                HotkeyAction::OpenLast,
                Some("Alt+Shift+L"),
            )],
            ..Settings::default()
        };
        let (reg, _) = plan(&s, Platform::Other);
        assert_eq!(reg, vec![(HotkeyAction::OpenLast, "Alt+Shift+L".to_string())]);
    }
```

In `app/src/lib.rs` module list add:
```rust
pub mod actions;
pub mod clip;
pub mod editor;
pub mod ocr;
pub mod work;
```

- [ ] **Step 2: Run and confirm they fail**

Run: `pnpm build && cargo test -p snapjaw-app -- editor registration`
Expected: compile errors (`editor`, `actions`, … missing).

- [ ] **Step 3: Small modules**

`app/src/work.rs`:
```rust
//! Run blocking work (decoding, encoding, dialogs, disk) off the IPC thread.

pub async fn blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| "The task was interrupted.".to_string())?
}
```

`app/src/clip.rs`:
```rust
//! Clipboard commands for the editor and history windows.

use crate::output_files;
use crate::work;
use image::RgbaImage;
use tauri::AppHandle;
use tauri::ipc::{InvokeBody, Request};
use tauri_plugin_clipboard_manager::ClipboardExt;

/// The raw body of a command invoked with a `Uint8Array` (PNG bytes).
pub fn png_body(request: &Request<'_>) -> Result<Vec<u8>, String> {
    match request.body() {
        InvokeBody::Raw(bytes) => Ok(bytes.clone()),
        InvokeBody::Json(_) => Err("Expected image data.".into()),
    }
}

pub fn write_image(app: &AppHandle, image: &RgbaImage) -> Result<(), String> {
    let img = tauri::image::Image::new(image.as_raw(), image.width(), image.height());
    app.clipboard().write_image(&img).map_err(|e| {
        tracing::warn!(error = %e, "clipboard write failed");
        "Could not copy to the clipboard.".to_string()
    })
}

/// Copy a PNG flattened by the editor (or the history window).
#[tauri::command]
pub async fn copy_png(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let png = png_body(&request)?;
    work::blocking(move || {
        let image = output_files::decode_png(&png)
            .map_err(|_| "The image could not be prepared.".to_string())?;
        write_image(&app, &image)
    })
    .await
}

#[tauri::command]
pub fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard().write_text(text).map_err(|e| {
        tracing::warn!(error = %e, "clipboard write failed");
        "Could not copy to the clipboard.".to_string()
    })
}
```

`app/src/ocr.rs`:
```rust
//! OCR commands. Phase 2 (spec §8) implements them with the platform engines;
//! until then the editor shows its OCR panel in a "later version" state.

use serde::Serialize;
use snapjaw_core::geometry::Rect;
use tauri::WebviewWindow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrStatus {
    pub available: bool,
}

#[tauri::command]
pub fn ocr_status() -> OcrStatus {
    OcrStatus { available: false }
}

/// Recognise text in the calling editor's capture (`area` in image pixels, or the
/// whole image).
#[tauri::command]
pub fn ocr_recognize(window: WebviewWindow, area: Option<Rect>) -> Result<String, String> {
    let _ = (window, area);
    Err("Text recognition arrives in a later version.".into())
}
```

`app/src/actions.rs`:
```rust
//! What a hotkey, tray item or CLI command does.

use crate::editor;
use crate::flow;
use snapjaw_core::hotkeys::HotkeyAction;
use tauri::AppHandle;

pub fn run(app: &AppHandle, action: HotkeyAction) {
    match action {
        HotkeyAction::OpenLast => editor::open_last(app),
        other => flow::trigger(app, other),
    }
}
```

- [ ] **Step 4: The editor module**

Above the tests in `app/src/editor.rs`:
```rust
//! Editor windows (`editor-<doc id>`, spec §4) and the commands behind their
//! buttons. Flattening happens in the editor (spec §3); Rust decodes the PNG it
//! sends and encodes/saves it with the user's output settings off the UI thread.

use crate::clip::png_body;
use crate::deliver;
use crate::docs::{Doc, Docs};
use crate::flow;
use crate::media::{self, Part};
use crate::output_files;
use crate::reveal::{self, Target};
use crate::state::{AppState, Delivered, lock};
use crate::windows;
use crate::work;
use image::RgbaImage;
use serde::Serialize;
use snapjaw_core::history::{HistoryStore, ListFilter};
use snapjaw_core::output::{EncodeOptions, encode};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::ipc::Request;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;

pub const LABEL_PREFIX: &str = "editor-";
/// After a close request the editor has this long to store its changes.
const CLOSE_GRACE: Duration = Duration::from_secs(3);

pub fn label(doc_id: u64) -> String {
    format!("{LABEL_PREFIX}{doc_id}")
}

pub fn doc_id_of(label: &str) -> Option<u64> {
    label.strip_prefix(LABEL_PREFIX)?.parse().ok()
}

/// After-capture handler for "Open editor" (registered in `lib.rs`).
pub fn open_delivered(app: &AppHandle, delivered: &Delivered) {
    let doc = Doc::new(
        Arc::new(delivered.image.clone()),
        delivered.history_id,
        delivered.file_stem.clone(),
    );
    let id = app.state::<Docs>().insert(doc);
    open_or_report(app, id);
}

fn open_or_report(app: &AppHandle, id: u64) {
    if let Err(e) = show(app, id) {
        tracing::warn!(error = %e, "editor window could not be opened");
        app.state::<Docs>().remove(id);
        flow::toast(app, "The editor could not be opened.");
    }
}

/// Open history item `history_id` in the editor, or focus the editor showing it.
pub fn open_history_item(app: &AppHandle, history_id: i64) {
    if let Some(id) = app.state::<Docs>().find_history(history_id) {
        open_or_report(app, id);
        return;
    }
    let app = app.clone();
    // Decoding a large PNG takes a moment; keep it off the caller's thread.
    std::thread::spawn(move || match load_history_doc(&app, history_id) {
        Ok(doc) => {
            let id = app.state::<Docs>().insert(doc);
            open_or_report(&app, id);
        }
        Err(text) => flow::toast(&app, text),
    });
}

fn load_history_doc(app: &AppHandle, history_id: i64) -> Result<Doc, &'static str> {
    let record = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        let store = guard.as_ref().ok_or("History is turned off.")?;
        store
            .get(history_id)
            .ok()
            .flatten()
            .ok_or("That capture is no longer in history.")?
    };
    let image = image::open(&record.image_path)
        .map_err(|e| {
            tracing::warn!(error = %e, "history image could not be read");
            "That capture could not be opened."
        })?
        .to_rgba8();
    let stem = record
        .image_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("snapjaw")
        .to_string();
    let mut doc = Doc::new(Arc::new(image), Some(record.id), stem);
    doc.annotations = record.annotations;
    doc.notes = record.notes;
    Ok(doc)
}

/// "Open last capture": the newest history item.
pub fn open_last(app: &AppHandle) {
    let newest = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        guard
            .as_ref()
            .and_then(|store| {
                store
                    .list(&ListFilter {
                        limit: 1,
                        ..ListFilter::default()
                    })
                    .ok()
            })
            .and_then(|records| records.into_iter().next())
            .map(|record| record.id)
    };
    match newest {
        Some(id) => open_history_item(app, id),
        None => flow::toast(app, "There is no capture in history yet."),
    }
}

/// Show doc `doc_id` in its editor window, creating the window if needed.
pub fn show(app: &AppHandle, doc_id: u64) -> tauri::Result<()> {
    let (window, created) = windows::open(app, &label(doc_id), &windows::EDITOR)?;
    if created {
        let app = app.clone();
        let target = window.clone();
        let closing = AtomicBool::new(false);
        window.on_window_event(move |event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                // First request: the editor stores its changes and calls
                // `editor_close`. A second request, or silence, closes without them.
                if closing.swap(true, Ordering::SeqCst) {
                    return;
                }
                api.prevent_close();
                if target
                    .emit_to(target.label(), "editor:close-requested", ())
                    .is_err()
                {
                    let _ = target.destroy();
                    return;
                }
                let late = target.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(CLOSE_GRACE);
                    let _ = late.destroy();
                });
            }
            WindowEvent::Destroyed => {
                app.state::<Docs>().remove(doc_id);
            }
            _ => {}
        });
    }
    Ok(())
}

fn doc_id(window: &WebviewWindow) -> Result<u64, String> {
    doc_id_of(window.label()).ok_or_else(|| "Not an editor window.".to_string())
}

fn gone() -> String {
    "This capture is no longer open.".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorInit {
    pub width: u32,
    pub height: u32,
    pub image_url: String,
    pub history_id: Option<i64>,
    pub annotations: Option<String>,
    pub notes: String,
    pub saved: bool,
}

#[tauri::command]
pub fn editor_init(window: WebviewWindow, docs: State<'_, Docs>) -> Option<EditorInit> {
    let id = doc_id_of(window.label())?;
    docs.with(id, |d| EditorInit {
        width: d.image.width(),
        height: d.image.height(),
        image_url: media::url(cfg!(windows), &media::doc_path(id, Part::Image)),
        history_id: d.history_id,
        annotations: d.annotations.clone(),
        notes: d.notes.clone(),
        saved: d.saved_path.is_some(),
    })
}

/// Write to the history item, treating "already deleted" as nothing to do.
fn store_in_history(
    app: &AppHandle,
    history_id: Option<i64>,
    write: impl FnOnce(&HistoryStore, i64) -> snapjaw_core::Result<()>,
) -> Result<(), String> {
    let Some(hid) = history_id else {
        return Ok(());
    };
    let state = app.state::<AppState>();
    let guard = lock(&state.history);
    let Some(store) = guard.as_ref() else {
        return Ok(());
    };
    match write(store, hid) {
        Ok(()) | Err(snapjaw_core::Error::NotFound(_)) => Ok(()),
        Err(e) => {
            tracing::warn!(error = %e, "editor changes could not be stored in history");
            Err("Your changes could not be saved to history.".into())
        }
    }
}

#[tauri::command]
pub fn editor_set_notes(window: WebviewWindow, app: AppHandle, notes: String) -> Result<(), String> {
    let id = doc_id(&window)?;
    let history_id = app
        .state::<Docs>()
        .with(id, |d| {
            d.notes.clone_from(&notes);
            d.history_id
        })
        .ok_or_else(gone)?;
    store_in_history(&app, history_id, |store, hid| store.set_notes(hid, &notes))
}

/// Store the annotation document and notes (spec §4: closing auto-saves), then
/// close the window.
#[tauri::command]
pub async fn editor_close(
    window: WebviewWindow,
    app: AppHandle,
    annotations: Option<String>,
    notes: String,
) -> Result<(), String> {
    let id = doc_id(&window)?;
    let history_id = app
        .state::<Docs>()
        .with(id, |d| {
            d.annotations.clone_from(&annotations);
            d.notes.clone_from(&notes);
            d.history_id
        })
        .flatten();
    let stored = store_in_history(&app, history_id, |store, hid| {
        store.set_annotations(hid, annotations.as_deref())?;
        store.set_notes(hid, &notes)
    });
    if let Err(text) = &stored {
        flow::toast(&app, text);
    }
    if history_id.is_some() {
        let _ = app.emit("history:changed", ());
    }
    window.destroy().map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum SaveReply {
    Saved,
    /// No save folder is set and the folder picker was cancelled.
    NoFolder,
    /// Save As dialog cancelled.
    Cancelled,
}

#[tauri::command]
pub async fn editor_save(
    window: WebviewWindow,
    app: AppHandle,
    request: Request<'_>,
) -> Result<SaveReply, String> {
    let id = doc_id(&window)?;
    let png = png_body(&request)?;
    work::blocking(move || save(&app, id, &png, false)).await
}

#[tauri::command]
pub async fn editor_save_as(
    window: WebviewWindow,
    app: AppHandle,
    request: Request<'_>,
) -> Result<SaveReply, String> {
    let id = doc_id(&window)?;
    let png = png_body(&request)?;
    work::blocking(move || save(&app, id, &png, true)).await
}

fn save(app: &AppHandle, id: u64, png: &[u8], save_as: bool) -> Result<SaveReply, String> {
    let settings = app.state::<AppState>().settings();
    let image = output_files::decode_png(png).map_err(|e| {
        tracing::warn!(error = %e, "editor image could not be decoded");
        "The image could not be prepared.".to_string()
    })?;
    let docs = app.state::<Docs>();
    let (stem, previous) = docs
        .with(id, |d| (d.file_stem.clone(), d.saved_path.clone()))
        .ok_or_else(gone)?;
    let base = settings.output.encode_options();
    let written = if save_as {
        let mut dialog = app
            .dialog()
            .file()
            .set_title("Save screenshot as")
            .set_file_name(format!("{stem}.{}", base.format.extension()));
        for (name, extensions) in output_files::save_filters(base.format) {
            dialog = dialog.add_filter(name, extensions);
        }
        if let Some(dir) = &settings.output.save_folder {
            dialog = dialog.set_directory(dir);
        }
        let Some(chosen) = dialog
            .blocking_save_file()
            .and_then(|p| p.into_path().ok())
        else {
            return Ok(SaveReply::Cancelled);
        };
        write_replacing(&chosen, &image, base)
    } else if let Some(path) = previous {
        // Saving again replaces the file this editor wrote before.
        write_replacing(&path, &image, base)
    } else {
        let Some(dir) = settings
            .output
            .save_folder
            .clone()
            .or_else(|| flow::ask_folder(app))
        else {
            return Ok(SaveReply::NoFolder);
        };
        deliver::save_file(&dir, &stem, &image, &base).map_err(|e| e.to_string())
    };
    let path = written.map_err(|e| {
        tracing::warn!(error = %e, "saving from the editor failed");
        "Could not save the file.".to_string()
    })?;
    docs.with(id, |d| d.saved_path = Some(path));
    tracing::info!(
        width = image.width(),
        height = image.height(),
        save_as,
        "editor image saved"
    );
    Ok(SaveReply::Saved)
}

fn write_replacing(path: &Path, image: &RgbaImage, base: EncodeOptions) -> Result<PathBuf, String> {
    let (path, format) = output_files::format_for_path(path, base.format);
    let bytes = encode(image, &EncodeOptions { format, ..base }).map_err(|e| e.to_string())?;
    output_files::replace_file(&path, &bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Show the saved file, else the save folder, else the history file.
#[tauri::command]
pub fn editor_reveal(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    let id = doc_id(&window)?;
    let (saved, history_id) = app
        .state::<Docs>()
        .with(id, |d| (d.saved_path.clone(), d.history_id))
        .ok_or_else(gone)?;
    let save_folder = app.state::<AppState>().settings().output.save_folder;
    let target = if let Some(path) = saved {
        Target::Select(path)
    } else if let Some(dir) = save_folder {
        Target::Open(dir)
    } else if let Some(path) = history_id.and_then(|hid| history_image_path(&app, hid)) {
        Target::Select(path)
    } else {
        return Err("Nothing has been saved yet.".into());
    };
    reveal::run(&target).map_err(|e| {
        tracing::warn!(error = %e, "could not open the folder");
        "Could not open the folder.".to_string()
    })
}

fn history_image_path(app: &AppHandle, history_id: i64) -> Option<PathBuf> {
    let state = app.state::<AppState>();
    let guard = lock(&state.history);
    guard
        .as_ref()?
        .get(history_id)
        .ok()
        .flatten()
        .map(|r| r.image_path)
}

/// Delete the capture from history (the UI confirms first) and close the editor.
#[tauri::command]
pub async fn editor_delete(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    let id = doc_id(&window)?;
    let history_id = app.state::<Docs>().with(id, |d| d.history_id).flatten();
    if let Some(hid) = history_id {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        if let Some(store) = guard.as_ref() {
            match store.delete(hid) {
                Ok(_) | Err(snapjaw_core::Error::NotFound(_)) => {}
                Err(e) => {
                    tracing::warn!(error = %e, "deleting a capture failed");
                    return Err("The capture could not be deleted.".into());
                }
            }
        }
        drop(guard);
        let _ = app.emit("history:changed", ());
    }
    app.state::<Docs>().remove(id);
    window.destroy().map_err(|e| e.to_string())
}
```

- [ ] **Step 5: Wire it into the shell**

`app/src/flow.rs`:
- In `trigger`, change `if !registration::implemented(action) {` to `if !action.is_capture() || !registration::implemented(action) {` (non-capture actions go through `actions::run`).
- Change `fn ask_folder(app: &AppHandle) -> Option<PathBuf> {` to `pub fn ask_folder(app: &AppHandle) -> Option<PathBuf> {`.
- In `deliver_capture`, replace the arm `Some(Ok(record)) => history_id = Some(record.id),` with:
```rust
            Some(Ok(record)) => {
                history_id = Some(record.id);
                let _ = app.emit("history:changed", ());
            }
```

`app/src/shortcuts.rs`: replace `use crate::flow;` with `use crate::actions;`, and in the handler replace `flow::trigger(app, action);` with `actions::run(app, action);`.

`app/src/registration.rs`: in `implemented`, add `| HotkeyAction::OpenLast` after `| HotkeyAction::CaptureAllScreens`, and change the doc comment to "Actions this build can run. Phase 2 (OCR, pin, colour picker, ruler) and the history window (1c-ii) add theirs here."

`app/src/lib.rs`:
- In the single-instance closure, replace `flow::trigger(app, action);` with `actions::run(app, action);`.
- In `setup`, replace `app.manage(AppState::new(paths, store, settings.clone(), history));` with:
```rust
    let mut state = AppState::new(paths, store, settings.clone(), history);
    // Plan 1c: these windows take over after a capture (see dispatch::route).
    state.handlers.editor = Some(Box::new(editor::open_delivered));
    app.manage(state);
```
- Extend `generate_handler![…]` with (after `commands::hotkey_status,`):
```rust
            editor::editor_init,
            editor::editor_set_notes,
            editor::editor_close,
            editor::editor_save,
            editor::editor_save_as,
            editor::editor_reveal,
            editor::editor_delete,
            clip::copy_png,
            clip::copy_text,
            ocr::ocr_status,
            ocr::ocr_recognize,
```

`app/src/command_list.rs`: append to `COMMANDS`:
```rust
    "editor_init",
    "editor_set_notes",
    "editor_close",
    "editor_save",
    "editor_save_as",
    "editor_reveal",
    "editor_delete",
    "copy_png",
    "copy_text",
    "ocr_status",
    "ocr_recognize",
```

`app/capabilities/editor.json`:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "editor",
  "description": "Editor windows: their own doc's commands, clipboard, OCR (phase 2) and settings for theme.",
  "windows": ["editor-*"],
  "permissions": [
    "core:event:default",
    "allow-get-settings",
    "allow-editor-init",
    "allow-editor-set-notes",
    "allow-editor-close",
    "allow-editor-save",
    "allow-editor-save-as",
    "allow-editor-reveal",
    "allow-editor-delete",
    "allow-copy-png",
    "allow-copy-text",
    "allow-ocr-status",
    "allow-ocr-recognize"
  ]
}
```

`app/src/acl_tests.rs`: add `("editor", include_str!("../capabilities/editor.json")),` to `CAPABILITIES`, and remove `"get_settings"` from `NOT_YET_GRANTED`.

- [ ] **Step 6: Build and test**

```bash
pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
pnpm tauri build --debug --no-bundle
```
Expected: clean lint; all tests pass, including `editor::tests` (2), `registration::tests::open_last_registers_when_bound` and both `acl_tests`. The editor page itself arrives in Task 8 (an "Open editor" capture before then would open a blank window; do not launch the app).

- [ ] **Step 7: Commit**

```bash
git add app/src app/capabilities
git commit -m "feat(app): Add editor windows, their commands and the Open last capture action

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 8: Editor UI

**Files:**
- Create: `ui/editor.html`, `ui/src/editor/main.ts`, `ui/src/editor/api.ts`, `ui/src/lib/i18n/editor.en.ts`, `ui/src/editor/Editor.svelte`, `ui/src/editor/Toolbar.svelte`, `ui/src/editor/StyleBar.svelte`, `ui/src/editor/SidePanel.svelte`
- Modify: `ui/src/lib/i18n/index.ts`, `vite.config.ts`

**Interfaces:**
- Consumes: the model/render modules (Tasks 4–6), `lib` (Task 3), the editor commands and `editor:close-requested` (Task 7).
- Produces: `api.ts` wrappers `init`, `copyPng`, `save`, `saveAs`, `reveal`, `remove`, `setNotes`, `close`, `ocrStatus`, `ocrRecognize`, `copyText`, `onCloseRequested`; types `EditorInit`, `SaveReply`, `OcrStatus`, `EditorAction`.
- Behaviour: the layout is toolbar (tools · undo/redo · actions) / style bar / canvas + side panel / status bar. Default tool: arrow. Changing a style while a shape is selected (the last drawn shape is selected) restyles it. Space+drag, middle-drag or two-finger scroll pans; Ctrl/⌘+wheel or pinch zooms at the pointer. Notes save 0.8 s after typing stops and on close. Close stores the document (`null` when empty) and notes.

- [ ] **Step 1: Strings and page**

`ui/src/lib/i18n/editor.en.ts`:
```ts
export const editor = {
  'editor.tools': 'Tools',
  'editor.tool.select': 'Select and move (V)',
  'editor.tool.arrow': 'Arrow (A)',
  'editor.tool.line': 'Line (L)',
  'editor.tool.rect': 'Rectangle (R)',
  'editor.tool.ellipse': 'Ellipse (E)',
  'editor.tool.pen': 'Pen (P)',
  'editor.tool.highlighter': 'Highlighter (H)',
  'editor.tool.text': 'Text (T)',
  'editor.tool.step': 'Numbered step (N)',
  'editor.tool.blur': 'Blur or pixelate (B)',
  'editor.tool.spotlight': 'Spotlight (S)',
  'editor.tool.crop': 'Crop (C)',
  'editor.tool.picker': 'Color picker (I)',
  'editor.undo': 'Undo',
  'editor.redo': 'Redo',
  'editor.copy': 'Copy',
  'editor.save': 'Save',
  'editor.saveAs': 'Save As…',
  'editor.pin': 'Pin (coming in a later version)',
  'editor.reveal': 'Open folder',
  'editor.delete': 'Delete',
  'editor.zoomIn': 'Zoom in',
  'editor.zoomOut': 'Zoom out',
  'editor.zoomFit': 'Fit to window',
  'editor.togglePanel': 'Show or hide the side panel',
  'editor.style.color': 'Color',
  'editor.style.customColor': 'Custom color',
  'editor.style.width': 'Stroke',
  'editor.style.fontSize': 'Size',
  'editor.style.fill': 'Fill',
  'editor.style.effect': 'Effect',
  'editor.style.blur': 'Blur',
  'editor.style.pixelate': 'Pixelate',
  'editor.style.resetCrop': 'Reset crop',
  'editor.style.cropHint': 'Drag to choose the area to keep.',
  'editor.style.pickerHint': 'Click the image to pick a color.',
  'editor.style.selectHint': 'Click a shape to move, resize or restyle it.',
  'editor.notes': 'Notes',
  'editor.notesPlaceholder': 'Notes are saved with this capture and searchable in History.',
  'editor.notesNoHistory': 'History is off, so notes are not kept after closing.',
  'editor.ocr': 'Text (OCR)',
  'editor.ocrLater': 'Text recognition arrives in a later version of SnapJaw.',
  'editor.ocrRun': 'Recognize text',
  'editor.ocrScope': 'Uses the cropped area if there is one, otherwise the whole image.',
  'editor.ocrCopy': 'Copy text',
  'editor.status.size': '{width} × {height} px',
  'editor.status.zoom': '{zoom}%',
  'editor.copied': 'Copied to the clipboard.',
  'editor.saved': 'Saved.',
  'editor.notSavedNoFolder': 'Not saved: no folder chosen.',
  'editor.picked': 'Picked {color}.',
  'editor.working': 'Working…',
  'editor.failed': 'This capture could not be opened.',
  'editor.deleteTitle': 'Delete this capture?',
  'editor.deleteMessage': 'It is removed from history. Files you saved elsewhere are kept.',
  'editor.deleteMessageNoHistory': 'The editor closes and the capture is discarded. Files you saved are kept.',
  'editor.closeFailed': 'Your changes could not be stored. Close again to discard them.',
  'editor.textPlaceholder': 'Type, then click outside',
} as const;
```

In `ui/src/lib/i18n/index.ts`, add `import { editor } from './editor.en';` and change the merge to `const en = { ...common, ...editor } as const;`.

`ui/editor.html`:
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>SnapJaw Editor</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/editor/main.ts"></script>
  </body>
</html>
```

`ui/src/editor/main.ts`:
```ts
import { boot } from '../lib/page';
import Editor from './Editor.svelte';

void boot(Editor);
```

In `vite.config.ts`, change `const pages = ['overlay'];` to `const pages = ['overlay', 'editor'];`.

- [ ] **Step 2: API wrappers**

`ui/src/editor/api.ts`:
```ts
// The editor's IPC (app/src/editor.rs, clip.rs, ocr.rs). The doc is always the
// calling window's own; PNG bytes travel as the raw request body.

import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import type { Box } from './model/types';

export interface EditorInit {
  width: number;
  height: number;
  imageUrl: string;
  historyId: number | null;
  annotations: string | null;
  notes: string;
  saved: boolean;
}

export type SaveReply = { status: 'saved' } | { status: 'no_folder' } | { status: 'cancelled' };

export interface OcrStatus {
  available: boolean;
}

export type EditorAction = 'copy' | 'save' | 'saveAs' | 'reveal' | 'delete';

export const init = () => invoke<EditorInit | null>('editor_init');
export const copyPng = (png: Uint8Array) => invoke<void>('copy_png', png);
export const save = (png: Uint8Array) => invoke<SaveReply>('editor_save', png);
export const saveAs = (png: Uint8Array) => invoke<SaveReply>('editor_save_as', png);
export const reveal = () => invoke<void>('editor_reveal');
export const remove = () => invoke<void>('editor_delete');
export const setNotes = (notes: string) => invoke<void>('editor_set_notes', { notes });
export const close = (annotations: string | null, notes: string) => invoke<void>('editor_close', { annotations, notes });
export const ocrStatus = () => invoke<OcrStatus>('ocr_status');
export const ocrRecognize = (area: Box | null) => invoke<string>('ocr_recognize', { area });
export const copyText = (text: string) => invoke<void>('copy_text', { text });

export function onCloseRequested(handler: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen('editor:close-requested', () => handler());
}
```

- [ ] **Step 3: Toolbar, style bar, side panel**

`ui/src/editor/Toolbar.svelte`:
```svelte
<script lang="ts">
  import Icon from '../lib/Icon.svelte';
  import { t, type StringKey } from '../lib/i18n';
  import type { EditorAction } from './api';
  import { TOOLS, type Tool } from './model/types';

  let {
    tool,
    busy,
    canUndo,
    canRedo,
    panelOpen,
    onTool,
    onUndo,
    onRedo,
    onAction,
    onTogglePanel,
  }: {
    tool: Tool;
    busy: boolean;
    canUndo: boolean;
    canRedo: boolean;
    panelOpen: boolean;
    onTool: (tool: Tool) => void;
    onUndo: () => void;
    onRedo: () => void;
    onAction: (action: EditorAction) => void;
    onTogglePanel: () => void;
  } = $props();

  const toolLabel = (x: Tool) => t(`editor.tool.${x}` as StringKey);
</script>

<header class="toolbar">
  <div class="group" role="toolbar" aria-label={t('editor.tools')}>
    {#each TOOLS as x (x)}
      <button class="icon ghost" aria-pressed={tool === x} title={toolLabel(x)} aria-label={toolLabel(x)} onclick={() => onTool(x)}>
        <Icon name={x} />
      </button>
    {/each}
  </div>
  <div class="group">
    <button class="icon ghost" title={t('editor.undo')} aria-label={t('editor.undo')} disabled={!canUndo} onclick={onUndo}>
      <Icon name="undo" />
    </button>
    <button class="icon ghost" title={t('editor.redo')} aria-label={t('editor.redo')} disabled={!canRedo} onclick={onRedo}>
      <Icon name="redo" />
    </button>
  </div>
  <div class="group actions">
    <button class="primary" disabled={busy} onclick={() => onAction('copy')}>
      <Icon name="copy" size={16} />{t('editor.copy')}
    </button>
    <button disabled={busy} onclick={() => onAction('save')}>
      <Icon name="save" size={16} />{t('editor.save')}
    </button>
    <button class="icon" title={t('editor.saveAs')} aria-label={t('editor.saveAs')} disabled={busy} onclick={() => onAction('saveAs')}>
      <Icon name="saveAs" />
    </button>
    <button class="icon" title={t('editor.pin')} aria-label={t('editor.pin')} disabled>
      <Icon name="pin" />
    </button>
    <button class="icon" title={t('editor.reveal')} aria-label={t('editor.reveal')} disabled={busy} onclick={() => onAction('reveal')}>
      <Icon name="folder" />
    </button>
    <button class="icon" title={t('editor.delete')} aria-label={t('editor.delete')} disabled={busy} onclick={() => onAction('delete')}>
      <Icon name="trash" />
    </button>
    <button class="icon ghost" title={t('editor.togglePanel')} aria-label={t('editor.togglePanel')} aria-pressed={panelOpen} onclick={onTogglePanel}>
      <Icon name="panel" />
    </button>
  </div>
</header>

<style>
  .toolbar {
    grid-column: 1 / -1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding-block: 6px;
    padding-inline: 8px;
    background: var(--surface);
    border-block-end: 1px solid var(--border);
  }

  .group {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .actions {
    gap: 6px;
    margin-inline-start: auto;
  }
</style>
```

`ui/src/editor/StyleBar.svelte`:
```svelte
<script lang="ts">
  import { t } from '../lib/i18n';
  import { PALETTE, fontOptions, widthOptions } from './model/style';
  import type { BlurMode, Shape, Style, Tool } from './model/types';

  let {
    tool,
    style,
    selected,
    hasCrop,
    density,
    onStyle,
    onResetCrop,
  }: {
    tool: Tool;
    style: Style;
    selected: Shape | null;
    hasCrop: boolean;
    density: number;
    onStyle: (patch: Partial<Style>) => void;
    onResetCrop: () => void;
  } = $props();

  const COLOR = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter', 'text', 'step'];
  const WIDTH = ['arrow', 'line', 'rect', 'ellipse', 'pen', 'highlighter'];
  const SIZE = ['text', 'step'];
  const FILL = ['rect', 'ellipse'];

  // The selected shape's controls win over the tool's.
  const kind = $derived<string>(selected?.kind ?? tool);
  const widths = $derived(widthOptions(density));
  const sizes = $derived(fontOptions(density));
</script>

<div class="stylebar">
  {#if COLOR.includes(kind)}
    <div class="group" role="radiogroup" aria-label={t('editor.style.color')}>
      {#each PALETTE as c (c)}
        <button
          class="swatch"
          role="radio"
          aria-checked={style.color === c}
          aria-label={c}
          title={c}
          style="background: {c}"
          onclick={() => onStyle({ color: c })}
        ></button>
      {/each}
      <input type="color" value={style.color} aria-label={t('editor.style.customColor')} oninput={(e) => onStyle({ color: e.currentTarget.value })} />
    </div>
  {/if}
  {#if WIDTH.includes(kind)}
    <label class="group">
      {t('editor.style.width')}
      <select value={style.width} onchange={(e) => onStyle({ width: Number(e.currentTarget.value) })}>
        {#each widths as w (w)}
          <option value={w}>{w} px</option>
        {/each}
      </select>
    </label>
  {/if}
  {#if SIZE.includes(kind)}
    <label class="group">
      {t('editor.style.fontSize')}
      <select value={style.fontSize} onchange={(e) => onStyle({ fontSize: Number(e.currentTarget.value) })}>
        {#each sizes as s (s)}
          <option value={s}>{s} px</option>
        {/each}
      </select>
    </label>
  {/if}
  {#if FILL.includes(kind)}
    <label class="group">
      <input type="checkbox" checked={style.fill} onchange={(e) => onStyle({ fill: e.currentTarget.checked })} />
      {t('editor.style.fill')}
    </label>
  {/if}
  {#if kind === 'blur'}
    <label class="group">
      {t('editor.style.effect')}
      <select value={style.blurMode} onchange={(e) => onStyle({ blurMode: e.currentTarget.value as BlurMode })}>
        <option value="pixelate">{t('editor.style.pixelate')}</option>
        <option value="blur">{t('editor.style.blur')}</option>
      </select>
    </label>
  {/if}
  {#if kind === 'crop'}
    <span class="muted">{t('editor.style.cropHint')}</span>
    <button disabled={!hasCrop} onclick={onResetCrop}>{t('editor.style.resetCrop')}</button>
  {/if}
  {#if kind === 'picker'}
    <span class="swatch current" style="background: {style.color}" aria-hidden="true"></span>
    <span class="muted">{t('editor.style.pickerHint')}</span>
  {/if}
  {#if kind === 'select'}
    <span class="muted">{t('editor.style.selectHint')}</span>
  {/if}
</div>

<style>
  .stylebar {
    grid-column: 1 / -1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 16px;
    min-block-size: 40px;
    padding-block: 4px;
    padding-inline: 12px;
    background: var(--surface);
    border-block-end: 1px solid var(--border);
  }

  .group {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .swatch {
    inline-size: 20px;
    min-inline-size: 20px;
    block-size: 20px;
    min-block-size: 20px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 50%;
  }

  .swatch[aria-checked='true'] {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .current {
    display: inline-block;
  }

  input[type='color'] {
    inline-size: 28px;
    block-size: 24px;
    padding: 0;
    border: none;
    background: none;
  }
</style>
```

`ui/src/editor/SidePanel.svelte`:
```svelte
<script lang="ts">
  import { t } from '../lib/i18n';
  import type { OcrStatus } from './api';

  let {
    notes,
    historyOn,
    ocr,
    onNotes,
    onRecognize,
    onCopyText,
  }: {
    notes: string;
    historyOn: boolean;
    ocr: OcrStatus;
    onNotes: (value: string) => void;
    onRecognize: () => Promise<string>;
    onCopyText: (text: string) => Promise<void>;
  } = $props();

  let ocrText = $state('');
  let ocrBusy = $state(false);
  let ocrError = $state('');

  async function recognize() {
    ocrBusy = true;
    ocrError = '';
    try {
      ocrText = await onRecognize();
    } catch (e) {
      ocrError = String(e);
    } finally {
      ocrBusy = false;
    }
  }
</script>

<aside class="panel">
  <section>
    <h3><label for="notes">{t('editor.notes')}</label></h3>
    <textarea id="notes" rows="8" value={notes} placeholder={t('editor.notesPlaceholder')} oninput={(e) => onNotes(e.currentTarget.value)}></textarea>
    {#if !historyOn}
      <p class="muted">{t('editor.notesNoHistory')}</p>
    {/if}
  </section>
  <section>
    <h3>{t('editor.ocr')}</h3>
    {#if !ocr.available}
      <p class="muted">{t('editor.ocrLater')}</p>
      <button disabled>{t('editor.ocrRun')}</button>
    {:else}
      <p class="muted">{t('editor.ocrScope')}</p>
      <button onclick={recognize} disabled={ocrBusy}>{t('editor.ocrRun')}</button>
      {#if ocrError}
        <p class="error">{ocrError}</p>
      {/if}
      <textarea rows="6" bind:value={ocrText}></textarea>
      <button onclick={() => void onCopyText(ocrText)} disabled={!ocrText}>{t('editor.ocrCopy')}</button>
    {/if}
  </section>
</aside>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 12px;
    overflow: auto;
    background: var(--surface);
    border-inline-start: 1px solid var(--border);
  }

  section {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }

  textarea {
    inline-size: 100%;
  }
</style>
```

- [ ] **Step 4: The editor component**

`ui/src/editor/Editor.svelte`:
```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import ConfirmDialog from '../lib/ConfirmDialog.svelte';
  import { t } from '../lib/i18n';
  import { loadRgba } from '../lib/images';
  import * as api from './api';
  import { flattenPng } from './flatten';
  import { hitTest } from './model/hittest';
  import { commandFor, type Command } from './model/keymap';
  import {
    addShape,
    applyStyle,
    emptyDoc,
    findShape,
    isEmpty,
    nextId,
    parseDoc,
    removeShape,
    replaceShape,
    serialize,
    setCrop,
  } from './model/shapes';
  import { FONT_FAMILY, HIGHLIGHTER_FACTOR, defaultStyle, fontFor, layoutText, toHex } from './model/style';
  import { IDLE, begin, drag, end, preview, type Gesture } from './model/tools';
  import type { Doc, Point, Shape, Style, Tool } from './model/types';
  import { canRedo, canUndo, commit, redo, start, undo, type History } from './model/undo';
  import { centered, fit, panBy, toImage, toScreen, zoomAt, type View } from './model/viewport';
  import { drawAnnotations, drawCropShade, drawSelection } from './render';
  import SidePanel from './SidePanel.svelte';
  import StyleBar from './StyleBar.svelte';
  import Toolbar from './Toolbar.svelte';

  type TextShape = Extract<Shape, { kind: 'text' }>;
  interface TextEdit {
    id: string | null;
    at: Point;
    value: string;
    color: string;
    fontSize: number;
  }

  const isMac = navigator.userAgent.includes('Mac');
  const density = window.devicePixelRatio || 1;

  let init = $state<api.EditorInit | null>(null);
  let failed = $state(false);
  let hist = $state.raw<History<Doc>>(start(emptyDoc(1, 1)));
  let tool = $state<Tool>('arrow');
  let style = $state<Style>(defaultStyle(density));
  let selected = $state<string | null>(null);
  let view = $state.raw<View>({ zoom: 1, panX: 0, panY: 0 });
  let viewW = $state(0);
  let viewH = $state(0);
  let notes = $state('');
  let message = $state('');
  let busy = $state(false);
  let panelOpen = $state(true);
  let confirmDelete = $state(false);
  let ocr = $state<api.OcrStatus>({ available: false });
  let text = $state<TextEdit | null>(null);
  let canvas = $state<HTMLCanvasElement>();
  let textArea = $state<HTMLTextAreaElement>();

  // Imperative drawing state (not rendered by Svelte).
  let base: HTMLCanvasElement | null = null;
  const scratch = document.createElement('canvas');
  const measureCtx = document.createElement('canvas').getContext('2d')!;
  let gesture: Gesture = IDLE;
  let panFrom: Point | null = null;
  let spaceDown = $state(false);
  let fitted = false;
  let closing = false;
  let frame = 0;
  let notesTimer = 0;

  const doc = $derived(hist.present);
  const selectedShape = $derived(selected ? (findShape(doc, selected) ?? null) : null);

  function schedule() {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      draw();
    });
  }

  $effect(() => {
    // Redraw whenever what is shown changes.
    void [doc, selected, view, viewW, viewH, tool, text];
    schedule();
  });

  $effect(() => {
    if (init && viewW > 0 && viewH > 0 && !fitted) {
      fitted = true;
      fitView();
    }
  });

  function draw() {
    if (!canvas || !base || !init) return;
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.round(viewW * dpr));
    const h = Math.max(1, Math.round(viewH * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const ctx = canvas.getContext('2d')!;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, w, h);
    ctx.setTransform(dpr * view.zoom, 0, 0, dpr * view.zoom, dpr * view.panX, dpr * view.panY);
    // Crisp pixels when zoomed in, smooth when zoomed out.
    ctx.imageSmoothingEnabled = view.zoom * dpr < 2;
    ctx.drawImage(base, 0, 0);
    let shown = preview(doc, gesture);
    if (text?.id) shown = removeShape(shown, text.id);
    drawAnnotations(ctx, base, shown, scratch);
    const crop = gesture.kind === 'crop' ? gesture.box : shown.crop;
    if (crop) drawCropShade(ctx, shown, crop, view.zoom);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const sel = selected ? findShape(shown, selected) : undefined;
    if (sel && tool === 'select') drawSelection(ctx, sel, view);
  }

  function apply(next: Doc) {
    hist = commit(hist, next);
  }

  function fitView() {
    if (init) view = fit(init.width, init.height, viewW, viewH, 1 / density);
  }

  function local(e: MouseEvent): Point {
    const r = canvas!.getBoundingClientRect();
    return { x: e.clientX - r.x, y: e.clientY - r.y };
  }

  function onPointerDown(e: PointerEvent) {
    if (!base || !canvas) return;
    if (text) {
      commitText();
      return;
    }
    const s = local(e);
    if (e.button === 1 || (e.button === 0 && spaceDown)) {
      panFrom = s;
      canvas.setPointerCapture(e.pointerId);
      return;
    }
    if (e.button !== 0) return;
    canvas.setPointerCapture(e.pointerId);
    const p = toImage(view, s.x, s.y);
    const tol = 6 / view.zoom;
    if (tool === 'picker') {
      pickColor(p);
      return;
    }
    if (tool === 'text') {
      const id = hitTest(doc, p, tol);
      const hit = id ? findShape(doc, id) : undefined;
      openText(p, hit?.kind === 'text' ? hit : undefined);
      return;
    }
    const r = begin(doc, tool, style, p, selected, tol);
    selected = r.selected;
    if (r.doc) apply(r.doc);
    gesture = r.gesture;
    schedule();
  }

  function onPointerMove(e: PointerEvent) {
    const s = local(e);
    if (panFrom) {
      view = panBy(view, s.x - panFrom.x, s.y - panFrom.y);
      panFrom = s;
      return;
    }
    if (gesture.kind === 'idle') return;
    gesture = drag(gesture, toImage(view, s.x, s.y), e.shiftKey);
    schedule();
  }

  function onPointerUp() {
    if (panFrom) {
      panFrom = null;
      return;
    }
    if (gesture.kind === 'idle') return;
    const r = end(doc, gesture);
    gesture = IDLE;
    if (r) {
      apply(r.doc);
      selected = r.selected;
    }
    schedule();
  }

  function onDoubleClick(e: MouseEvent) {
    if (tool !== 'select' || !base) return;
    const s = local(e);
    const p = toImage(view, s.x, s.y);
    const id = hitTest(doc, p, 6 / view.zoom);
    const hit = id ? findShape(doc, id) : undefined;
    if (hit?.kind === 'text') openText(p, hit);
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const s = local(e);
    if (e.ctrlKey || e.metaKey) view = zoomAt(view, Math.exp(-e.deltaY * 0.01), s.x, s.y);
    else view = panBy(view, -e.deltaX, -e.deltaY);
  }

  function measureText(value: string, fontSize: number) {
    measureCtx.font = fontFor(fontSize);
    return layoutText(value, fontSize, (line) => measureCtx.measureText(line).width);
  }

  function openText(at: Point, existing?: TextShape) {
    selected = existing?.id ?? null;
    text = existing
      ? { id: existing.id, at: { x: existing.box.x, y: existing.box.y }, value: existing.text, color: existing.color, fontSize: existing.fontSize }
      : { id: null, at, value: '', color: style.color, fontSize: style.fontSize };
    queueMicrotask(() => textArea?.focus());
  }

  function commitText() {
    const edit = text;
    if (!edit) return;
    text = null;
    const value = edit.value.replace(/\s+$/, '');
    if (!value) {
      if (edit.id) apply(removeShape(doc, edit.id));
      selected = null;
      return;
    }
    const lay = measureText(value, edit.fontSize);
    const shape: Shape = {
      id: edit.id ?? nextId(doc),
      kind: 'text',
      box: { x: edit.at.x, y: edit.at.y, width: lay.width, height: lay.height },
      text: value,
      color: edit.color,
      fontSize: edit.fontSize,
    };
    apply(edit.id ? replaceShape(doc, shape) : addShape(doc, shape));
    selected = shape.id;
  }

  function setStyle(patch: Partial<Style>) {
    style = { ...style, ...patch };
    if (text) {
      if (patch.color) text.color = patch.color;
      if (patch.fontSize) text.fontSize = patch.fontSize;
    }
    const current = selectedShape;
    if (!current) return;
    const shapePatch =
      current.kind === 'highlighter' && patch.width !== undefined ? { ...patch, width: patch.width * HIGHLIGHTER_FACTOR } : patch;
    let next = applyStyle(current, shapePatch);
    if (next.kind === 'text') {
      const lay = measureText(next.text, next.fontSize);
      next = { ...next, box: { ...next.box, width: lay.width, height: lay.height } };
    }
    if (JSON.stringify(next) !== JSON.stringify(current)) apply(replaceShape(doc, next));
  }

  function setTool(next: Tool) {
    commitText();
    tool = next;
    if (next !== 'select') selected = null;
    message = '';
  }

  function pickColor(p: Point) {
    if (!base || p.x < 0 || p.y < 0 || p.x >= base.width || p.y >= base.height) return;
    const [r, g, b] = base.getContext('2d')!.getImageData(Math.floor(p.x), Math.floor(p.y), 1, 1).data;
    const color = toHex(r, g, b);
    setStyle({ color });
    message = t('editor.picked', { color });
  }

  function run(cmd: Command) {
    switch (cmd.kind) {
      case 'tool':
        setTool(cmd.tool);
        break;
      case 'undo':
        if (canUndo(hist)) {
          hist = undo(hist);
          selected = null;
        }
        break;
      case 'redo':
        if (canRedo(hist)) {
          hist = redo(hist);
          selected = null;
        }
        break;
      case 'copy':
      case 'save':
      case 'saveAs':
        void act(cmd.kind);
        break;
      case 'delete':
        if (selected) {
          apply(removeShape(doc, selected));
          selected = null;
        }
        break;
      case 'zoomIn':
        view = zoomAt(view, 1.25, viewW / 2, viewH / 2);
        break;
      case 'zoomOut':
        view = zoomAt(view, 0.8, viewW / 2, viewH / 2);
        break;
      case 'zoomFit':
        fitView();
        break;
      case 'zoomActual':
        if (init) view = centered(1 / density, init.width, init.height, viewW, viewH);
        break;
      case 'escape':
        if (gesture.kind !== 'idle') {
          gesture = IDLE;
          schedule();
        } else {
          selected = null;
        }
        break;
      case 'close':
        void requestClose();
        break;
    }
  }

  function onKeyDown(e: KeyboardEvent) {
    if (confirmDelete) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest('textarea, input, select')) {
      if (text && e.key === 'Escape') {
        e.preventDefault();
        commitText();
      }
      return;
    }
    if (e.code === 'Space') {
      spaceDown = true;
      e.preventDefault();
      return;
    }
    const cmd = commandFor(e, isMac);
    if (!cmd) return;
    e.preventDefault();
    run(cmd);
  }

  function onKeyUp(e: KeyboardEvent) {
    if (e.code === 'Space') spaceDown = false;
  }

  function replyText(r: api.SaveReply): string {
    if (r.status === 'saved') return t('editor.saved');
    if (r.status === 'no_folder') return t('editor.notSavedNoFolder');
    return '';
  }

  async function act(action: api.EditorAction) {
    if (busy || !base) return;
    if (action === 'delete') {
      confirmDelete = true;
      return;
    }
    commitText();
    busy = true;
    message = action === 'reveal' ? '' : t('editor.working');
    try {
      switch (action) {
        case 'copy':
          await api.copyPng(await flattenPng(doc, base));
          message = t('editor.copied');
          break;
        case 'save':
          message = replyText(await api.save(await flattenPng(doc, base)));
          break;
        case 'saveAs':
          message = replyText(await api.saveAs(await flattenPng(doc, base)));
          break;
        case 'reveal':
          await api.reveal();
          break;
      }
    } catch (err) {
      message = t('common.failed', { reason: String(err) });
    } finally {
      busy = false;
    }
  }

  async function deleteCapture() {
    confirmDelete = false;
    closing = true;
    try {
      await api.remove();
    } catch (err) {
      closing = false;
      message = t('common.failed', { reason: String(err) });
    }
  }

  async function requestClose() {
    if (closing) return;
    closing = true;
    commitText();
    window.clearTimeout(notesTimer);
    try {
      await api.close(isEmpty(doc) ? null : serialize(doc), notes);
    } catch {
      closing = false;
      message = t('editor.closeFailed');
    }
  }

  function onNotes(value: string) {
    notes = value;
    window.clearTimeout(notesTimer);
    notesTimer = window.setTimeout(() => {
      api.setNotes(notes).catch(() => {});
    }, 800);
  }

  async function load() {
    try {
      const i = await api.init();
      if (!i) {
        failed = true;
        return;
      }
      base = await loadRgba(i.imageUrl, i.width, i.height);
      hist = start(parseDoc(i.annotations, i.width, i.height));
      notes = i.notes;
      init = i;
      ocr = await api.ocrStatus().catch(() => ({ available: false }));
    } catch {
      failed = true;
    }
  }

  onMount(() => {
    void load();
    const unlisten = api.onCloseRequested(() => void requestClose());
    const wheel = (e: WheelEvent) => onWheel(e);
    const target = canvas;
    target?.addEventListener('wheel', wheel, { passive: false });
    return () => {
      void unlisten.then((f) => f());
      target?.removeEventListener('wheel', wheel);
    };
  });
</script>

<svelte:window onkeydown={onKeyDown} onkeyup={onKeyUp} onblur={() => (spaceDown = false)} />

<div class="editor" class:panel-open={panelOpen}>
  <Toolbar
    {tool}
    {busy}
    canUndo={canUndo(hist)}
    canRedo={canRedo(hist)}
    {panelOpen}
    onTool={setTool}
    onUndo={() => run({ kind: 'undo' })}
    onRedo={() => run({ kind: 'redo' })}
    onAction={(a) => void act(a)}
    onTogglePanel={() => (panelOpen = !panelOpen)}
  />
  <StyleBar
    {tool}
    {style}
    selected={selectedShape}
    hasCrop={doc.crop !== null}
    {density}
    onStyle={setStyle}
    onResetCrop={() => apply(setCrop(doc, null))}
  />
  <div class="stage" dir="ltr" bind:clientWidth={viewW} bind:clientHeight={viewH}>
    <canvas
      bind:this={canvas}
      class="canvas"
      class:pan={spaceDown}
      data-tool={tool}
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={onPointerUp}
      ondblclick={onDoubleClick}
    ></canvas>
    {#if text}
      {@const pos = toScreen(view, text.at.x, text.at.y)}
      {@const lay = measureText(text.value || ' ', text.fontSize)}
      <textarea
        bind:this={textArea}
        bind:value={text.value}
        class="text-edit"
        rows={lay.lines.length}
        placeholder={t('editor.textPlaceholder')}
        style="transform: translate({pos.x}px, {pos.y}px); inline-size: {Math.max(120, lay.width * view.zoom + 24)}px; font: 600 {text.fontSize * view.zoom}px/1.25 {FONT_FAMILY}; color: {text.color};"
        onblur={commitText}
      ></textarea>
    {/if}
    {#if failed}
      <p class="state error">{t('editor.failed')}</p>
    {:else if !init}
      <p class="state muted">{t('common.loading')}</p>
    {/if}
  </div>
  {#if panelOpen}
    <SidePanel
      {notes}
      historyOn={init?.historyId != null}
      {ocr}
      {onNotes}
      onRecognize={() => api.ocrRecognize(doc.crop)}
      onCopyText={(value) => api.copyText(value)}
    />
  {/if}
  <footer class="status">
    {#if init}
      <span>{t('editor.status.size', { width: init.width, height: init.height })}</span>
      <span>{t('editor.status.zoom', { zoom: Math.round(view.zoom * density * 100) })}</span>
    {/if}
    <span class="message" role="status">{message}</span>
  </footer>
</div>

<ConfirmDialog
  open={confirmDelete}
  title={t('editor.deleteTitle')}
  message={init?.historyId != null ? t('editor.deleteMessage') : t('editor.deleteMessageNoHistory')}
  confirmLabel={t('common.delete')}
  danger
  onconfirm={() => void deleteCapture()}
  oncancel={() => (confirmDelete = false)}
/>

<style>
  .editor {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto auto minmax(0, 1fr) auto;
    block-size: 100%;
  }

  .editor.panel-open {
    grid-template-columns: minmax(0, 1fr) 280px;
  }

  .stage {
    position: relative;
    overflow: hidden;
    background: var(--canvas);
  }

  .canvas {
    position: absolute;
    inset: 0;
    display: block;
    inline-size: 100%;
    block-size: 100%;
    cursor: crosshair;
    touch-action: none;
  }

  .canvas[data-tool='select'] {
    cursor: default;
  }

  .canvas[data-tool='text'] {
    cursor: text;
  }

  .canvas.pan {
    cursor: grab;
  }

  .text-edit {
    position: absolute;
    inset-block-start: 0;
    inset-inline-start: 0;
    min-block-size: 0;
    margin: 0;
    padding: 0;
    border: 1px dashed var(--accent);
    border-radius: 0;
    background: transparent;
    resize: none;
    overflow: hidden;
    outline: none;
    white-space: pre;
  }

  .state {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
  }

  .status {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 16px;
    padding-block: 4px;
    padding-inline: 12px;
    border-block-start: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-muted);
    font-size: 12px;
  }

  .message {
    margin-inline-start: auto;
  }
</style>
```

- [ ] **Step 5: Check and build**

```bash
pnpm check && pnpm test && pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
pnpm tauri build --debug --no-bundle
```
Expected: no TypeScript errors; all vitest suites pass (the CSS guard now also scans `editor/` and `lib/`); `dist/editor.html` exists; the app builds. Fix any Svelte compiler warning printed by `pnpm build` before committing.

- [ ] **Step 6: Commit**

```bash
git add vite.config.ts ui
git commit -m "feat(editor): Add the editor window with tools, style bar, notes and actions

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 7: OWNER RUN — editor on macOS**

Ask the owner to run `pnpm tauri dev` from the repo root, then check and report pass/fail per item:
1. **Alt+Shift+1**, drag a region: the editor window opens in front, centred, with the capture sharp (a Retina capture shows at real size when it fits). No toast and no clipboard change yet (Copy/Save happen in the editor).
2. Each tool once: arrow, line, rectangle (with and without Fill), ellipse, pen, highlighter (text underneath stays readable), text (multi-line; click outside to finish; with the select tool, double-click it to edit), steps (place 3, delete the 2nd with the select tool + Delete key: the 3rd becomes 2), blur and pixelate over text (unreadable), spotlight (everything else dims), crop (outside area shaded; "Reset crop" in the style bar), color picker (click the image; the next shape uses that color).
3. Shift while dragging: lines snap to 45°, rectangles/ellipses become squares/circles.
4. Select tool: move a shape, resize a rectangle by a corner and an arrow by an end; with a shape selected, change color/stroke and see it update.
5. ⌘Z repeatedly undoes everything back to the clean capture; ⌘⇧Z redoes it all.
6. Zoom: ⌘= / ⌘− / ⌘0 (fit) / ⌘1 (actual size); pinch and ⌘+scroll zoom at the pointer; two-finger scroll and Space+drag pan.
7. ⌘C (or Copy): paste into Preview (File → New from Clipboard): annotations included, cropped if a crop is set, at native resolution (Retina: twice the point size).
8. ⌘S with no save folder set: a folder picker opens; pick `/tmp`; status says "Saved."; `/tmp/<app>_<stamp>_<rand>.png` exists. ⌘S again after another change: the same file is replaced (no `(2)` file). Save As… with a `.jpg` name: a JPEG is written.
9. Open folder: Finder shows the saved file selected.
10. Type notes, close the window with its close button: it closes at once. Then quit SnapJaw, add `"accelerator": "Alt+Shift+L"` to the `open_last` entry in `~/Library/Application Support/org.snapjaw.desktop/settings.json`, start again and press **Alt+Shift+L**: the last capture opens with its shapes still editable and the notes back.
11. Delete → confirm: the window closes and the image is gone from `~/Library/Application Support/org.snapjaw.desktop/history/<MM-YYYY>/`.
12. Switch macOS to Dark appearance: the editor follows. Pin is disabled with a tooltip; the OCR panel says it arrives in a later version.
13. **Alt+Shift+4** (all screens): the editor opens; Copy completes (report roughly how long it takes).
14. `~/Library/Logs/org.snapjaw.desktop/snapjaw.log` has `editor image saved` lines with sizes only (no names, paths or notes).

---
