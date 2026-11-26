# SnapJaw 1c-ii — Preview, History, Settings and First-Run Windows Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The remaining phase-1 windows: the copy-with-preview thumbnail, the history window (grid, search, filters, star/delete/copy/open, multi-select, storage, clear all), the settings window with its six tabs (including the hotkey table with conflict and "in use" flags, live file-name preview, and "Move existing history / Start fresh here"), and a first-run window that replaces 1b-ii's native dialog. The tray gains "Open History…", "Open Last Capture" and "Settings…".

**Architecture:** As 1c-i: pure TypeScript modules (`query.ts`, `select.ts`, `form.ts`, `hotkeys.ts`) hold the window logic and are tested with vitest; Svelte components stay thin. Rust adds small modules per window (`preview.rs`, `history_view.rs`, `settings_view.rs`, `welcome.rs`) whose pure parts are unit-tested; every command is on the per-window ACL from 1c-i.

**Tech Stack:** as 1c-i.

**Spec:** `docs/superpowers/specs/2026-11-26-snapjaw-design.md` §3–§5 · **Before this:** `2026-11-26-snapjaw-1c-i-editor.md` (all 8 tasks done) · **Index:** `2026-11-26-snapjaw-1c-ui-windows.md`

## Global Constraints

Every Global Constraint of plan 1c-i applies unchanged (toolchain via `PATH="$HOME/.cargo/bin:$PATH"`, `pnpm build` before cargo, approved dependencies only, privacy and logging rules, folder permissions, IPC least privilege through `command_list.rs` + capabilities + `acl_tests.rs`, unchanged CSP, async commands for window creation, externalised strings and logical CSS, OWNER RUN rule, pre-commit checks, commit format, never push). In addition:

- History items cross IPC as ids, sizes, dates, mode, flags and `snapjaw://` URLs only: no file paths, no app names, no OCR text. Folder paths cross IPC only where the user sees or picks them (save folder, history location).
- A history move holds the history lock for the whole copy, so no capture can land in the old store half-way (a capture taken meanwhile waits).

## Assumed from 1c-i and 1b-ii

Everything listed in 1c-i "Assumed from 1b-ii"; from 1b-ii also `app/src/tray.rs` (Task 7 text; replaced as a whole in Task 2 here), `app/src/permissions.rs` (Task 7 text: `ensure_screen_capture`, macOS-only `explain_missing`, calls to `objc2_core_graphics::CGPreflightScreenCaptureAccess` / `CGRequestScreenCaptureAccess`) and `docs/superpowers/followups/1b-app-shell-followups.md` (Task 10). Plus every interface 1c-i produced: `docs::{Doc, Docs}`, `media::{Part, doc_path, history_path, url}`, `reveal::{Target, run}`, `output_files`, `windows::{Spec, EDITOR, HISTORY, SETTINGS, WELCOME, HISTORY_LABEL, SETTINGS_LABEL, WELCOME_LABEL, focus, open}`, `work::blocking`, `clip::{png_body, write_image, copy_png}`, `editor::{label, show, open_history_item, open_last}`, `actions::run`, `HistoryStore::{stats, clear, copy_to}`, `Relocation::{remove_old, remove_copy, new_root}`, the `history:changed` event, `command_list::COMMANDS`, `acl_tests::{CAPABILITIES, NOT_YET_GRANTED}`, and on the UI side `lib/{i18n, page, theme, images, format, icons, Icon.svelte, ConfirmDialog.svelte, settings-types}`, `editor/{flatten, model/shapes}`. In `lib.rs` `setup`, the handlers block reads:
```rust
    let mut state = AppState::new(paths, store, settings.clone(), history);
    // Plan 1c: these windows take over after a capture (see dispatch::route).
    state.handlers.editor = Some(Box::new(editor::open_delivered));
    app.manage(state);
```

## File structure

```
app/src/preview.rs                 # copy-with-preview window + commands          (T1)
app/capabilities/preview.json                                                     (T1)
ui/preview.html, ui/src/preview/{main.ts,api.ts,Preview.svelte}                   (T1)
app/src/history_view.rs            # history window commands                      (T2)
app/src/tray.rs                    # + Open History, Open Last Capture, Settings  (T2)
app/capabilities/history.json                                                     (T2)
ui/src/history/{query.ts,select.ts} (+ tests)                                     (T3)
ui/history.html, ui/src/history/{main.ts,api.ts,History.svelte,Card.svelte}       (T4)
app/src/settings_view.rs           # settings window commands, history move       (T5)
app/src/permissions.rs             # + status, open pane                          (T5)
app/capabilities/settings.json                                                    (T5)
ui/src/settings/{form.ts,hotkeys.ts} (+ tests)                                    (T6)
ui/settings.html, ui/src/settings/{main.ts,api.ts,Settings.svelte,
  General,Capture,Hotkeys,HotkeyRecorder,Output,HistoryTab,Permissions}.svelte    (T7)
app/src/welcome.rs, app/capabilities/welcome.json                                 (T8)
ui/welcome.html, ui/src/welcome/{main.ts,Welcome.svelte}                          (T8)
docs/superpowers/followups/1c-ui-followups.md                                     (T8)
```

---
### Task 1: Copy-with-preview window

**Files:**
- Create: `app/src/preview.rs`, `app/capabilities/preview.json`, `ui/preview.html`, `ui/src/preview/main.ts`, `ui/src/preview/api.ts`, `ui/src/preview/Preview.svelte`, `ui/src/lib/i18n/preview.en.ts`
- Modify: `app/src/lib.rs`, `app/src/command_list.rs`, `app/src/acl_tests.rs`, `ui/src/lib/i18n/index.ts`, `vite.config.ts`

**Interfaces:**
- Consumes: `docs`, `media`, `editor::{label, show}` (1c-i); `state::{Delivered, lock}` (1b-ii).
- Produces:
  - `preview::show_delivered(&AppHandle, &Delivered)` — the `AfterCaptureHandlers.preview` handler. The shell has already copied the image and stored it in history (1b `dispatch::steps` for `CopyWithPreview`); this shows a 240×176 borderless, always-on-top, non-focused thumbnail in the bottom-end corner of the primary monitor's work area. A new capture replaces the shown one.
  - `preview::corner(work_pos, work_size, scale, size, margin) -> (i32, i32)` (physical top-left)
  - `preview::Preview` (managed state: the doc id on show), `preview::dismiss(&AppHandle)`
  - Commands (preview window only): `preview_init() -> Option<{ thumbUrl, width, height }>`, `preview_open()` (hides the preview, opens the editor on the same doc), `preview_dismiss()`
  - Event Rust → preview: `preview:show`
- Behaviour: the thumbnail hides after 6 s unless the pointer is over it; clicking it opens the editor; × dismisses.

- [ ] **Step 1: Write the failing test**

`app/src/preview.rs` (test only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sits_in_the_bottom_end_corner_of_the_work_area() {
        assert_eq!(corner((0, 0), (1000, 800), 1.0, SIZE, MARGIN), (744, 608));
        // A Retina work area left of the primary, below a 25 px menu bar.
        assert_eq!(
            corner((-1920, 25), (1920, 1055), 2.0, SIZE, MARGIN),
            (-512, 696)
        );
    }
}
```
Add `pub mod preview;` to `app/src/lib.rs`.

- [ ] **Step 2: Run and confirm it fails**

Run: `pnpm build && cargo test -p snapjaw-app preview`
Expected: compile errors (`corner`, `SIZE`, `MARGIN` missing).

- [ ] **Step 3: Implement the module**

Above the test in `app/src/preview.rs`:
```rust
//! "Copy + thumbnail preview" (spec §2): the shell has already copied the capture
//! and stored it in history; a small thumbnail appears in the corner, and clicking
//! it opens the editor on the same capture.

use crate::docs::{Doc, Docs};
use crate::editor;
use crate::media::{self, Part};
use crate::state::{Delivered, lock};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

pub const LABEL: &str = "preview";
/// Logical window size.
pub const SIZE: (f64, f64) = (240.0, 176.0);
/// Logical gap to the corner of the work area.
pub const MARGIN: f64 = 16.0;

/// The doc the preview shows, if any.
#[derive(Default)]
pub struct Preview(Mutex<Option<u64>>);

/// Physical top-left for a window of logical `size` in the bottom-end corner of a
/// work area given in physical pixels.
pub fn corner(
    work_pos: (i32, i32),
    work_size: (u32, u32),
    scale: f64,
    size: (f64, f64),
    margin: f64,
) -> (i32, i32) {
    let w = (size.0 * scale).round() as i32;
    let h = (size.1 * scale).round() as i32;
    let m = (margin * scale).round() as i32;
    (
        work_pos.0 + work_size.0 as i32 - w - m,
        work_pos.1 + work_size.1 as i32 - h - m,
    )
}

/// After-capture handler for "Copy + thumbnail preview" (registered in `lib.rs`).
pub fn show_delivered(app: &AppHandle, delivered: &Delivered) {
    let doc = Doc::new(
        Arc::new(delivered.image.clone()),
        delivered.history_id,
        delivered.file_stem.clone(),
    );
    let id = app.state::<Docs>().insert(doc);
    let previous = lock(&app.state::<Preview>().0).replace(id);
    if let Some(old) = previous {
        release(app, old);
    }
    if let Err(e) = show(app) {
        tracing::warn!(error = %e, "preview window could not be shown");
        dismiss(app);
    }
}

/// Forget a doc the preview no longer shows, unless an editor opened it.
fn release(app: &AppHandle, doc_id: u64) {
    if app.get_webview_window(&editor::label(doc_id)).is_none() {
        app.state::<Docs>().remove(doc_id);
    }
}

fn show(app: &AppHandle) -> tauri::Result<()> {
    let window = match app.get_webview_window(LABEL) {
        Some(w) => w,
        None => build(app)?,
    };
    if let Some(monitor) = app.primary_monitor()? {
        let area = monitor.work_area();
        let (x, y) = corner(
            (area.position.x, area.position.y),
            (area.size.width, area.size.height),
            monitor.scale_factor(),
            SIZE,
            MARGIN,
        );
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    // An already loaded page reloads its thumbnail; a new one loads it on start.
    window.emit_to(LABEL, "preview:show", ())?;
    window.show()
}

fn build(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("preview.html".into()))
        .title("SnapJaw")
        .inner_size(SIZE.0, SIZE.1)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .focused(false)
        .visible(false)
        .shadow(true)
        .build()
}

/// Hide the preview and forget its doc unless the editor took it.
pub fn dismiss(app: &AppHandle) {
    let id = lock(&app.state::<Preview>().0).take();
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
    if let Some(id) = id {
        release(app, id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewInit {
    pub thumb_url: String,
    pub width: u32,
    pub height: u32,
}

#[tauri::command]
pub fn preview_init(app: AppHandle) -> Option<PreviewInit> {
    let id = (*lock(&app.state::<Preview>().0))?;
    let image = app.state::<Docs>().image(id)?;
    Some(PreviewInit {
        thumb_url: media::url(cfg!(windows), &media::doc_path(id, Part::Thumb)),
        width: image.width(),
        height: image.height(),
    })
}

/// Click on the thumbnail: open the editor on the same capture.
#[tauri::command]
pub async fn preview_open(app: AppHandle) -> Result<(), String> {
    let id = lock(&app.state::<Preview>().0).take();
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
    let Some(id) = id else {
        return Ok(());
    };
    editor::show(&app, id).map_err(|e| {
        tracing::warn!(error = %e, "editor window could not be opened");
        app.state::<Docs>().remove(id);
        "The editor could not be opened.".to_string()
    })
}

#[tauri::command]
pub fn preview_dismiss(app: AppHandle) {
    dismiss(&app);
}
```

- [ ] **Step 4: Register it**

`app/src/lib.rs`:
- In `setup`, after `state.handlers.editor = Some(Box::new(editor::open_delivered));` add `state.handlers.preview = Some(Box::new(preview::show_delivered));`, and after `app.manage(docs::Docs::default());` add `app.manage(preview::Preview::default());`.
- Add to `generate_handler![…]`: `preview::preview_init, preview::preview_open, preview::preview_dismiss,`.

`app/src/command_list.rs`: append `"preview_init", "preview_open", "preview_dismiss",`.

`app/capabilities/preview.json`:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "preview",
  "description": "Copy + thumbnail preview: its own three commands and settings for theme.",
  "windows": ["preview"],
  "permissions": [
    "core:event:default",
    "allow-get-settings",
    "allow-preview-init",
    "allow-preview-open",
    "allow-preview-dismiss"
  ]
}
```

`app/src/acl_tests.rs`: add `("preview", include_str!("../capabilities/preview.json")),` to `CAPABILITIES`.

- [ ] **Step 5: The page**

`ui/src/lib/i18n/preview.en.ts`:
```ts
export const preview = {
  'preview.copied': 'Copied. Click to edit.',
  'preview.open': 'Open in the editor',
  'preview.alt': 'Preview of the capture',
  'preview.dismiss': 'Dismiss',
} as const;
```
In `ui/src/lib/i18n/index.ts` add `import { preview } from './preview.en';` and include `...preview` in `en`.

`ui/preview.html`:
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>SnapJaw</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/preview/main.ts"></script>
  </body>
</html>
```

`ui/src/preview/main.ts`:
```ts
import { boot } from '../lib/page';
import Preview from './Preview.svelte';

void boot(Preview);
```

`ui/src/preview/api.ts`:
```ts
import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';

export interface PreviewInit {
  thumbUrl: string;
  width: number;
  height: number;
}

export const init = () => invoke<PreviewInit | null>('preview_init');
export const open = () => invoke<void>('preview_open');
export const dismiss = () => invoke<void>('preview_dismiss');

export function onShow(handler: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen('preview:show', () => handler());
}
```

`ui/src/preview/Preview.svelte`:
```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../lib/Icon.svelte';
  import { t } from '../lib/i18n';
  import * as api from './api';

  const VISIBLE_MS = 6000;

  let info = $state<api.PreviewInit | null>(null);
  let hovered = false;
  let timer = 0;

  function arm() {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => {
      if (!hovered) void api.dismiss();
    }, VISIBLE_MS);
  }

  async function refresh() {
    info = await api.init();
    arm();
  }

  onMount(() => {
    void refresh();
    const unlisten = api.onShow(() => void refresh());
    return () => {
      window.clearTimeout(timer);
      void unlisten.then((f) => f());
    };
  });
</script>

<svelte:body
  onmouseenter={() => {
    hovered = true;
    window.clearTimeout(timer);
  }}
  onmouseleave={() => {
    hovered = false;
    arm();
  }}
/>

<div class="preview">
  {#if info}
    <button class="thumb" title={t('preview.open')} aria-label={t('preview.open')} onclick={() => void api.open()}>
      <img src={info.thumbUrl} alt={t('preview.alt')} draggable="false" />
    </button>
    <div class="bar">
      <span>{t('preview.copied')}</span>
      <button class="icon ghost" title={t('preview.dismiss')} aria-label={t('preview.dismiss')} onclick={() => void api.dismiss()}>
        <Icon name="close" size={14} />
      </button>
    </div>
  {/if}
</div>

<style>
  .preview {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    block-size: 100%;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
  }

  .thumb {
    padding: 4px;
    border: none;
    border-radius: 0;
    background: var(--canvas);
  }

  .thumb img {
    max-inline-size: 100%;
    max-block-size: 100%;
    object-fit: contain;
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-block: 2px;
    padding-inline: 8px;
    font-size: 12px;
  }
</style>
```

In `vite.config.ts`, add `'preview'` to `pages`.

- [ ] **Step 6: Build and test**

```bash
pnpm check && pnpm test && pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
pnpm tauri build --debug --no-bundle
```
Expected: clean; `preview::tests` and both `acl_tests` pass; `dist/preview.html` exists.

- [ ] **Step 7: Commit**

```bash
git add app/src app/capabilities ui vite.config.ts
git commit -m "feat(app): Add the copy-with-preview thumbnail window

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 8: OWNER RUN — preview on macOS**

Ask the owner to quit SnapJaw, set `"default_action": "copy_with_preview"` under `output` in `~/Library/Application Support/org.snapjaw.desktop/settings.json`, run `pnpm tauri dev`, and check:
1. **Alt+Shift+1** + drag: a thumbnail appears in the bottom-right corner of the main screen above the Dock, without taking keyboard focus from the app you were in; the clipboard already holds the capture.
2. Leave it: it disappears after about 6 s. Capture again and keep the pointer on it: it stays until the pointer leaves (then 6 s).
3. Capture twice quickly: the second thumbnail replaces the first.
4. Click the thumbnail: the editor opens on that capture; the thumbnail is gone.
5. × dismisses it.
Then set `default_action` back to `"open_editor"`.

---
### Task 2: History backend, window opener, tray items and the History hotkey

**Files:**
- Create: `app/src/history_view.rs`, `app/capabilities/history.json`
- Modify: `app/src/lib.rs`, `app/src/command_list.rs`, `app/src/acl_tests.rs`, `app/src/actions.rs`, `app/src/registration.rs`, `app/src/tray.rs`

**Interfaces:**
- Consumes: `HistoryStore::{list, stats, set_starred, delete, clear, get}` (core), `editor::open_history_item`, `clip::write_image`, `media`, `windows`, `work` (1c-i).
- Produces:
  - `history_view::PAGE = 120`; `HistoryQuery { text, mode, starredOnly, fromMs, toMs, offset }` (camelCase JSON, all optional); `to_filter(&HistoryQuery) -> ListFilter`; `HistoryItem { id, createdAt, mode, width, height, starred, sizeBytes, edited, hasNotes, thumbUrl, imageUrl }`; `to_item(&CaptureRecord, windows_os) -> HistoryItem`; `history_view::open_window(&AppHandle)`
  - Commands (history window): `history_list(query) -> { enabled, available, items, more }`, `history_stats() -> { enabled, count, bytes, maxBytes }`, `history_set_starred(id, starred)`, `history_delete(ids) -> u32`, `history_clear(includeStarred) -> u64`, `history_open(id)`, `history_copy(id)` (the stored original), `history_annotations(id) -> Option<String>`; the history window also gets `copy_png` (to copy an edited capture flattened in the page) and `get_settings`
  - Mutations emit `history:changed`.
  - Tray: "Open History…" and "Open Last Capture" under the capture items; `actions::run(OpenHistory)` opens the window; `registration::implemented(OpenHistory)` is true, so its default **Alt+Shift+H** is registered.

- [ ] **Step 1: Write the failing tests**

`app/src/history_view.rs` (tests only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn record() -> CaptureRecord {
        CaptureRecord {
            id: 42,
            created_at: 1_795_000_000_000,
            mode: CaptureMode::Window,
            width: 800,
            height: 600,
            image_path: PathBuf::from("/private/history/11-2026/secret_name.png"),
            thumb_path: PathBuf::from("/private/history/11-2026/secret_name.thumb.png"),
            annotations: Some("{}".into()),
            notes: "  ".into(),
            ocr_text: "private words".into(),
            starred: true,
            size_bytes: 1234,
            app: Some("Secret App".into()),
        }
    }

    #[test]
    fn query_becomes_a_filter() {
        let q: HistoryQuery =
            serde_json::from_str(r#"{"text":"  invoice  ","mode":"window","starredOnly":true,"offset":120}"#)
                .unwrap();
        let f = to_filter(&q);
        assert_eq!(f.query.as_deref(), Some("invoice"));
        assert_eq!(f.mode, Some(CaptureMode::Window));
        assert!(f.starred_only);
        assert_eq!((f.limit, f.offset), (PAGE, 120));
        let blank: HistoryQuery = serde_json::from_str(r#"{"text":"   "}"#).unwrap();
        assert_eq!(to_filter(&blank).query, None);
    }

    #[test]
    fn items_carry_no_paths_names_or_text() {
        let item = to_item(&record(), false);
        assert!(item.edited && item.starred && !item.has_notes);
        assert_eq!(item.thumb_url, "snapjaw://localhost/history/42/thumb");
        let json = serde_json::to_string(&item).unwrap();
        for private in ["secret_name", "/private", "Secret App", "private words"] {
            assert!(!json.contains(private), "{private} leaked");
        }
        assert!(json.contains("\"createdAt\":1795000000000"));
    }
}
```

In `app/src/registration.rs` tests, replace `defaults_register_the_four_capture_modes` with:
```rust
    #[test]
    fn defaults_register_the_capture_modes_and_history() {
        let (reg, status) = plan(&Settings::default(), Platform::Other);
        assert_eq!(
            reg,
            vec![
                (HotkeyAction::CaptureRegion, "Alt+Shift+1".to_string()),
                (HotkeyAction::CaptureWindow, "Alt+Shift+2".to_string()),
                (HotkeyAction::CaptureScreen, "Alt+Shift+3".to_string()),
                (HotkeyAction::CaptureAllScreens, "Alt+Shift+4".to_string()),
                (HotkeyAction::OpenHistory, "Alt+Shift+H".to_string()),
            ]
        );
        assert_eq!(status[&HotkeyAction::Ocr], HotkeyStatus::Unbound);
    }

    #[test]
    fn phase_two_actions_are_not_available_yet() {
        let s = Settings {
            hotkeys: vec![HotkeyBinding::new(
                HotkeyAction::PinLast,
                Some("Alt+Shift+P"),
            )],
            ..Settings::default()
        };
        let (reg, status) = plan(&s, Platform::Other);
        assert!(reg.is_empty());
        assert_eq!(status[&HotkeyAction::PinLast], HotkeyStatus::NotAvailable);
    }
```

Add `pub mod history_view;` to `app/src/lib.rs`.

- [ ] **Step 2: Run and confirm they fail**

Run: `pnpm build && cargo test -p snapjaw-app -- history_view registration`
Expected: compile errors in `history_view`; `defaults_register_the_capture_modes_and_history` would fail once it compiles (OpenHistory not yet implemented).

- [ ] **Step 3: Implement**

Above the tests in `app/src/history_view.rs`:
```rust
//! The history window (spec §4): grid with search and filters, stats, star,
//! delete, clear all, open in the editor, copy. Items cross IPC as ids, sizes,
//! dates, mode, flags and `snapjaw://` URLs only.

use crate::clip;
use crate::editor;
use crate::flow;
use crate::media::{self, Part};
use crate::state::{AppState, lock};
use crate::windows;
use crate::work;
use serde::{Deserialize, Serialize};
use snapjaw_core::history::{CaptureRecord, ListFilter};
use snapjaw_core::mode::CaptureMode;
use tauri::{AppHandle, Emitter, Manager, State};

/// Items per request; the window asks for more with `offset`.
pub const PAGE: u32 = 120;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HistoryQuery {
    pub text: Option<String>,
    pub mode: Option<CaptureMode>,
    pub starred_only: bool,
    /// Inclusive, unix ms.
    pub from_ms: Option<i64>,
    /// Exclusive, unix ms.
    pub to_ms: Option<i64>,
    pub offset: u32,
}

pub fn to_filter(q: &HistoryQuery) -> ListFilter {
    ListFilter {
        query: q
            .text
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        mode: q.mode,
        starred_only: q.starred_only,
        from_ms: q.from_ms,
        to_ms: q.to_ms,
        limit: PAGE,
        offset: q.offset,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: i64,
    pub created_at: i64,
    pub mode: CaptureMode,
    pub width: u32,
    pub height: u32,
    pub starred: bool,
    pub size_bytes: u64,
    /// Has an annotation document (shown with an "Edited" badge).
    pub edited: bool,
    pub has_notes: bool,
    pub thumb_url: String,
    pub image_url: String,
}

pub fn to_item(r: &CaptureRecord, windows_os: bool) -> HistoryItem {
    HistoryItem {
        id: r.id,
        created_at: r.created_at,
        mode: r.mode,
        width: r.width,
        height: r.height,
        starred: r.starred,
        size_bytes: r.size_bytes,
        edited: r.annotations.is_some(),
        has_notes: !r.notes.trim().is_empty(),
        thumb_url: media::url(windows_os, &media::history_path(r.id, Part::Thumb)),
        image_url: media::url(windows_os, &media::history_path(r.id, Part::Image)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    /// The History setting.
    pub enabled: bool,
    /// The store is open (false when disabled or broken).
    pub available: bool,
    pub items: Vec<HistoryItem>,
    pub more: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryStatsView {
    pub enabled: bool,
    pub count: u64,
    pub bytes: u64,
    pub max_bytes: Option<u64>,
}

/// Open (or focus) the history window.
pub fn open_window(app: &AppHandle) {
    if let Err(e) = windows::open(app, windows::HISTORY_LABEL, &windows::HISTORY) {
        tracing::warn!(error = %e, "history window could not be opened");
        flow::toast(app, "The history window could not be opened.");
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit("history:changed", ());
}

fn read_error(e: snapjaw_core::Error) -> String {
    tracing::warn!(error = %e, "history could not be read");
    "History could not be read.".into()
}

#[tauri::command]
pub fn history_list(state: State<'_, AppState>, query: HistoryQuery) -> Result<HistoryPage, String> {
    let enabled = state.settings().history.enabled;
    let guard = lock(&state.history);
    let Some(store) = guard.as_ref() else {
        return Ok(HistoryPage {
            enabled,
            available: false,
            items: Vec::new(),
            more: false,
        });
    };
    let records = store.list(&to_filter(&query)).map_err(read_error)?;
    Ok(HistoryPage {
        enabled,
        available: true,
        more: records.len() == PAGE as usize,
        items: records.iter().map(|r| to_item(r, cfg!(windows))).collect(),
    })
}

#[tauri::command]
pub fn history_stats(state: State<'_, AppState>) -> HistoryStatsView {
    let history = state.settings().history;
    let stats = lock(&state.history)
        .as_ref()
        .and_then(|store| store.stats().ok())
        .unwrap_or_default();
    HistoryStatsView {
        enabled: history.enabled,
        count: stats.count,
        bytes: stats.bytes,
        max_bytes: history.max_size_mb.map(|mb| mb.saturating_mul(1024 * 1024)),
    }
}

#[tauri::command]
pub fn history_set_starred(app: AppHandle, id: i64, starred: bool) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        let store = guard.as_ref().ok_or("History is not available.")?;
        store.set_starred(id, starred).map_err(|e| {
            tracing::warn!(error = %e, "star could not be changed");
            "The capture could not be updated.".to_string()
        })?;
    }
    changed(&app);
    Ok(())
}

/// Delete several captures; returns how many were removed.
#[tauri::command]
pub fn history_delete(app: AppHandle, ids: Vec<i64>) -> Result<u32, String> {
    let (deleted, failed) = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        let store = guard.as_ref().ok_or("History is not available.")?;
        let mut deleted = 0u32;
        let mut failed = 0u32;
        for id in ids {
            match store.delete(id) {
                Ok(_) => deleted += 1,
                Err(snapjaw_core::Error::NotFound(_)) => {}
                Err(e) => {
                    tracing::warn!(error = %e, "deleting a capture failed");
                    failed += 1;
                }
            }
        }
        (deleted, failed)
    };
    changed(&app);
    tracing::info!(deleted, failed, "history items deleted");
    if failed > 0 {
        return Err("Some captures could not be deleted.".into());
    }
    Ok(deleted)
}

/// "Clear all" (spec §4); starred captures only with `include_starred`.
#[tauri::command]
pub fn history_clear(app: AppHandle, include_starred: bool) -> Result<u64, String> {
    let report = {
        let state = app.state::<AppState>();
        let guard = lock(&state.history);
        let store = guard.as_ref().ok_or("History is not available.")?;
        store.clear(include_starred).map_err(|e| {
            tracing::warn!(error = %e, "clearing history failed");
            "History could not be cleared completely.".to_string()
        })?
    };
    changed(&app);
    tracing::info!(
        deleted = report.deleted,
        freed_bytes = report.freed_bytes,
        include_starred,
        "history cleared"
    );
    Ok(report.deleted as u64)
}

#[tauri::command]
pub async fn history_open(app: AppHandle, id: i64) -> Result<(), String> {
    editor::open_history_item(&app, id);
    Ok(())
}

/// Copy the stored original (the page flattens edited captures itself and uses
/// `copy_png`).
#[tauri::command]
pub async fn history_copy(app: AppHandle, id: i64) -> Result<(), String> {
    work::blocking(move || {
        let path = {
            let state = app.state::<AppState>();
            let guard = lock(&state.history);
            let store = guard.as_ref().ok_or("History is not available.")?;
            store
                .get(id)
                .map_err(read_error)?
                .ok_or("That capture is no longer in history.")?
                .image_path
        };
        let image = image::open(path)
            .map_err(|e| {
                tracing::warn!(error = %e, "history image could not be read");
                "The image could not be read.".to_string()
            })?
            .to_rgba8();
        clip::write_image(&app, &image)
    })
    .await
}

#[tauri::command]
pub fn history_annotations(state: State<'_, AppState>, id: i64) -> Option<String> {
    lock(&state.history)
        .as_ref()?
        .get(id)
        .ok()
        .flatten()
        .and_then(|r| r.annotations)
}
```

`app/src/actions.rs`: add `use crate::history_view;` and the arm `HotkeyAction::OpenHistory => history_view::open_window(app),` before `other => …`.

`app/src/registration.rs`: in `implemented`, add `| HotkeyAction::OpenHistory` after `| HotkeyAction::OpenLast`, and change the doc comment to "Actions this build can run. Phase 2 (OCR, pin, colour picker, ruler) and phase 3 (scrolling) add theirs here."

Replace `app/src/tray.rs` with:
```rust
//! Tray icon and menu.

use crate::actions;
use snapjaw_core::hotkeys::HotkeyAction;
use tauri::AppHandle;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;

pub const TRAY_ID: &str = "main";

const CAPTURES: [(&str, &str, HotkeyAction); 4] = [
    (
        "capture_region",
        "Capture Region",
        HotkeyAction::CaptureRegion,
    ),
    (
        "capture_window",
        "Capture Window",
        HotkeyAction::CaptureWindow,
    ),
    (
        "capture_screen",
        "Capture Screen",
        HotkeyAction::CaptureScreen,
    ),
    (
        "capture_all",
        "Capture All Screens",
        HotkeyAction::CaptureAllScreens,
    ),
];

const WINDOWS: [(&str, &str, HotkeyAction); 2] = [
    ("open_history", "Open History…", HotkeyAction::OpenHistory),
    ("open_last", "Open Last Capture", HotkeyAction::OpenLast),
];

/// Menu item id → action.
pub fn action_for(id: &str) -> Option<HotkeyAction> {
    CAPTURES
        .iter()
        .chain(WINDOWS.iter())
        .find(|(i, _, _)| *i == id)
        .map(|(_, _, a)| *a)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    for (id, text, _) in CAPTURES {
        menu.append(&MenuItem::with_id(app, id, text, true, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    for (id, text, _) in WINDOWS {
        menu.append(&MenuItem::with_id(app, id, text, true, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        "quit",
        "Quit SnapJaw",
        true,
        None::<&str>,
    )?)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("SnapJaw")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "quit" => app.exit(0),
            id => {
                if let Some(action) = action_for(id) {
                    actions::run(app, action);
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Show or hide the tray icon to match the setting, creating it if needed.
pub fn set_visible(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    match app.tray_by_id(TRAY_ID) {
        Some(tray) => tray.set_visible(visible),
        None if visible => create(app),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_map_to_actions() {
        assert_eq!(
            action_for("capture_region"),
            Some(HotkeyAction::CaptureRegion)
        );
        assert_eq!(
            action_for("capture_all"),
            Some(HotkeyAction::CaptureAllScreens)
        );
        assert_eq!(action_for("open_history"), Some(HotkeyAction::OpenHistory));
        assert_eq!(action_for("open_last"), Some(HotkeyAction::OpenLast));
        assert_eq!(action_for("quit"), None);
    }
}
```

`app/src/lib.rs`: add to `generate_handler![…]`:
```rust
            history_view::history_list,
            history_view::history_stats,
            history_view::history_set_starred,
            history_view::history_delete,
            history_view::history_clear,
            history_view::history_open,
            history_view::history_copy,
            history_view::history_annotations,
```
`app/src/command_list.rs`: append `"history_list", "history_stats", "history_set_starred", "history_delete", "history_clear", "history_open", "history_copy", "history_annotations",`.

`app/capabilities/history.json`:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "history",
  "description": "History window: list, stats, star, delete, clear, open and copy captures; copy flattened edits; settings for theme.",
  "windows": ["history"],
  "permissions": [
    "core:event:default",
    "allow-get-settings",
    "allow-history-list",
    "allow-history-stats",
    "allow-history-set-starred",
    "allow-history-delete",
    "allow-history-clear",
    "allow-history-open",
    "allow-history-copy",
    "allow-history-annotations",
    "allow-copy-png"
  ]
}
```
`app/src/acl_tests.rs`: add `("history", include_str!("../capabilities/history.json")),` to `CAPABILITIES`.

- [ ] **Step 4: Run and confirm they pass**

```bash
pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```
Expected: clean; `history_view::tests` (2), the new registration tests, `tray::tests::menu_ids_map_to_actions` and `acl_tests` pass.

- [ ] **Step 5: Commit**

```bash
git add app/src app/capabilities
git commit -m "feat(app): Add history window commands, tray items and the History hotkey

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 3: History window logic — filters, dates, multi-select

**Files:**
- Create: `ui/src/history/query.ts`, `ui/src/history/query.test.ts`, `ui/src/history/select.ts`, `ui/src/history/select.test.ts`

**Interfaces:**
- Produces (TS):
  - `query.ts`: `Filters { text, mode: CaptureMode | 'all', starredOnly, from, to }` (dates `YYYY-MM-DD` from `<input type="date">`, `''` = open), `EMPTY_FILTERS`, `HistoryQuery` (mirror of Rust `HistoryQuery`), `dayStart(date) -> ms | null` (local midnight), `nextDayStart(date)`, `toQuery(filters, offset)` (the "to" day is inclusive: `toMs` is the next local midnight), `isFiltered(filters)`, `usagePercent(bytes, maxBytes)`
  - `select.ts`: `Selection { ids: Set<number>, anchor }`, `emptySelection()`, `click(sel, order, id, { toggle, range })` (click = only this; ⌘/Ctrl-click toggles; Shift-click selects the range from the anchor, adding to the selection when combined with ⌘/Ctrl), `selectAll(order)`, `prune(sel, order)`

- [ ] **Step 1: Write the failing tests**

`ui/src/history/query.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { EMPTY_FILTERS, dayStart, isFiltered, nextDayStart, toQuery, usagePercent } from './query';

describe('history query', () => {
  it('turns dates into local-midnight bounds, "to" inclusive', () => {
    expect(dayStart('2026-11-26')).toBe(new Date(2026, 10, 26).getTime());
    expect(nextDayStart('2026-11-30')).toBe(new Date(2026, 11, 1).getTime());
    expect(dayStart('')).toBeNull();
    expect(dayStart('26/11/2026')).toBeNull();
  });

  it('builds the command query', () => {
    expect(toQuery(EMPTY_FILTERS, 0)).toEqual({ starredOnly: false, offset: 0 });
    const q = toQuery({ text: '  invoice ', mode: 'window', starredOnly: true, from: '2026-11-01', to: '2026-11-26' }, 120);
    expect(q).toEqual({
      text: 'invoice',
      mode: 'window',
      starredOnly: true,
      fromMs: new Date(2026, 10, 1).getTime(),
      toMs: new Date(2026, 10, 27).getTime(),
      offset: 120,
    });
  });

  it('knows when filters are active and how full storage is', () => {
    expect(isFiltered(EMPTY_FILTERS)).toBe(false);
    expect(isFiltered({ ...EMPTY_FILTERS, starredOnly: true })).toBe(true);
    expect(usagePercent(512, 2048)).toBe(25);
    expect(usagePercent(5000, 2048)).toBe(100);
    expect(usagePercent(5000, null)).toBeNull();
  });
});
```

`ui/src/history/select.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { click, emptySelection, prune, selectAll } from './select';

const order = [50, 40, 30, 20, 10];
const plain = { toggle: false, range: false };
const ids = (s: { ids: Set<number> }) => [...s.ids].sort((a, b) => b - a);

describe('multi-select', () => {
  it('click selects one, toggle adds and removes', () => {
    let s = click(emptySelection(), order, 40, plain);
    expect(ids(s)).toEqual([40]);
    s = click(s, order, 20, { toggle: true, range: false });
    expect(ids(s)).toEqual([40, 20]);
    s = click(s, order, 40, { toggle: true, range: false });
    expect(ids(s)).toEqual([20]);
    expect(ids(click(s, order, 30, plain))).toEqual([30]);
  });

  it('shift selects a range from the anchor in either direction', () => {
    const s = click(emptySelection(), order, 20, plain);
    expect(ids(click(s, order, 40, { toggle: false, range: true }))).toEqual([40, 30, 20]);
    const t = click(click(emptySelection(), order, 50, plain), order, 10, { toggle: true, range: false });
    expect(ids(click(t, order, 30, { toggle: true, range: true }))).toEqual([50, 30, 20, 10]);
  });

  it('select all and prune', () => {
    expect(ids(selectAll(order))).toEqual(order);
    const s = prune(selectAll(order), [50, 10]);
    expect(ids(s)).toEqual([50, 10]);
    expect(prune(click(emptySelection(), order, 30, plain), [50]).anchor).toBeNull();
  });
});
```

- [ ] **Step 2: Run and confirm they fail**

Run: `pnpm test`
Expected: both suites fail to import.

- [ ] **Step 3: Implement**

`ui/src/history/query.ts`:
```ts
import type { CaptureMode } from '../lib/settings-types';

export interface Filters {
  text: string;
  mode: CaptureMode | 'all';
  starredOnly: boolean;
  /** `YYYY-MM-DD` or '' (no bound). */
  from: string;
  /** `YYYY-MM-DD` or '' (no bound); the whole day is included. */
  to: string;
}

export const EMPTY_FILTERS: Filters = { text: '', mode: 'all', starredOnly: false, from: '', to: '' };

/** Mirror of `history_view::HistoryQuery` (camelCase). */
export interface HistoryQuery {
  text?: string;
  mode?: CaptureMode;
  starredOnly: boolean;
  fromMs?: number;
  toMs?: number;
  offset: number;
}

/** Local midnight of `YYYY-MM-DD`, in ms. */
export function dayStart(date: string): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date);
  if (!m) return null;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return Number.isNaN(d.getTime()) ? null : d.getTime();
}

/** Local midnight of the day after `YYYY-MM-DD` (DST-safe). */
export function nextDayStart(date: string): number | null {
  const start = dayStart(date);
  if (start === null) return null;
  const d = new Date(start);
  d.setDate(d.getDate() + 1);
  return d.getTime();
}

export function toQuery(f: Filters, offset: number): HistoryQuery {
  const q: HistoryQuery = { starredOnly: f.starredOnly, offset };
  const text = f.text.trim();
  if (text) q.text = text;
  if (f.mode !== 'all') q.mode = f.mode;
  const from = dayStart(f.from);
  if (from !== null) q.fromMs = from;
  const to = nextDayStart(f.to);
  if (to !== null) q.toMs = to;
  return q;
}

export const isFiltered = (f: Filters): boolean => JSON.stringify(f) !== JSON.stringify(EMPTY_FILTERS);

/** Share of the size limit in use, 0–100; `null` without a limit. */
export function usagePercent(bytes: number, maxBytes: number | null): number | null {
  if (!maxBytes) return null;
  return Math.min(100, Math.round((bytes / maxBytes) * 100));
}
```

`ui/src/history/select.ts`:
```ts
// File-manager style multi-select over the grid's order (newest first).

export interface Selection {
  ids: Set<number>;
  anchor: number | null;
}

export interface ClickMods {
  /** ⌘ on macOS, Ctrl elsewhere. */
  toggle: boolean;
  /** Shift. */
  range: boolean;
}

export const emptySelection = (): Selection => ({ ids: new Set(), anchor: null });

export function click(sel: Selection, order: number[], id: number, mods: ClickMods): Selection {
  if (mods.range && sel.anchor !== null) {
    const a = order.indexOf(sel.anchor);
    const b = order.indexOf(id);
    if (a >= 0 && b >= 0) {
      const [lo, hi] = a < b ? [a, b] : [b, a];
      const ids = new Set(mods.toggle ? sel.ids : []);
      for (const x of order.slice(lo, hi + 1)) ids.add(x);
      return { ids, anchor: sel.anchor };
    }
  }
  if (mods.toggle) {
    const ids = new Set(sel.ids);
    if (ids.has(id)) ids.delete(id);
    else ids.add(id);
    return { ids, anchor: id };
  }
  return { ids: new Set([id]), anchor: id };
}

export const selectAll = (order: number[]): Selection => ({ ids: new Set(order), anchor: order[0] ?? null });

/** Forget ids that are no longer listed. */
export function prune(sel: Selection, order: number[]): Selection {
  const listed = new Set(order);
  return {
    ids: new Set([...sel.ids].filter((id) => listed.has(id))),
    anchor: sel.anchor !== null && listed.has(sel.anchor) ? sel.anchor : null,
  };
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `pnpm check && pnpm test`
Expected: no TypeScript errors; `query` (3) and `select` (3) pass.

- [ ] **Step 5: Commit**

```bash
git add ui/src/history
git commit -m "feat(history): Add filter, date range and multi-select logic

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 4: History window UI

**Files:**
- Create: `ui/history.html`, `ui/src/history/main.ts`, `ui/src/history/api.ts`, `ui/src/history/History.svelte`, `ui/src/history/Card.svelte`, `ui/src/lib/i18n/history.en.ts`
- Modify: `ui/src/lib/i18n/index.ts`, `vite.config.ts`

**Interfaces:**
- Consumes: Task 2 commands and `history:changed`; Task 3 modules; `editor/flatten` + `editor/model/shapes::parseDoc` (copying an edited capture flattens it in the page so the clipboard gets the annotated image).
- Behaviour: filter bar (search over OCR text + notes, mode, starred, from/to dates, clear filters) → selection bar when items are selected → grid newest first (click / ⌘-or-Ctrl-click / Shift-click select; double-click or Enter opens; Delete/Backspace deletes the selection after confirmation; ⌘/Ctrl+A selects all; Esc clears) → "Show more" paging → status bar (count, size, share of the size limit, Clear all… with "Also delete starred captures"). Per card: open, copy, pin (disabled, phase 2), star, delete. Reloads on `history:changed` and when the window gains focus.

- [ ] **Step 1: Strings, page, API**

`ui/src/lib/i18n/history.en.ts`:
```ts
export const history = {
  'history.title': 'Captures',
  'history.search': 'Search notes and recognized text',
  'history.mode': 'Mode',
  'history.mode.all': 'All modes',
  'history.starred': 'Starred',
  'history.from': 'From',
  'history.to': 'To',
  'history.clearFilters': 'Clear filters',
  'history.selected': 'Selected: {n}',
  'history.deleteSelected': 'Delete selected',
  'history.clearSelection': 'Clear selection',
  'history.open': 'Open in the editor',
  'history.copy': 'Copy',
  'history.copied': 'Copied to the clipboard.',
  'history.pin': 'Pin (coming in a later version)',
  'history.star': 'Star',
  'history.unstar': 'Remove star',
  'history.delete': 'Delete',
  'history.edited': 'Edited',
  'history.notes': 'Notes',
  'history.size': '{width} × {height}',
  'history.loadMore': 'Show more',
  'history.empty': 'No captures yet. Take one and it appears here.',
  'history.noMatches': 'No captures match these filters.',
  'history.disabled': 'History is turned off. Turn it on in Settings → History.',
  'history.unavailable': 'History is not available right now. The log file has details.',
  'history.usage': 'In history: {count} · {size}',
  'history.usageLimit': 'In history: {count} · {size} of {max}',
  'history.usageMeter': 'Share of the history size limit in use',
  'history.clearAll': 'Clear all…',
  'history.clearAllTitle': 'Clear all history?',
  'history.clearAllMessage': 'Captures in history and their files are deleted. Files you saved elsewhere are kept.',
  'history.clearAllStarred': 'Also delete starred captures',
  'history.clearAllConfirm': 'Clear history',
  'history.deleteTitle': 'Delete the selected captures ({n})?',
  'history.deleteMessage': 'They are removed from history. Files you saved elsewhere are kept.',
  'history.deleted': 'Deleted: {n}',
} as const;
```
In `ui/src/lib/i18n/index.ts` add `import { history } from './history.en';` and include `...history` in `en`.

`ui/history.html`:
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>SnapJaw History</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/history/main.ts"></script>
  </body>
</html>
```

`ui/src/history/main.ts`:
```ts
import { boot } from '../lib/page';
import History from './History.svelte';

void boot(History);
```

`ui/src/history/api.ts`:
```ts
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { CaptureMode } from '../lib/settings-types';
import type { HistoryQuery } from './query';

export interface HistoryItem {
  id: number;
  createdAt: number;
  mode: CaptureMode;
  width: number;
  height: number;
  starred: boolean;
  sizeBytes: number;
  edited: boolean;
  hasNotes: boolean;
  thumbUrl: string;
  imageUrl: string;
}

export interface HistoryPage {
  enabled: boolean;
  available: boolean;
  items: HistoryItem[];
  more: boolean;
}

export interface HistoryStats {
  enabled: boolean;
  count: number;
  bytes: number;
  maxBytes: number | null;
}

export const list = (query: HistoryQuery) => invoke<HistoryPage>('history_list', { query });
export const stats = () => invoke<HistoryStats>('history_stats');
export const setStarred = (id: number, starred: boolean) => invoke<void>('history_set_starred', { id, starred });
export const remove = (ids: number[]) => invoke<number>('history_delete', { ids });
export const clear = (includeStarred: boolean) => invoke<number>('history_clear', { includeStarred });
export const open = (id: number) => invoke<void>('history_open', { id });
export const copy = (id: number) => invoke<void>('history_copy', { id });
export const annotations = (id: number) => invoke<string | null>('history_annotations', { id });
export const copyPng = (png: Uint8Array) => invoke<void>('copy_png', png);

export function onChanged(handler: () => void): Promise<UnlistenFn> {
  return listen('history:changed', () => handler());
}
```

In `vite.config.ts`, add `'history'` to `pages`.

- [ ] **Step 2: Card**

`ui/src/history/Card.svelte`:
```svelte
<script lang="ts">
  import { formatBytes, formatDateTime } from '../lib/format';
  import Icon from '../lib/Icon.svelte';
  import { t, type StringKey } from '../lib/i18n';
  import type { HistoryItem } from './api';

  let {
    item,
    selected,
    onselect,
    onopen,
    oncopy,
    onstar,
    ondelete,
  }: {
    item: HistoryItem;
    selected: boolean;
    onselect: (e: MouseEvent) => void;
    onopen: () => void;
    oncopy: () => void;
    onstar: () => void;
    ondelete: () => void;
  } = $props();

  const when = $derived(formatDateTime(item.createdAt, document.documentElement.lang || 'en'));
</script>

<li class="card" class:selected>
  <button class="thumb" aria-pressed={selected} aria-label={when} onclick={onselect} ondblclick={onopen}>
    <img src={item.thumbUrl} alt="" loading="lazy" draggable="false" />
  </button>
  <div class="meta">
    <span class="date">{when}</span>
    <span class="muted">
      {t(`mode.${item.mode}` as StringKey)} · {t('history.size', { width: item.width, height: item.height })} · {formatBytes(item.sizeBytes)}
    </span>
    {#if item.edited || item.hasNotes}
      <span class="badges">
        {#if item.edited}<span class="badge">{t('history.edited')}</span>{/if}
        {#if item.hasNotes}<span class="badge">{t('history.notes')}</span>{/if}
      </span>
    {/if}
  </div>
  <div class="actions">
    <button class="icon ghost" title={t('history.open')} aria-label={t('history.open')} onclick={onopen}><Icon name="pen" size={16} /></button>
    <button class="icon ghost" title={t('history.copy')} aria-label={t('history.copy')} onclick={oncopy}><Icon name="copy" size={16} /></button>
    <button class="icon ghost" title={t('history.pin')} aria-label={t('history.pin')} disabled><Icon name="pin" size={16} /></button>
    <button
      class="icon ghost star"
      class:on={item.starred}
      title={item.starred ? t('history.unstar') : t('history.star')}
      aria-label={item.starred ? t('history.unstar') : t('history.star')}
      aria-pressed={item.starred}
      onclick={onstar}
    >
      <Icon name="star" size={16} filled={item.starred} />
    </button>
    <button class="icon ghost" title={t('history.delete')} aria-label={t('history.delete')} onclick={ondelete}><Icon name="trash" size={16} /></button>
  </div>
</li>

<style>
  .card {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    overflow: hidden;
  }

  .card.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
  }

  .thumb {
    block-size: 140px;
    padding: 4px;
    border: none;
    border-radius: 0;
    background: var(--canvas);
  }

  .thumb img {
    max-inline-size: 100%;
    max-block-size: 100%;
    object-fit: contain;
  }

  .meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-block: 8px 4px;
    padding-inline: 10px;
    font-size: 12px;
  }

  .date {
    font-weight: 600;
  }

  .badges {
    display: flex;
    gap: 4px;
    margin-block-start: 2px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 2px;
    padding-block: 0 6px;
    padding-inline: 6px;
  }

  .star.on {
    color: var(--warning);
  }
</style>
```

- [ ] **Step 3: The window**

`ui/src/history/History.svelte`:
```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { flattenPng } from '../editor/flatten';
  import { parseDoc } from '../editor/model/shapes';
  import ConfirmDialog from '../lib/ConfirmDialog.svelte';
  import { formatBytes } from '../lib/format';
  import { t, type StringKey } from '../lib/i18n';
  import Icon from '../lib/Icon.svelte';
  import { loadPng } from '../lib/images';
  import { CAPTURE_MODES } from '../lib/settings-types';
  import * as api from './api';
  import Card from './Card.svelte';
  import { EMPTY_FILTERS, isFiltered, toQuery, usagePercent, type Filters } from './query';
  import { click, emptySelection, prune, selectAll, type Selection } from './select';

  type Confirm = { kind: 'delete'; ids: number[] } | { kind: 'clear' };

  const isMac = navigator.userAgent.includes('Mac');

  let filters = $state<Filters>({ ...EMPTY_FILTERS });
  let items = $state.raw<api.HistoryItem[]>([]);
  let enabled = $state(true);
  let available = $state(true);
  let more = $state(false);
  let loading = $state(false);
  let stats = $state<api.HistoryStats | null>(null);
  let selection = $state.raw<Selection>(emptySelection());
  let confirm = $state<Confirm | null>(null);
  let message = $state('');
  let searchTimer = 0;
  let requestId = 0;

  const order = $derived(items.map((i) => i.id));

  async function load(append = false) {
    const id = ++requestId;
    loading = true;
    try {
      const result = await api.list(toQuery(filters, append ? items.length : 0));
      if (id !== requestId) return; // superseded by a newer request
      items = append ? [...items, ...result.items] : result.items;
      enabled = result.enabled;
      available = result.available;
      more = result.more;
      selection = prune(selection, items.map((i) => i.id));
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    } finally {
      if (id === requestId) loading = false;
    }
    stats = await api.stats().catch(() => null);
  }

  // Any filter change reloads; typing is debounced.
  $effect(() => {
    void JSON.stringify(filters);
    window.clearTimeout(searchTimer);
    searchTimer = window.setTimeout(() => void load(), 250);
  });

  function onSelect(e: MouseEvent, id: number) {
    selection = click(selection, order, id, { toggle: isMac ? e.metaKey : e.ctrlKey, range: e.shiftKey });
  }

  async function copyItem(item: api.HistoryItem) {
    message = '';
    try {
      const json = item.edited ? await api.annotations(item.id) : null;
      if (json) {
        const base = await loadPng(item.imageUrl);
        await api.copyPng(await flattenPng(parseDoc(json, base.width, base.height), base));
      } else {
        await api.copy(item.id);
      }
      message = t('history.copied');
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    }
  }

  async function toggleStar(item: api.HistoryItem) {
    try {
      await api.setStarred(item.id, !item.starred);
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    }
  }

  async function confirmed(checked: boolean) {
    const c = confirm;
    confirm = null;
    if (!c) return;
    try {
      const n = c.kind === 'delete' ? await api.remove(c.ids) : await api.clear(checked);
      message = t('history.deleted', { n });
      selection = emptySelection();
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    }
  }

  function onKey(e: KeyboardEvent) {
    if (confirm) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest('input, select, textarea')) return;
    const primary = isMac ? e.metaKey : e.ctrlKey;
    if (primary && e.code === 'KeyA') {
      e.preventDefault();
      selection = selectAll(order);
    } else if ((e.key === 'Delete' || e.key === 'Backspace') && selection.ids.size > 0) {
      e.preventDefault();
      confirm = { kind: 'delete', ids: [...selection.ids] };
    } else if (e.key === 'Enter' && selection.anchor !== null) {
      e.preventDefault();
      void api.open(selection.anchor);
    } else if (e.key === 'Escape') {
      selection = emptySelection();
    }
  }

  onMount(() => {
    const unlisten = api.onChanged(() => void load());
    const onFocus = () => void load();
    window.addEventListener('focus', onFocus);
    return () => {
      void unlisten.then((f) => f());
      window.removeEventListener('focus', onFocus);
      window.clearTimeout(searchTimer);
    };
  });
</script>

<svelte:window onkeydown={onKey} />

<div class="history">
  <header class="filters">
    <label class="search">
      <Icon name="search" size={16} />
      <input type="search" placeholder={t('history.search')} aria-label={t('history.search')} bind:value={filters.text} />
    </label>
    <select aria-label={t('history.mode')} bind:value={filters.mode}>
      <option value="all">{t('history.mode.all')}</option>
      {#each CAPTURE_MODES as m (m)}
        <option value={m}>{t(`mode.${m}` as StringKey)}</option>
      {/each}
    </select>
    <button aria-pressed={filters.starredOnly} onclick={() => (filters.starredOnly = !filters.starredOnly)}>
      <Icon name="star" size={16} filled={filters.starredOnly} />{t('history.starred')}
    </button>
    <label class="date">{t('history.from')} <input type="date" bind:value={filters.from} /></label>
    <label class="date">{t('history.to')} <input type="date" bind:value={filters.to} /></label>
    {#if isFiltered(filters)}
      <button class="ghost" onclick={() => (filters = { ...EMPTY_FILTERS })}>{t('history.clearFilters')}</button>
    {/if}
  </header>

  {#if selection.ids.size > 0}
    <div class="selection-bar">
      <span>{t('history.selected', { n: selection.ids.size })}</span>
      <button class="danger" onclick={() => (confirm = { kind: 'delete', ids: [...selection.ids] })}>
        <Icon name="trash" size={16} />{t('history.deleteSelected')}
      </button>
      <button class="ghost" onclick={() => (selection = emptySelection())}>{t('history.clearSelection')}</button>
    </div>
  {/if}

  <main class="content">
    {#if !enabled}
      <p class="empty">{t('history.disabled')}</p>
    {:else if !available}
      <p class="empty">{t('history.unavailable')}</p>
    {:else if items.length === 0 && !loading}
      <p class="empty">{isFiltered(filters) ? t('history.noMatches') : t('history.empty')}</p>
    {:else}
      <ul class="grid" aria-label={t('history.title')}>
        {#each items as item (item.id)}
          <Card
            {item}
            selected={selection.ids.has(item.id)}
            onselect={(e) => onSelect(e, item.id)}
            onopen={() => void api.open(item.id)}
            oncopy={() => void copyItem(item)}
            onstar={() => void toggleStar(item)}
            ondelete={() => (confirm = { kind: 'delete', ids: [item.id] })}
          />
        {/each}
      </ul>
      {#if more}
        <div class="more"><button onclick={() => void load(true)} disabled={loading}>{t('history.loadMore')}</button></div>
      {/if}
    {/if}
  </main>

  <footer class="status">
    {#if stats}
      {@const pct = usagePercent(stats.bytes, stats.maxBytes)}
      <span>
        {stats.maxBytes
          ? t('history.usageLimit', { count: stats.count, size: formatBytes(stats.bytes), max: formatBytes(stats.maxBytes) })
          : t('history.usage', { count: stats.count, size: formatBytes(stats.bytes) })}
      </span>
      {#if pct !== null}
        <meter min="0" max="100" low="70" high="90" optimum="0" value={pct} aria-label={t('history.usageMeter')}></meter>
      {/if}
    {/if}
    <span class="message" role="status">{message}</span>
    <button onclick={() => (confirm = { kind: 'clear' })} disabled={!available}>{t('history.clearAll')}</button>
  </footer>
</div>

<ConfirmDialog
  open={confirm !== null}
  title={confirm?.kind === 'clear' ? t('history.clearAllTitle') : t('history.deleteTitle', { n: confirm?.kind === 'delete' ? confirm.ids.length : 0 })}
  message={confirm?.kind === 'clear' ? t('history.clearAllMessage') : t('history.deleteMessage')}
  confirmLabel={confirm?.kind === 'clear' ? t('history.clearAllConfirm') : t('common.delete')}
  danger
  checkboxLabel={confirm?.kind === 'clear' ? t('history.clearAllStarred') : null}
  onconfirm={(checked) => void confirmed(checked)}
  oncancel={() => (confirm = null)}
/>

<style>
  .history {
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr) auto;
    block-size: 100%;
  }

  .filters,
  .selection-bar,
  .status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding-block: 8px;
    padding-inline: 16px;
    background: var(--surface);
  }

  .filters {
    border-block-end: 1px solid var(--border);
  }

  .search {
    display: flex;
    flex: 1 1 220px;
    align-items: center;
    gap: 6px;
  }

  .search input {
    flex: 1;
  }

  .date {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .selection-bar {
    background: var(--accent-soft);
  }

  .content {
    overflow: auto;
    padding: 16px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 12px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .empty {
    margin-block-start: 48px;
    text-align: center;
    color: var(--text-muted);
  }

  .more {
    display: flex;
    justify-content: center;
    margin-block-start: 16px;
  }

  .status {
    border-block-start: 1px solid var(--border);
    font-size: 12px;
    color: var(--text-muted);
  }

  .message {
    margin-inline-start: auto;
  }
</style>
```

- [ ] **Step 4: Check and build**

```bash
pnpm check && pnpm test && pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
pnpm tauri build --debug --no-bundle
```
Expected: clean; `dist/history.html` exists; no Svelte warnings in the build output.

- [ ] **Step 5: Commit**

```bash
git add ui vite.config.ts
git commit -m "feat(history): Add the history window with search, filters and multi-select

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 6: OWNER RUN — history on macOS**

Ask the owner to take 5–6 captures first (some with notes and annotations from the editor), then run `pnpm tauri dev` and check:
1. **Alt+Shift+H** opens History; pressing it again focuses the same window. Tray → **Open History…** does the same; tray → **Open Last Capture** opens the newest capture in the editor.
2. Newest first; edited captures show "Edited", captures with notes show "Notes". Close an editor after changing it: the badge appears without reopening History.
3. Search for a word from a note (a prefix such as `invo` for "invoice"): only matching captures remain. Mode filter, Starred filter and a From/To date range (today only) each narrow the grid; Clear filters restores it.
4. Star a capture: the star fills; with "Starred" on it is listed.
5. Click, ⌘-click and Shift-click select cards; ⌘A selects all; Esc clears. Delete key → confirm → the cards and their files under `~/Library/Application Support/org.snapjaw.desktop/history/<MM-YYYY>/` are gone.
6. Copy a plain capture and an edited one, pasting each into Preview: the edited one includes its annotations.
7. Double-click a card (or select + Enter): the editor opens; doing it again focuses the same editor.
8. The status bar shows the count, total size, the limit (2 GB by default) and a meter. Clear all… with the checkbox off keeps starred captures; with it on, everything goes.
9. Quit, set `history.enabled` to `false` in settings.json, restart, open History: it says history is turned off. Set it back to `true`.
10. Dark appearance is followed; the log has `history items deleted` / `history cleared` lines with counts only.

---
### Task 5: Settings backend — checks, previews, pickers, history move, logs, permissions

**Files:**
- Create: `app/src/settings_view.rs`, `app/capabilities/settings.json`
- Modify: `app/src/permissions.rs`, `app/src/shortcuts.rs`, `app/src/commands.rs`, `app/src/tray.rs`, `app/src/lib.rs`, `app/src/command_list.rs`, `app/src/acl_tests.rs`

**Interfaces:**
- Consumes: core `find_conflicts`, `Accelerator`, `default_bindings`, `HistoryStore::copy_to`, `Relocation`; 1b `deliver::file_stem`, `startup::open_history`, `shortcuts::apply`, `save_settings`, `hotkey_status`; 1c-i `reveal`, `work`, `windows`.
- Produces:
  - Pure, tested: `settings_view::hotkey_issues(&[HotkeyBinding], Platform) -> Vec<HotkeyIssue { action, kind: invalid|same_key|duplicate, with }>` (both actions of a same-key pair are flagged), `sample_file_name(pattern, ImageFormat, DateTime<Local>) -> String` (sample app "Google Chrome", region, n = 1, rand `482913`), `same_folder(&Path, &Path) -> bool`
  - `settings_view::open_window(&AppHandle)` (resumes hotkeys when the window is destroyed)
  - Commands (settings window): `pick_folder(title) -> Option<String>`, `filename_preview(pattern, format) -> String`, `hotkey_check(bindings) -> Vec<HotkeyIssue>`, `accelerator_check(text) -> Result<canonical, reason>`, `default_hotkeys() -> Vec<HotkeyBinding>`, `hotkeys_suspend(suspended)` (while a shortcut is being recorded, global hotkeys are off), `history_location() -> { path, isDefault }`, `inspect_history_folder(path: Option<String>) -> { hasHistory, isCurrent }` (`None` = the default folder), `change_history_location(target: Option<String>, mode: "move" | "fresh") -> { settings, moved: Option<{ captures, bytes, leftBehind }>, notice }`, `open_log_folder()`, `permissions_status() -> { required, screenRecording, accessibility }`, `open_permission_settings(kind: "screen_recording" | "accessibility")`, `open_history()`; plus 1b's `get_settings`, `save_settings`, `hotkey_status` and 1c's `history_stats`, `history_clear`
  - **History move** (`change_history_location` with `move`): holds the history lock; `copy_to(new root)` (copy + verify, see 1c-i Task 1) → save settings with the new location (if saving fails, the copy is removed and nothing changes) → close the old store → open the new one (with purge) → remove the old files (`remove_root_dir` only for the default app-data root SnapJaw created). `fresh` only switches the location (a folder that already has a SnapJaw history is opened as is; the old history stays where it was).
  - `save_settings` now keeps the current `history.location` (only `change_history_location` changes it) and emits `settings:changed` with the new settings to every window (theme/language follow at once).
  - `permissions::status() -> PermissionStatus`, `permissions::open_pane(PermissionKind)` (macOS: Screen Recording also triggers `CGRequestScreenCaptureAccess` so SnapJaw is listed), `permissions::pane_url`
  - `shortcuts::suspend(&AppHandle)`
  - Tray: "Settings…" item. A second plain launch of SnapJaw (`snapjaw` with no command) opens Settings, so the windows stay reachable with the tray icon hidden.

- [ ] **Step 1: Write the failing tests**

`app/src/settings_view.rs` (tests only for now):
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn flags_invalid_and_both_sides_of_a_same_key_pair() {
        let bindings = vec![
            HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("Alt+Shift+1")),
            HotkeyBinding::new(HotkeyAction::CaptureWindow, Some("shift+alt+1")),
            HotkeyBinding::new(HotkeyAction::CaptureScreen, Some("Shift+")),
            HotkeyBinding::new(HotkeyAction::OpenHistory, None),
        ];
        let issues = hotkey_issues(&bindings, Platform::Other);
        assert!(issues.contains(&HotkeyIssue {
            action: HotkeyAction::CaptureScreen,
            kind: IssueKind::Invalid,
            with: None,
        }));
        assert!(issues.contains(&HotkeyIssue {
            action: HotkeyAction::CaptureRegion,
            kind: IssueKind::SameKey,
            with: Some(HotkeyAction::CaptureWindow),
        }));
        assert!(issues.contains(&HotkeyIssue {
            action: HotkeyAction::CaptureWindow,
            kind: IssueKind::SameKey,
            with: Some(HotkeyAction::CaptureRegion),
        }));
        assert_eq!(issues.len(), 3);
    }

    #[test]
    fn cmd_or_ctrl_clashes_with_ctrl_only_off_macos() {
        let bindings = vec![
            HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("CmdOrCtrl+Shift+A")),
            HotkeyBinding::new(HotkeyAction::CaptureWindow, Some("Ctrl+Shift+A")),
        ];
        assert_eq!(hotkey_issues(&bindings, Platform::Other).len(), 2);
        assert!(hotkey_issues(&bindings, Platform::MacOs).is_empty());
    }

    #[test]
    fn issue_serializes_for_the_ui() {
        let json = serde_json::to_string(&HotkeyIssue {
            action: HotkeyAction::CaptureRegion,
            kind: IssueKind::SameKey,
            with: Some(HotkeyAction::OpenHistory),
        })
        .unwrap();
        assert_eq!(
            json,
            r#"{"action":"capture_region","kind":"same_key","with":"open_history"}"#
        );
    }

    #[test]
    fn previews_file_names() {
        let at = Local.with_ymd_and_hms(2026, 11, 26, 14, 30, 5).unwrap();
        assert_eq!(
            sample_file_name("{app}_{stamp}_{rand}", ImageFormat::Png, at),
            "google-chrome_261126143005_482913.png"
        );
        assert_eq!(
            sample_file_name("{date}_{mode}_{n}", ImageFormat::Jpeg, at),
            "2026-11-26_region_1.jpg"
        );
        assert_eq!(
            sample_file_name("   ", ImageFormat::Webp, at),
            "google-chrome_261126143005_482913.webp"
        );
    }

    #[test]
    fn same_folder_compares_canonical_paths() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        std::fs::create_dir(&a).unwrap();
        assert!(same_folder(&a, &dir.path().join("a").join("..").join("a")));
        assert!(!same_folder(&a, dir.path()));
        assert!(same_folder(Path::new("/no/such"), Path::new("/no/such")));
    }

    #[test]
    fn location_mode_reads_snake_case() {
        assert_eq!(
            serde_json::from_str::<LocationMode>(r#""move""#).unwrap(),
            LocationMode::Move
        );
        assert_eq!(
            serde_json::from_str::<LocationMode>(r#""fresh""#).unwrap(),
            LocationMode::Fresh
        );
    }
}
```

At the end of `app/src/permissions.rs` add:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panes_and_kinds() {
        assert!(pane_url(PermissionKind::ScreenRecording).ends_with("Privacy_ScreenCapture"));
        assert!(pane_url(PermissionKind::Accessibility).ends_with("Privacy_Accessibility"));
        assert_eq!(
            serde_json::from_str::<PermissionKind>(r#""screen_recording""#).unwrap(),
            PermissionKind::ScreenRecording
        );
        #[cfg(not(target_os = "macos"))]
        assert!(!status().required);
    }
}
```

Add `pub mod settings_view;` to `app/src/lib.rs`.

- [ ] **Step 2: Run and confirm they fail**

Run: `pnpm build && cargo test -p snapjaw-app -- settings_view permissions`
Expected: compile errors.

- [ ] **Step 3: Permissions status and panes**

Append to `app/src/permissions.rs` (above the tests):
```rust
use serde::{Deserialize, Serialize};

/// What the settings and first-run windows show (spec §4 Permissions tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionStatus {
    /// `false` on Windows and Linux: nothing to grant.
    pub required: bool,
    pub screen_recording: bool,
    /// Needed by scrolling capture (phase 3).
    pub accessibility: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionKind {
    ScreenRecording,
    Accessibility,
}

pub fn status() -> PermissionStatus {
    #[cfg(target_os = "macos")]
    {
        PermissionStatus {
            required: true,
            screen_recording: objc2_core_graphics::CGPreflightScreenCaptureAccess(),
            accessibility: accessibility_trusted(),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        PermissionStatus {
            required: false,
            screen_recording: true,
            accessibility: true,
        }
    }
}

#[cfg(any(target_os = "macos", test))]
pub fn pane_url(kind: PermissionKind) -> &'static str {
    match kind {
        PermissionKind::ScreenRecording => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
        }
        PermissionKind::Accessibility => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
    }
}

/// Open the System Settings pane for `kind` (macOS only).
pub fn open_pane(kind: PermissionKind) {
    #[cfg(target_os = "macos")]
    {
        if kind == PermissionKind::ScreenRecording {
            // Lists SnapJaw in the pane (the first time macOS also asks).
            let _ = objc2_core_graphics::CGRequestScreenCaptureAccess();
        }
        let target = crate::reveal::Target::Url(pane_url(kind).to_string());
        if let Err(e) = crate::reveal::run(&target) {
            tracing::warn!(error = %e, "System Settings could not be opened");
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = kind;
    }
}

#[cfg(target_os = "macos")]
fn accessibility_trusted() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> u8;
    }
    // SAFETY: takes no arguments and only reads this process's trust state.
    unsafe { AXIsProcessTrusted() != 0 }
}
```
(Keep the `use` line at the top of the file with the other imports.)

- [ ] **Step 4: The settings module**

Above the tests in `app/src/settings_view.rs`:
```rust
//! The settings window (spec §4): hotkey checks, file-name preview, folder
//! pickers, history location changes, log folder and macOS permissions. Saving is
//! 1b's `save_settings`.

use crate::deliver::{self, Captured};
use crate::flow;
use crate::history_view;
use crate::permissions::{self, PermissionKind, PermissionStatus};
use crate::reveal::{self, Target};
use crate::shortcuts;
use crate::startup;
use crate::state::{AppState, lock};
use crate::windows;
use crate::work;
use chrono::{DateTime, Local};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use snapjaw_core::filename::DEFAULT_PATTERN;
use snapjaw_core::hotkeys::{
    Accelerator, ConflictKind, HotkeyAction, HotkeyBinding, Platform, default_bindings,
    find_conflicts,
};
use snapjaw_core::mode::CaptureMode;
use snapjaw_core::output::ImageFormat;
use snapjaw_core::settings::Settings;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    /// The text is not a valid shortcut.
    Invalid,
    /// Another action resolves to the same physical shortcut.
    SameKey,
    /// The action is listed twice.
    Duplicate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyIssue {
    pub action: HotkeyAction,
    pub kind: IssueKind,
    pub with: Option<HotkeyAction>,
}

/// Problems in (possibly unsaved) bindings, so the table can flag them live.
pub fn hotkey_issues(bindings: &[HotkeyBinding], platform: Platform) -> Vec<HotkeyIssue> {
    let mut out = Vec::new();
    for b in bindings {
        if b
            .accelerator
            .as_deref()
            .is_some_and(|a| Accelerator::parse(a).is_err())
        {
            out.push(HotkeyIssue {
                action: b.action,
                kind: IssueKind::Invalid,
                with: None,
            });
        }
    }
    for c in find_conflicts(bindings, platform) {
        match c.kind {
            ConflictKind::SameKey => {
                out.push(HotkeyIssue {
                    action: c.first,
                    kind: IssueKind::SameKey,
                    with: Some(c.second),
                });
                out.push(HotkeyIssue {
                    action: c.second,
                    kind: IssueKind::SameKey,
                    with: Some(c.first),
                });
            }
            ConflictKind::DuplicateAction => out.push(HotkeyIssue {
                action: c.second,
                kind: IssueKind::Duplicate,
                with: None,
            }),
        }
    }
    out
}

/// What `pattern` produces for a sample capture (live preview in Output).
pub fn sample_file_name(pattern: &str, format: ImageFormat, at: DateTime<Local>) -> String {
    let sample = Captured {
        image: RgbaImage::new(1, 1),
        mode: CaptureMode::Region,
        app: Some("Google Chrome".into()),
        at,
    };
    // `normalize` replaces an empty pattern with the default when saving.
    let pattern = if pattern.trim().is_empty() {
        DEFAULT_PATTERN
    } else {
        pattern
    };
    format!(
        "{}.{}",
        deliver::file_stem(pattern, &sample, 1, "482913"),
        format.extension()
    )
}

pub fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Open (or focus) the settings window.
pub fn open_window(app: &AppHandle) {
    match windows::open(app, windows::SETTINGS_LABEL, &windows::SETTINGS) {
        Ok((window, true)) => {
            let app = app.clone();
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Destroyed) {
                    // Recording a shortcut suspends hotkeys; never leave them off.
                    shortcuts::apply(&app, &app.state::<AppState>().settings());
                }
            });
        }
        Ok(_) => {}
        Err(e) => {
            tracing::warn!(error = %e, "settings window could not be opened");
            flow::toast(app, "The settings window could not be opened.");
        }
    }
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle, title: String) -> Result<Option<String>, String> {
    work::blocking(move || {
        Ok(app
            .dialog()
            .file()
            .set_title(title)
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok())
            .map(|p| p.to_string_lossy().into_owned()))
    })
    .await
}

#[tauri::command]
pub fn filename_preview(pattern: String, format: ImageFormat) -> String {
    sample_file_name(&pattern, format, Local::now())
}

#[tauri::command]
pub fn hotkey_check(bindings: Vec<HotkeyBinding>) -> Vec<HotkeyIssue> {
    hotkey_issues(&bindings, Platform::current())
}

/// Canonical text of a recorded shortcut, or why it is not valid.
#[tauri::command]
pub fn accelerator_check(text: String) -> Result<String, String> {
    match Accelerator::parse(&text) {
        Ok(acc) => Ok(acc.to_canonical()),
        Err(snapjaw_core::Error::InvalidAccelerator(_, why)) => Err(why.to_string()),
        Err(_) => Err("not a valid shortcut".into()),
    }
}

#[tauri::command]
pub fn default_hotkeys() -> Vec<HotkeyBinding> {
    default_bindings()
}

#[tauri::command]
pub fn hotkeys_suspend(app: AppHandle, suspended: bool) {
    if suspended {
        shortcuts::suspend(&app);
    } else {
        shortcuts::apply(&app, &app.state::<AppState>().settings());
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationInfo {
    pub path: String,
    pub is_default: bool,
}

#[tauri::command]
pub fn history_location(state: State<'_, AppState>) -> LocationInfo {
    let history = state.settings().history;
    LocationInfo {
        path: state
            .paths
            .history_root(&history)
            .to_string_lossy()
            .into_owned(),
        is_default: history.location.is_none(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderInfo {
    pub has_history: bool,
    pub is_current: bool,
}

/// `path = None` inspects the private default folder.
#[tauri::command]
pub fn inspect_history_folder(state: State<'_, AppState>, path: Option<String>) -> FolderInfo {
    let folder = path
        .map(PathBuf::from)
        .unwrap_or_else(|| state.paths.default_history_root.clone());
    let current = state.paths.history_root(&state.settings().history);
    FolderInfo {
        has_history: folder.join("history.db").exists(),
        is_current: same_folder(&folder, &current),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationMode {
    /// Copy, verify, switch, then remove the old files.
    Move,
    /// Switch only; the old history stays where it is.
    Fresh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveSummary {
    pub captures: u64,
    pub bytes: u64,
    /// Old files that could not be removed.
    pub left_behind: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationChange {
    pub settings: Settings,
    pub moved: Option<MoveSummary>,
    pub notice: Option<String>,
}

/// `target = None` returns to the private default folder.
#[tauri::command]
pub async fn change_history_location(
    app: AppHandle,
    target: Option<String>,
    mode: LocationMode,
) -> Result<LocationChange, String> {
    work::blocking(move || change_location(&app, target.map(PathBuf::from), mode)).await
}

fn change_location(
    app: &AppHandle,
    target: Option<PathBuf>,
    mode: LocationMode,
) -> Result<LocationChange, String> {
    let state = app.state::<AppState>();
    let old_settings = state.settings();
    let old_root = state.paths.history_root(&old_settings.history);
    let mut new_settings = old_settings.clone();
    new_settings.history.location = target;
    let new_root = state.paths.history_root(&new_settings.history);
    if same_folder(&old_root, &new_root) {
        return Ok(LocationChange {
            settings: old_settings,
            moved: None,
            notice: None,
        });
    }

    // Hold the history lock throughout, so no capture lands in the old store
    // half-way through the move (a capture taken now waits).
    let mut guard = lock(&state.history);
    let relocation = match (mode, guard.as_ref()) {
        (LocationMode::Move, Some(store)) => Some(store.copy_to(&new_root).map_err(|e| {
            tracing::warn!(error = %e, "history move failed");
            e.to_string()
        })?),
        _ => None,
    };
    if let Err(e) = state.store.save(&new_settings) {
        tracing::warn!(error = %e, "settings could not be saved");
        if let Some(copy) = &relocation {
            copy.remove_copy();
        }
        return Err("Settings could not be saved, so history stays where it was.".into());
    }
    *lock(&state.settings) = new_settings.clone();
    // Close the old database before removing its files (Windows), then open the new one.
    *guard = None;
    let (store, notice) = startup::open_history(&state.paths, &new_settings);
    *guard = store;
    drop(guard);

    let remove_root = old_root == state.paths.default_history_root;
    let moved = relocation.map(|copy| MoveSummary {
        captures: copy.captures,
        bytes: copy.bytes,
        left_behind: copy.remove_old(remove_root),
    });
    tracing::info!(
        moved = moved.is_some(),
        captures = moved.map_or(0, |m| m.captures),
        "history location changed"
    );
    let _ = app.emit("settings:changed", &new_settings);
    let _ = app.emit("history:changed", ());
    Ok(LocationChange {
        settings: new_settings,
        moved,
        notice: notice.map(str::to_string),
    })
}

#[tauri::command]
pub fn open_log_folder(state: State<'_, AppState>) -> Result<(), String> {
    let file = state.paths.log_dir.join("snapjaw.log");
    let target = if file.exists() {
        Target::Select(file)
    } else {
        Target::Open(state.paths.log_dir.clone())
    };
    reveal::run(&target).map_err(|e| {
        tracing::warn!(error = %e, "log folder could not be opened");
        "The log folder could not be opened.".to_string()
    })
}

#[tauri::command]
pub fn permissions_status() -> PermissionStatus {
    permissions::status()
}

#[tauri::command]
pub fn open_permission_settings(kind: PermissionKind) {
    permissions::open_pane(kind);
}

#[tauri::command]
pub async fn open_history(app: AppHandle) {
    history_view::open_window(&app);
}
```

- [ ] **Step 5: Wire it in**

`app/src/shortcuts.rs`, add:
```rust
/// Turn every global hotkey off (while the settings window records a shortcut).
/// `apply` turns them back on.
pub fn suspend(app: &AppHandle) {
    if let Err(e) = app.global_shortcut().unregister_all() {
        tracing::warn!(error = %e, "could not pause hotkeys");
    }
}
```

`app/src/commands.rs`: add `use tauri::Emitter;` and replace the body of `save_settings` with:
```rust
    let mut new = settings;
    // The history folder only changes through `change_history_location`, which
    // moves or reopens the history first.
    new.history.location = state.settings().history.location;
    new.normalize();
    state.store.save(&new).map_err(|e| e.to_string())?;
    let old = std::mem::replace(&mut *lock(&state.settings), new.clone());
    startup::apply_changes(&app, &old, &new);
    let _ = app.emit("settings:changed", &new);
    Ok(())
```

`app/src/tray.rs`:
- add `use crate::settings_view;`
- in `create`, directly after the `for (id, text, _) in WINDOWS { … }` loop add:
```rust
    menu.append(&MenuItem::with_id(
        app,
        "settings",
        "Settings…",
        true,
        None::<&str>,
    )?)?;
```
- in `on_menu_event`, add the arm `"settings" => settings_view::open_window(app),` after the `"quit"` arm.

`app/src/lib.rs`:
- Replace the single-instance closure body with:
```rust
            match cli::parse(argv.get(1..).unwrap_or_default()) {
                Cli::Capture(action) => actions::run(app, action),
                // A second plain launch opens Settings (reachable without the tray icon).
                Cli::Start => settings_view::open_window(app),
                Cli::Print(_) | Cli::Fail(_) => {}
            }
```
- Add to `generate_handler![…]`:
```rust
            settings_view::pick_folder,
            settings_view::filename_preview,
            settings_view::hotkey_check,
            settings_view::accelerator_check,
            settings_view::default_hotkeys,
            settings_view::hotkeys_suspend,
            settings_view::history_location,
            settings_view::inspect_history_folder,
            settings_view::change_history_location,
            settings_view::open_log_folder,
            settings_view::permissions_status,
            settings_view::open_permission_settings,
            settings_view::open_history,
```

`app/src/command_list.rs`: append `"pick_folder", "filename_preview", "hotkey_check", "accelerator_check", "default_hotkeys", "hotkeys_suspend", "history_location", "inspect_history_folder", "change_history_location", "open_log_folder", "permissions_status", "open_permission_settings", "open_history",`.

`app/capabilities/settings.json`:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "settings",
  "description": "Settings window: read/save settings, hotkey checks, pickers, history location and storage, logs, permissions.",
  "windows": ["settings"],
  "permissions": [
    "core:event:default",
    "allow-get-settings",
    "allow-save-settings",
    "allow-hotkey-status",
    "allow-pick-folder",
    "allow-filename-preview",
    "allow-hotkey-check",
    "allow-accelerator-check",
    "allow-default-hotkeys",
    "allow-hotkeys-suspend",
    "allow-history-location",
    "allow-inspect-history-folder",
    "allow-change-history-location",
    "allow-history-stats",
    "allow-history-clear",
    "allow-open-log-folder",
    "allow-permissions-status",
    "allow-open-permission-settings",
    "allow-open-history"
  ]
}
```

`app/src/acl_tests.rs`: add `("settings", include_str!("../capabilities/settings.json")),` to `CAPABILITIES`, delete the `NOT_YET_GRANTED` constant and the `if NOT_YET_GRANTED.contains(command) { continue; }` block (every command is now granted somewhere).

- [ ] **Step 6: Build and test**

```bash
pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```
Expected: clean; `settings_view::tests` (6), `permissions::tests` (1) and `acl_tests` (2) pass.

- [ ] **Step 7: Commit**

```bash
git add app/src app/capabilities
git commit -m "feat(app): Add settings window commands, history move and permission status

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 6: Settings window logic — shortcut recording, display, row flags, form helpers

**Files:**
- Create: `ui/src/settings/hotkeys.ts`, `ui/src/settings/hotkeys.test.ts`, `ui/src/settings/form.ts`, `ui/src/settings/form.test.ts`

**Interfaces:**
- Produces (TS):
  - `hotkeys.ts`: `keyName(code) -> string | null` (physical key → accelerator key: `KeyA`→`A`, `Digit1`/`Numpad1`→`1`, `F1`–`F24`, arrows → `Up`/`Down`/`Left`/`Right`, `Space`, `Enter`, `Tab`, `Backspace`, `Delete`, `Home`, `End`, `PageUp`, `PageDown`, `PrintScreen`, `Minus`, `Equal`, `Comma`, `Period`, `Slash`); `recordKey(e, isMac) -> { kind: 'pending' | 'cancel' | 'clear' } | { kind: 'done', accelerator }` (Esc cancels, plain Backspace/Delete clears, modifier-only presses wait; ⌘ is `Super` on macOS, the Windows key `Super` elsewhere; Rust validates and canonicalises); `displayAccel(acc, isMac)` (`⌃⌥⇧⌘A` on macOS, `Ctrl+Alt+Shift+A` elsewhere; accepts any alias casing); `HotkeyStatus`, `HotkeyIssue`, `Flag`, `flagsFor(action, issues, status, changed)` (live issues always; the OS "in use"/"not available" result only for an unchanged row); `isCaptureAction(action)`; `Override`, `freezeToOverride`, `overrideToFreeze`; `ACTION_MODE` (action → `mode.*` string key or `null`)
  - `form.ts`: `TABS`, `Tab`, `clone(settings)`, `isDirty(draft, saved)`, `clampInt(value, min, max)`, `limitValue(enabled, value, min, max) -> number | null`, `changedActions(draft, saved) -> Set<HotkeyAction>`, `LIMITS`

- [ ] **Step 1: Write the failing tests**

`ui/src/settings/hotkeys.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { displayAccel, flagsFor, freezeToOverride, isCaptureAction, keyName, overrideToFreeze, recordKey, type KeyEventLike } from './hotkeys';

const press = (code: string, mods: Partial<KeyEventLike> = {}): KeyEventLike => ({
  key: '',
  code,
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  ...mods,
});

describe('recording shortcuts', () => {
  it('names physical keys', () => {
    expect(keyName('KeyQ')).toBe('Q');
    expect(keyName('Digit7')).toBe('7');
    expect(keyName('Numpad3')).toBe('3');
    expect(keyName('F12')).toBe('F12');
    expect(keyName('F25')).toBeNull();
    expect(keyName('ArrowLeft')).toBe('Left');
    expect(keyName('Backquote')).toBeNull();
  });

  it('builds accelerators per platform', () => {
    expect(recordKey(press('Digit1', { altKey: true, shiftKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Alt+Shift+1' });
    expect(recordKey(press('KeyA', { metaKey: true, ctrlKey: true }), true)).toEqual({ kind: 'done', accelerator: 'Super+Ctrl+A' });
    expect(recordKey(press('KeyA', { ctrlKey: true }), false)).toEqual({ kind: 'done', accelerator: 'Ctrl+A' });
    expect(recordKey(press('PrintScreen'), false)).toEqual({ kind: 'done', accelerator: 'PrintScreen' });
  });

  it('waits on modifiers, cancels on Esc, clears on Backspace', () => {
    expect(recordKey(press('ShiftLeft', { shiftKey: true }), true)).toEqual({ kind: 'pending' });
    expect(recordKey(press('Escape'), true)).toEqual({ kind: 'cancel' });
    expect(recordKey(press('Backspace'), false)).toEqual({ kind: 'clear' });
    expect(recordKey(press('Backspace', { altKey: true }), false)).toEqual({ kind: 'done', accelerator: 'Alt+Backspace' });
  });

  it('displays shortcuts the platform way', () => {
    expect(displayAccel('Alt+Shift+1', true)).toBe('⌥⇧1');
    expect(displayAccel('shift+cmdorctrl+Up', true)).toBe('⇧⌘↑');
    expect(displayAccel('CmdOrCtrl+Alt+H', false)).toBe('Ctrl+Alt+H');
    expect(displayAccel('Super+Shift+S', false)).toBe('Shift+Win+S');
    expect(displayAccel(null, true)).toBe('');
  });
});

describe('row flags and overrides', () => {
  it('shows live issues and the saved OS result only for unchanged rows', () => {
    const issues = [
      { action: 'capture_region' as const, kind: 'same_key' as const, with: 'capture_window' as const },
      { action: 'ocr' as const, kind: 'invalid' as const, with: null },
    ];
    const status = { capture_region: { status: 'in_use' as const }, pin_last: { status: 'not_available' as const } };
    expect(flagsFor('capture_region', issues, status, false)).toEqual([{ kind: 'conflict', with: 'capture_window' }, { kind: 'in_use' }]);
    expect(flagsFor('capture_region', issues, status, true)).toEqual([{ kind: 'conflict', with: 'capture_window' }]);
    expect(flagsFor('ocr', issues, status, true)).toEqual([{ kind: 'invalid' }]);
    expect(flagsFor('pin_last', issues, status, false)).toEqual([{ kind: 'not_available' }]);
  });

  it('maps freeze overrides and capture actions', () => {
    expect([null, true, false].map(freezeToOverride)).toEqual(['default', 'on', 'off']);
    expect(['default', 'on', 'off'].map((o) => overrideToFreeze(o as 'default' | 'on' | 'off'))).toEqual([null, true, false]);
    expect(isCaptureAction('capture_window')).toBe(true);
    expect(isCaptureAction('open_history')).toBe(false);
  });
});
```

`ui/src/settings/form.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import type { Settings } from '../lib/settings-types';
import { changedActions, clampInt, clone, isDirty, limitValue } from './form';

const base: Settings = {
  version: 1,
  general: { launch_at_login: false, show_tray_icon: true, theme: 'system', language: 'en' },
  capture: {
    freeze: true,
    pause_media: false,
    multi_capture: false,
    gap_fill: 'black',
    multi_layout: 'keep_positions',
    stack_padding: 8,
    show_cursor: false,
    magnifier_zoom: 8,
    screen_confirm: false,
  },
  hotkeys: [
    { action: 'capture_region', accelerator: 'Alt+Shift+1', delay_secs: 0, freeze: null, after_capture: null },
    { action: 'open_history', accelerator: 'Alt+Shift+H', delay_secs: 0, freeze: null, after_capture: null },
  ],
  output: {
    default_action: 'open_editor',
    copy_to_clipboard: true,
    save_to_file: true,
    save_folder: null,
    filename_pattern: '{app}_{stamp}_{rand}',
    format: 'png',
    png_level: 6,
    jpeg_quality: 85,
    resolution: 'native',
  },
  history: { enabled: true, location: null, max_age_days: 30, max_size_mb: 2048 },
};

describe('settings form', () => {
  it('clones deeply and detects changes', () => {
    const draft = clone(base);
    expect(isDirty(draft, base)).toBe(false);
    draft.capture.freeze = false;
    expect(isDirty(draft, base)).toBe(true);
    expect(base.capture.freeze).toBe(true);
  });

  it('clamps numbers and optional limits', () => {
    expect(clampInt(12.6, 1, 9)).toBe(9);
    expect(clampInt(Number.NaN, 1, 9)).toBe(1);
    expect(limitValue(false, 30, 1, 3650)).toBeNull();
    expect(limitValue(true, 0, 1, 3650)).toBe(1);
  });

  it('lists hotkey rows whose shortcut changed', () => {
    const draft = clone(base);
    draft.hotkeys[1].accelerator = 'Alt+Shift+J';
    draft.hotkeys[0].delay_secs = 3;
    expect([...changedActions(draft, base)]).toEqual(['open_history']);
  });
});
```

- [ ] **Step 2: Run and confirm they fail**

Run: `pnpm test`
Expected: both suites fail to import.

- [ ] **Step 3: Implement**

`ui/src/settings/hotkeys.ts`:
```ts
import type { StringKey } from '../lib/i18n';
import type { HotkeyAction } from '../lib/settings-types';

export interface KeyEventLike {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

export type Recorded = { kind: 'pending' } | { kind: 'cancel' } | { kind: 'clear' } | { kind: 'done'; accelerator: string };

const NAMED: Record<string, string> = {
  Space: 'Space',
  Enter: 'Enter',
  NumpadEnter: 'Enter',
  Tab: 'Tab',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
  PrintScreen: 'PrintScreen',
  Minus: 'Minus',
  Equal: 'Equal',
  Comma: 'Comma',
  Period: 'Period',
  Slash: 'Slash',
};

const MODIFIER_CODES = new Set([
  'ShiftLeft',
  'ShiftRight',
  'ControlLeft',
  'ControlRight',
  'AltLeft',
  'AltRight',
  'MetaLeft',
  'MetaRight',
  'OSLeft',
  'OSRight',
  'CapsLock',
  'Fn',
]);

/** Accelerator key name for a physical key (`KeyboardEvent.code`). */
export function keyName(code: string): string | null {
  const letter = /^Key([A-Z])$/.exec(code);
  if (letter) return letter[1];
  const digit = /^(?:Digit|Numpad)([0-9])$/.exec(code);
  if (digit) return digit[1];
  const fn = /^F([1-9]|1[0-9]|2[0-4])$/.exec(code);
  if (fn) return `F${fn[1]}`;
  return NAMED[code] ?? null;
}

/** One key press while recording. Rust (`accelerator_check`) validates the result. */
export function recordKey(e: KeyEventLike, isMac: boolean): Recorded {
  if (MODIFIER_CODES.has(e.code)) return { kind: 'pending' };
  const anyModifier = e.metaKey || e.ctrlKey || e.altKey || e.shiftKey;
  if (e.code === 'Escape' && !anyModifier) return { kind: 'cancel' };
  if ((e.code === 'Backspace' || e.code === 'Delete') && !anyModifier) return { kind: 'clear' };
  const key = keyName(e.code);
  if (!key) return { kind: 'pending' };
  const mods: string[] = [];
  if (isMac) {
    if (e.metaKey) mods.push('Super');
    if (e.ctrlKey) mods.push('Ctrl');
  } else {
    if (e.ctrlKey) mods.push('Ctrl');
    if (e.metaKey) mods.push('Super');
  }
  if (e.altKey) mods.push('Alt');
  if (e.shiftKey) mods.push('Shift');
  return { kind: 'done', accelerator: [...mods, key].join('+') };
}

const ALIASES: Record<string, string> = {
  cmdorctrl: 'CmdOrCtrl',
  commandorcontrol: 'CmdOrCtrl',
  ctrl: 'Ctrl',
  control: 'Ctrl',
  alt: 'Alt',
  option: 'Alt',
  shift: 'Shift',
  super: 'Super',
  cmd: 'Super',
  command: 'Super',
  meta: 'Super',
};
const MAC_ORDER = ['Ctrl', 'Alt', 'Shift', 'CmdOrCtrl', 'Super'];
const OTHER_ORDER = ['CmdOrCtrl', 'Ctrl', 'Alt', 'Shift', 'Super'];
const MAC_SYMBOLS: Record<string, string> = { Ctrl: '⌃', Alt: '⌥', Shift: '⇧', CmdOrCtrl: '⌘', Super: '⌘' };
const OTHER_NAMES: Record<string, string> = { CmdOrCtrl: 'Ctrl', Ctrl: 'Ctrl', Alt: 'Alt', Shift: 'Shift', Super: 'Win' };
const KEY_SYMBOLS: Record<string, string> = {
  Up: '↑',
  Down: '↓',
  Left: '←',
  Right: '→',
  Minus: '-',
  Equal: '=',
  Comma: ',',
  Period: '.',
  Slash: '/',
};

export function displayAccel(acc: string | null, isMac: boolean): string {
  if (!acc) return '';
  const parts = acc.split('+').map((p) => p.trim());
  const key = parts.pop() ?? '';
  const order = isMac ? MAC_ORDER : OTHER_ORDER;
  const mods = parts.map((m) => ALIASES[m.toLowerCase()] ?? m).sort((a, b) => order.indexOf(a) - order.indexOf(b));
  const shown = KEY_SYMBOLS[key] ?? (key.length === 1 ? key.toUpperCase() : key);
  if (isMac) return mods.map((m) => MAC_SYMBOLS[m] ?? m).join('') + shown;
  return [...mods.map((m) => OTHER_NAMES[m] ?? m), shown].join('+');
}

/** Mirror of `registration::HotkeyStatus` (tag `status`). */
export type HotkeyStatus =
  | { status: 'registered' }
  | { status: 'unbound' }
  | { status: 'not_available' }
  | { status: 'conflict'; with: HotkeyAction }
  | { status: 'in_use' };

/** Mirror of `settings_view::HotkeyIssue`. */
export interface HotkeyIssue {
  action: HotkeyAction;
  kind: 'invalid' | 'same_key' | 'duplicate';
  with: HotkeyAction | null;
}

export type Flag =
  | { kind: 'conflict'; with: HotkeyAction }
  | { kind: 'invalid' }
  | { kind: 'duplicate' }
  | { kind: 'in_use' }
  | { kind: 'not_available' };

export function flagsFor(
  action: HotkeyAction,
  issues: HotkeyIssue[],
  status: Partial<Record<HotkeyAction, HotkeyStatus>>,
  changed: boolean,
): Flag[] {
  const flags: Flag[] = [];
  for (const issue of issues) {
    if (issue.action !== action) continue;
    if (issue.kind === 'invalid') flags.push({ kind: 'invalid' });
    else if (issue.kind === 'duplicate') flags.push({ kind: 'duplicate' });
    else if (issue.with) flags.push({ kind: 'conflict', with: issue.with });
  }
  if (!changed) {
    const s = status[action];
    if (s?.status === 'in_use') flags.push({ kind: 'in_use' });
    if (s?.status === 'not_available') flags.push({ kind: 'not_available' });
  }
  return flags;
}

const NOT_CAPTURE: HotkeyAction[] = ['pin_last', 'open_last', 'open_history'];

/** Delay, freeze and after-capture apply only to capture actions. */
export const isCaptureAction = (action: HotkeyAction): boolean => !NOT_CAPTURE.includes(action);

export type Override = 'default' | 'on' | 'off';

export const freezeToOverride = (freeze: boolean | null): Override => (freeze === null ? 'default' : freeze ? 'on' : 'off');

export const overrideToFreeze = (o: Override): boolean | null => (o === 'default' ? null : o === 'on');

/** The "mode" column: what each action captures. */
export const ACTION_MODE: Record<HotkeyAction, StringKey | null> = {
  capture_region: 'mode.region',
  capture_window: 'mode.window',
  capture_screen: 'mode.screen',
  capture_all_screens: 'mode.all_screens',
  scrolling_capture: 'mode.scrolling',
  ocr: 'mode.region',
  color_picker: 'mode.region',
  ruler: 'mode.region',
  pin_last: null,
  open_last: null,
  open_history: null,
};
```

`ui/src/settings/form.ts`:
```ts
import type { HotkeyAction, Settings } from '../lib/settings-types';

export const TABS = ['general', 'capture', 'hotkeys', 'output', 'history', 'permissions'] as const;
export type Tab = (typeof TABS)[number];

/** Input ranges (Rust `normalize` clamps the same way on save). */
export const LIMITS = {
  pngLevel: [1, 9],
  jpegQuality: [1, 100],
  magnifierZoom: [2, 32],
  stackPadding: [0, 256],
  maxAgeDays: [1, 3650],
  maxSizeMb: [50, 1_000_000],
} as const;

export const clone = (s: Settings): Settings => JSON.parse(JSON.stringify(s)) as Settings;

export const isDirty = (draft: Settings, saved: Settings): boolean => JSON.stringify(draft) !== JSON.stringify(saved);

export function clampInt(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  return Math.min(max, Math.max(min, Math.round(value)));
}

/** An optional limit: `null` when switched off. */
export function limitValue(enabled: boolean, value: number, min: number, max: number): number | null {
  return enabled ? clampInt(value, min, max) : null;
}

/** Actions whose shortcut text differs from the saved one. */
export function changedActions(draft: Settings, saved: Settings): Set<HotkeyAction> {
  const before = new Map(saved.hotkeys.map((b) => [b.action, b.accelerator]));
  return new Set(draft.hotkeys.filter((b) => before.get(b.action) !== b.accelerator).map((b) => b.action));
}
```

- [ ] **Step 4: Run and confirm they pass**

Run: `pnpm check && pnpm test`
Expected: no TypeScript errors; `hotkeys` (6) and `form` (3) pass.

- [ ] **Step 5: Commit**

```bash
git add ui/src/settings
git commit -m "feat(settings): Add shortcut recording, display, row flags and form helpers

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 7: Settings window UI

**Files:**
- Create: `ui/settings.html`, `ui/src/settings/main.ts`, `ui/src/settings/api.ts`, `ui/src/settings/settings.css`, `ui/src/settings/Settings.svelte`, `ui/src/settings/General.svelte`, `ui/src/settings/Capture.svelte`, `ui/src/settings/Hotkeys.svelte`, `ui/src/settings/HotkeyRecorder.svelte`, `ui/src/settings/Output.svelte`, `ui/src/settings/HistoryTab.svelte`, `ui/src/settings/Permissions.svelte`, `ui/src/lib/ChoiceDialog.svelte`, `ui/src/lib/i18n/settings.en.ts`
- Modify: `ui/src/lib/i18n/index.ts`, `vite.config.ts`

**Interfaces:**
- Consumes: Task 5 commands, Task 6 modules, `history/api` types, `lib`.
- Produces: `ChoiceDialog.svelte` (`open`, `title`, `message`, `choices: { value, label, primary? }[]`, `onchoose(value)`, `oncancel()`); `settings/api.ts` (also used by the first-run window in Task 8); `Permissions.svelte` (reused by the first-run window).
- Behaviour: tabs General / Capture / Hotkeys / Output / History / Permissions (spec §4). Edits go to a draft; Save (or ⌘S/Ctrl+S) calls `save_settings`, then reloads settings and `hotkey_status`; Revert drops the draft. The theme previews live. The history folder is changed immediately through its own flow (not by Save): pick folder → if it already holds a SnapJaw history: "Use that history" / Cancel; otherwise "Move existing history" / "Start fresh here" / Cancel. Hotkey rows show live conflict/invalid flags and, for unchanged rows, "In use by another app" / "Coming in a later version"; a row with a problem turns red. Recording a shortcut pauses global hotkeys until it ends.

- [ ] **Step 1: Strings**

`ui/src/lib/i18n/settings.en.ts`:
```ts
export const settings = {
  'settings.tab.general': 'General',
  'settings.tab.capture': 'Capture',
  'settings.tab.hotkeys': 'Hotkeys',
  'settings.tab.output': 'Output',
  'settings.tab.history': 'History',
  'settings.tab.permissions': 'Permissions',
  'settings.saved': 'Saved.',
  'settings.unsaved': 'Unsaved changes',
  'settings.loadFailed': 'Settings could not be loaded.',
  'settings.general.launchAtLogin': 'Launch SnapJaw at login',
  'settings.general.trayIcon': 'Show the tray icon',
  'settings.general.trayHint': 'Without the tray icon, use the hotkeys. Starting SnapJaw again opens this window.',
  'settings.general.theme': 'Theme',
  'settings.general.theme.system': 'Match the system',
  'settings.general.theme.light': 'Light',
  'settings.general.theme.dark': 'Dark',
  'settings.general.language': 'Language',
  'settings.general.languageHint': 'More languages may follow.',
  'settings.general.logs': 'Log file',
  'settings.general.openLogs': 'Show log file',
  'settings.general.logsHint': 'The log never contains screenshots, recognized text, notes, app names or file names.',
  'settings.capture.freeze': 'Freeze the screen while selecting',
  'settings.capture.pauseMedia': 'Also pause media while capturing (coming in a later version)',
  'settings.capture.multi': 'Multi-capture: Shift+drag adds areas, Enter finishes',
  'settings.capture.gapFill': 'Fill between areas',
  'settings.capture.gap.black': 'Black',
  'settings.capture.gap.transparent': 'Transparent',
  'settings.capture.gap.white': 'White',
  'settings.capture.layout': 'Layout of several areas',
  'settings.capture.layout.keep_positions': 'Keep positions',
  'settings.capture.layout.stack_vertical': 'Stack vertically',
  'settings.capture.layout.stack_grid': 'Stack in a grid',
  'settings.capture.padding': 'Space between stacked areas (px)',
  'settings.capture.showCursor': 'Show the mouse pointer in captures (not available yet)',
  'settings.capture.magnifier': 'Magnifier zoom: {n}×',
  'settings.capture.screenConfirm': 'Active screen: click to choose the screen',
  'settings.hotkeys.action': 'Action',
  'settings.hotkeys.shortcut': 'Shortcut',
  'settings.hotkeys.mode': 'Mode',
  'settings.hotkeys.delay': 'Delay',
  'settings.hotkeys.freeze': 'Freeze',
  'settings.hotkeys.after': 'After capture',
  'settings.hotkeys.none': 'Not set',
  'settings.hotkeys.record': 'Press the shortcut…',
  'settings.hotkeys.recordHint': 'Esc cancels, Backspace removes it.',
  'settings.hotkeys.clear': 'Remove shortcut',
  'settings.hotkeys.reset': 'Reset to defaults',
  'settings.hotkeys.delaySeconds': '{n} s',
  'settings.hotkeys.noDelay': 'None',
  'settings.hotkeys.useDefault': 'Default',
  'settings.hotkeys.freezeOn': 'On',
  'settings.hotkeys.freezeOff': 'Off',
  'settings.hotkeys.flag.conflict': 'Same shortcut as “{other}”',
  'settings.hotkeys.flag.invalid': 'Not a valid shortcut',
  'settings.hotkeys.flag.duplicate': 'Listed twice',
  'settings.hotkeys.flag.in_use': 'In use by another app',
  'settings.hotkeys.flag.not_available': 'Coming in a later version',
  'settings.hotkeys.rejected': 'That shortcut cannot be used: {reason}.',
  'settings.hotkeys.saveHint': 'Shortcuts take effect when you save.',
  'action.capture_region': 'Capture region',
  'action.capture_window': 'Capture window',
  'action.capture_screen': 'Capture active screen',
  'action.capture_all_screens': 'Capture all screens',
  'action.scrolling_capture': 'Scrolling capture',
  'action.ocr': 'Recognize text (OCR)',
  'action.color_picker': 'Color picker',
  'action.ruler': 'Ruler',
  'action.pin_last': 'Pin last capture',
  'action.open_last': 'Open last capture',
  'action.open_history': 'Open history',
  'after.open_editor': 'Open the editor',
  'after.instant': 'Copy and save at once',
  'after.copy_with_preview': 'Copy and show a preview',
  'after.pin': 'Pin (coming in a later version)',
  'settings.output.defaultAction': 'After a capture',
  'settings.output.copy': 'Copy to the clipboard',
  'settings.output.saveToFile': 'Save to a file',
  'settings.output.instantHint': 'These two apply to “Copy and save at once”. The editor and the preview have their own Copy and Save.',
  'settings.output.folder': 'Save folder',
  'settings.output.askEveryTime': 'Ask every time',
  'settings.output.chooseFolder': 'Choose a folder for saved screenshots',
  'settings.output.pattern': 'File name',
  'settings.output.preview': 'Example: {name}',
  'settings.output.tokens': 'Placeholders (click to add)',
  'token.app': 'app name',
  'token.stamp': 'ddmmyyhhmmss',
  'token.rand': '6 random digits',
  'token.date': 'YYYY-MM-DD',
  'token.time': 'HH.MM.SS',
  'token.day': 'day',
  'token.month': 'month',
  'token.year': 'year',
  'token.hour': 'hour',
  'token.minute': 'minute',
  'token.second': 'second',
  'token.mode': 'capture mode',
  'token.n': 'capture number since SnapJaw started',
  'settings.output.format': 'Format',
  'settings.output.format.png': 'PNG (lossless)',
  'settings.output.format.jpeg': 'JPG',
  'settings.output.format.webp': 'WebP (lossless)',
  'settings.output.pngLevel': 'PNG compression: {n}',
  'settings.output.pngHint': '1 is fastest, 9 gives the smallest files.',
  'settings.output.jpegQuality': 'JPG quality: {n}',
  'settings.output.webpHint': 'WebP files are always lossless.',
  'settings.output.resolution': 'Resolution',
  'settings.output.resolution.native': 'Native (sharpest)',
  'settings.output.resolution.standard': 'Standard 1× (smaller files)',
  'settings.history.enabled': 'Keep a history of captures',
  'settings.history.location': 'History folder',
  'settings.history.default': 'Private app-data folder (default)',
  'settings.history.change': 'Change…',
  'settings.history.useDefault': 'Use the default folder',
  'settings.history.chooseFolder': 'Choose a folder for the history',
  'settings.history.maxAge': 'Delete captures older than',
  'settings.history.days': 'days',
  'settings.history.maxSize': 'Keep history under',
  'settings.history.mb': 'MB',
  'settings.history.starredKept': 'Starred captures are never deleted automatically.',
  'settings.history.usage': 'In history: {count} · {size}',
  'settings.history.open': 'Open History',
  'settings.history.clearAll': 'Clear all…',
  'settings.history.moveTitle': 'Change the history folder?',
  'settings.history.moveMessage':
    'Move your captures to the new folder, or start with an empty history there. Moving copies everything, checks the copy, and only then deletes the old files.',
  'settings.history.move': 'Move existing history',
  'settings.history.fresh': 'Start fresh here',
  'settings.history.useExistingTitle': 'That folder already has a SnapJaw history',
  'settings.history.useExistingMessage': 'SnapJaw will use the history in that folder. Your current history stays where it is.',
  'settings.history.useExisting': 'Use that history',
  'settings.history.moving': 'Moving history…',
  'settings.history.moved': 'Moved {count} captures ({size}).',
  'settings.history.leftBehind': 'Old files that could not be removed: {n}.',
  'settings.history.switched': 'History folder changed.',
  'settings.permissions.none': 'SnapJaw needs no special permissions on this system.',
  'settings.permissions.screen': 'Screen Recording',
  'settings.permissions.screenHint': 'Needed for every capture.',
  'settings.permissions.accessibility': 'Accessibility',
  'settings.permissions.accessibilityHint': 'Needed later for scrolling capture.',
  'settings.permissions.granted': 'Allowed',
  'settings.permissions.missing': 'Not allowed',
  'settings.permissions.open': 'Open System Settings',
  'settings.permissions.recheck': 'SnapJaw checks again when you come back to this window. macOS may ask you to reopen SnapJaw.',
} as const;
```
In `ui/src/lib/i18n/index.ts` add `import { settings } from './settings.en';` and include `...settings` in `en`.

- [ ] **Step 2: Page, API, shared CSS, choice dialog**

`ui/settings.html`:
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>SnapJaw Settings</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/settings/main.ts"></script>
  </body>
</html>
```

`ui/src/settings/main.ts`:
```ts
import './settings.css';
import { boot } from '../lib/page';
import Settings from './Settings.svelte';

void boot(Settings);
```

`ui/src/settings/api.ts`:
```ts
import { invoke } from '@tauri-apps/api/core';
import type { HistoryStats } from '../history/api';
import type { HotkeyAction, HotkeyBinding, ImageFormat, Settings } from '../lib/settings-types';
import type { HotkeyIssue, HotkeyStatus } from './hotkeys';

export type { HistoryStats };

export interface LocationInfo {
  path: string;
  isDefault: boolean;
}

export interface FolderInfo {
  hasHistory: boolean;
  isCurrent: boolean;
}

export interface LocationChange {
  settings: Settings;
  moved: { captures: number; bytes: number; leftBehind: number } | null;
  notice: string | null;
}

export interface PermissionStatus {
  required: boolean;
  screenRecording: boolean;
  accessibility: boolean;
}

export type PermissionKind = 'screen_recording' | 'accessibility';

export const getSettings = () => invoke<Settings>('get_settings');
export const saveSettings = (settings: Settings) => invoke<void>('save_settings', { settings });
export const hotkeyStatus = () => invoke<Partial<Record<HotkeyAction, HotkeyStatus>>>('hotkey_status');
export const pickFolder = (title: string) => invoke<string | null>('pick_folder', { title });
export const filenamePreview = (pattern: string, format: ImageFormat) => invoke<string>('filename_preview', { pattern, format });
export const hotkeyCheck = (bindings: HotkeyBinding[]) => invoke<HotkeyIssue[]>('hotkey_check', { bindings });
export const acceleratorCheck = (text: string) => invoke<string>('accelerator_check', { text });
export const defaultHotkeys = () => invoke<HotkeyBinding[]>('default_hotkeys');
export const hotkeysSuspend = (suspended: boolean) => invoke<void>('hotkeys_suspend', { suspended });
export const historyLocation = () => invoke<LocationInfo>('history_location');
export const inspectHistoryFolder = (path: string | null) => invoke<FolderInfo>('inspect_history_folder', { path });
export const changeHistoryLocation = (target: string | null, mode: 'move' | 'fresh') =>
  invoke<LocationChange>('change_history_location', { target, mode });
export const historyStats = () => invoke<HistoryStats>('history_stats');
export const historyClear = (includeStarred: boolean) => invoke<number>('history_clear', { includeStarred });
export const openLogFolder = () => invoke<void>('open_log_folder');
export const permissionsStatus = () => invoke<PermissionStatus>('permissions_status');
export const openPermissionSettings = (kind: PermissionKind) => invoke<void>('open_permission_settings', { kind });
export const openHistory = () => invoke<void>('open_history');
```

`ui/src/settings/settings.css`:
```css
/* Shared layout of the settings tabs (also used by the first-run window). */
.tab {
  display: grid;
  gap: 18px;
  align-content: start;
  max-inline-size: 820px;
}

.row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.field {
  display: grid;
  gap: 6px;
  justify-items: start;
  margin: 0;
  padding: 0;
  border: none;
  min-inline-size: 0;
}

.field > select,
.field > input[type='text'] {
  min-inline-size: 280px;
}

.inline {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.hint {
  margin: 0;
  font-size: 12px;
  color: var(--text-muted);
}

.path {
  padding-block: 3px;
  padding-inline: 8px;
  border-radius: var(--radius-sm);
  background: var(--surface-2);
  font-size: 12px;
  user-select: text;
  word-break: break-all;
}

legend {
  padding: 0;
  margin-block-end: 6px;
  font-weight: 600;
}
```

`ui/src/lib/ChoiceDialog.svelte`:
```svelte
<script lang="ts">
  import { t } from './i18n';

  type Choice = { value: string; label: string; primary?: boolean };

  let {
    open,
    title,
    message,
    choices,
    onchoose,
    oncancel,
  }: {
    open: boolean;
    title: string;
    message: string;
    choices: Choice[];
    onchoose: (value: string) => void;
    oncancel: () => void;
  } = $props();

  let cancelButton = $state<HTMLButtonElement>();

  $effect(() => {
    if (open) queueMicrotask(() => cancelButton?.focus());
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
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="choice-title" aria-describedby="choice-message">
      <h2 id="choice-title">{title}</h2>
      <p id="choice-message">{message}</p>
      <div class="buttons">
        <button bind:this={cancelButton} onclick={oncancel}>{t('common.cancel')}</button>
        {#each choices as c (c.value)}
          <button class={c.primary ? 'primary' : ''} onclick={() => onchoose(c.value)}>{c.label}</button>
        {/each}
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
    inline-size: min(480px, calc(100vw - 48px));
    padding: 20px;
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: var(--shadow);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
```

In `vite.config.ts`, add `'settings'` to `pages`.

- [ ] **Step 3: General, Capture, Permissions tabs**

`ui/src/settings/General.svelte`:
```svelte
<script lang="ts">
  import { t } from '../lib/i18n';
  import type { Settings } from '../lib/settings-types';
  import * as api from './api';

  let { settings = $bindable() }: { settings: Settings } = $props();
  let error = $state('');

  async function showLogs() {
    error = '';
    try {
      await api.openLogFolder();
    } catch (e) {
      error = String(e);
    }
  }
</script>

<section class="tab">
  <label class="row"><input type="checkbox" bind:checked={settings.general.launch_at_login} /> {t('settings.general.launchAtLogin')}</label>
  <div class="field">
    <label class="row"><input type="checkbox" bind:checked={settings.general.show_tray_icon} /> {t('settings.general.trayIcon')}</label>
    {#if !settings.general.show_tray_icon}
      <p class="hint">{t('settings.general.trayHint')}</p>
    {/if}
  </div>
  <label class="field">
    <span>{t('settings.general.theme')}</span>
    <select bind:value={settings.general.theme}>
      <option value="system">{t('settings.general.theme.system')}</option>
      <option value="light">{t('settings.general.theme.light')}</option>
      <option value="dark">{t('settings.general.theme.dark')}</option>
    </select>
  </label>
  <label class="field">
    <span>{t('settings.general.language')}</span>
    <select bind:value={settings.general.language} disabled>
      <option value="en">English</option>
    </select>
    <span class="hint">{t('settings.general.languageHint')}</span>
  </label>
  <div class="field">
    <span>{t('settings.general.logs')}</span>
    <button onclick={() => void showLogs()}>{t('settings.general.openLogs')}</button>
    <p class="hint">{t('settings.general.logsHint')}</p>
    {#if error}<p class="error">{error}</p>{/if}
  </div>
</section>
```

`ui/src/settings/Capture.svelte`:
```svelte
<script lang="ts">
  import { t, type StringKey } from '../lib/i18n';
  import type { GapFill, MultiLayout, Settings } from '../lib/settings-types';
  import { LIMITS, clampInt } from './form';

  let { settings = $bindable() }: { settings: Settings } = $props();

  const GAPS: GapFill[] = ['black', 'transparent', 'white'];
  const LAYOUTS: MultiLayout[] = ['keep_positions', 'stack_vertical', 'stack_grid'];
</script>

<section class="tab">
  <label class="row"><input type="checkbox" bind:checked={settings.capture.freeze} /> {t('settings.capture.freeze')}</label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.pause_media} disabled /> {t('settings.capture.pauseMedia')}</label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.multi_capture} /> {t('settings.capture.multi')}</label>
  <label class="field">
    <span>{t('settings.capture.gapFill')}</span>
    <select bind:value={settings.capture.gap_fill}>
      {#each GAPS as g (g)}
        <option value={g}>{t(`settings.capture.gap.${g}` as StringKey)}</option>
      {/each}
    </select>
  </label>
  <label class="field">
    <span>{t('settings.capture.layout')}</span>
    <select bind:value={settings.capture.multi_layout}>
      {#each LAYOUTS as l (l)}
        <option value={l}>{t(`settings.capture.layout.${l}` as StringKey)}</option>
      {/each}
    </select>
  </label>
  <label class="field">
    <span>{t('settings.capture.padding')}</span>
    <input
      type="number"
      min={LIMITS.stackPadding[0]}
      max={LIMITS.stackPadding[1]}
      value={settings.capture.stack_padding}
      onchange={(e) => (settings.capture.stack_padding = clampInt(e.currentTarget.valueAsNumber, ...LIMITS.stackPadding))}
    />
  </label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.show_cursor} disabled /> {t('settings.capture.showCursor')}</label>
  <label class="field">
    <span>{t('settings.capture.magnifier', { n: settings.capture.magnifier_zoom })}</span>
    <input type="range" min={LIMITS.magnifierZoom[0]} max={LIMITS.magnifierZoom[1]} step="1" bind:value={settings.capture.magnifier_zoom} />
  </label>
  <label class="row"><input type="checkbox" bind:checked={settings.capture.screen_confirm} /> {t('settings.capture.screenConfirm')}</label>
</section>
```

`ui/src/settings/Permissions.svelte`:
```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from '../lib/i18n';
  import * as api from './api';

  let status = $state<api.PermissionStatus | null>(null);

  async function refresh() {
    status = await api.permissionsStatus().catch(() => null);
  }

  async function open(kind: api.PermissionKind) {
    await api.openPermissionSettings(kind).catch(() => {});
    await refresh();
  }

  onMount(() => {
    void refresh();
    // Re-check when the user comes back from System Settings (spec §5).
    const onFocus = () => void refresh();
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  });

  const rows = $derived(
    status
      ? [
          { kind: 'screen_recording' as const, label: t('settings.permissions.screen'), hint: t('settings.permissions.screenHint'), granted: status.screenRecording },
          { kind: 'accessibility' as const, label: t('settings.permissions.accessibility'), hint: t('settings.permissions.accessibilityHint'), granted: status.accessibility },
        ]
      : [],
  );
</script>

<section class="tab">
  {#if status && !status.required}
    <p>{t('settings.permissions.none')}</p>
  {:else if status}
    {#each rows as row (row.kind)}
      <div class="permission">
        <div>
          <h3>{row.label}</h3>
          <p class="hint">{row.hint}</p>
        </div>
        <span class="badge {row.granted ? 'ok' : 'danger'}">
          {row.granted ? t('settings.permissions.granted') : t('settings.permissions.missing')}
        </span>
        <button onclick={() => void open(row.kind)}>{t('settings.permissions.open')}</button>
      </div>
    {/each}
    <p class="hint">{t('settings.permissions.recheck')}</p>
  {/if}
</section>

<style>
  .permission {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }
</style>
```

- [ ] **Step 4: Hotkeys tab**

`ui/src/settings/HotkeyRecorder.svelte`:
```svelte
<script lang="ts">
  import Icon from '../lib/Icon.svelte';
  import { t } from '../lib/i18n';
  import * as api from './api';
  import { displayAccel, recordKey } from './hotkeys';

  let { value = $bindable(), isMac }: { value: string | null; isMac: boolean } = $props();

  let recording = $state(false);
  let error = $state('');

  async function start() {
    error = '';
    recording = true;
    // Global hotkeys would fire instead of reaching this window.
    await api.hotkeysSuspend(true).catch(() => {});
  }

  async function stop() {
    if (!recording) return;
    recording = false;
    await api.hotkeysSuspend(false).catch(() => {});
  }

  async function onKeyDown(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    const r = recordKey(e, isMac);
    if (r.kind === 'pending') return;
    if (r.kind === 'clear') value = null;
    if (r.kind === 'done') {
      try {
        value = await api.acceleratorCheck(r.accelerator);
      } catch (reason) {
        error = t('settings.hotkeys.rejected', { reason: String(reason) });
      }
    }
    await stop();
  }
</script>

<span class="recorder">
  <button
    class="combo"
    class:recording
    aria-pressed={recording}
    onclick={() => void (recording ? stop() : start())}
    onkeydown={onKeyDown}
    onblur={() => void stop()}
  >
    {recording ? t('settings.hotkeys.record') : value ? displayAccel(value, isMac) : t('settings.hotkeys.none')}
  </button>
  {#if value && !recording}
    <button class="icon ghost" title={t('settings.hotkeys.clear')} aria-label={t('settings.hotkeys.clear')} onclick={() => (value = null)}>
      <Icon name="close" size={14} />
    </button>
  {/if}
  {#if recording}<span class="hint">{t('settings.hotkeys.recordHint')}</span>{/if}
  {#if error}<span class="error">{error}</span>{/if}
</span>

<style>
  .recorder {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }

  .combo {
    min-inline-size: 120px;
    font-variant-numeric: tabular-nums;
  }

  .combo.recording {
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
```

`ui/src/settings/Hotkeys.svelte`:
```svelte
<script lang="ts">
  import { t, type StringKey } from '../lib/i18n';
  import type { AfterCapture, HotkeyAction, HotkeyBinding, Settings } from '../lib/settings-types';
  import * as api from './api';
  import { changedActions } from './form';
  import HotkeyRecorder from './HotkeyRecorder.svelte';
  import {
    ACTION_MODE,
    flagsFor,
    freezeToOverride,
    isCaptureAction,
    overrideToFreeze,
    type Flag,
    type HotkeyIssue,
    type HotkeyStatus,
    type Override,
  } from './hotkeys';

  let {
    settings = $bindable(),
    saved,
    status,
  }: {
    settings: Settings;
    saved: Settings;
    status: Partial<Record<HotkeyAction, HotkeyStatus>>;
  } = $props();

  const isMac = navigator.userAgent.includes('Mac');
  const DELAYS = [0, 3, 5, 10];
  const AFTER: AfterCapture[] = ['open_editor', 'instant', 'copy_with_preview', 'pin'];

  let issues = $state.raw<HotkeyIssue[]>([]);
  let timer = 0;

  // Re-check the edited bindings whenever any of them changes.
  $effect(() => {
    const bindings = JSON.parse(JSON.stringify(settings.hotkeys)) as HotkeyBinding[];
    window.clearTimeout(timer);
    timer = window.setTimeout(() => {
      api.hotkeyCheck(bindings).then((r) => (issues = r), () => {});
    }, 150);
  });

  const changed = $derived(changedActions(settings, saved));

  function flagText(f: Flag): string {
    if (f.kind === 'conflict') return t('settings.hotkeys.flag.conflict', { other: t(`action.${f.with}` as StringKey) });
    return t(`settings.hotkeys.flag.${f.kind}` as StringKey);
  }

  async function reset() {
    settings.hotkeys = await api.defaultHotkeys();
  }
</script>

<section class="tab">
  <table class="hotkeys">
    <thead>
      <tr>
        <th scope="col">{t('settings.hotkeys.action')}</th>
        <th scope="col">{t('settings.hotkeys.shortcut')}</th>
        <th scope="col">{t('settings.hotkeys.mode')}</th>
        <th scope="col">{t('settings.hotkeys.delay')}</th>
        <th scope="col">{t('settings.hotkeys.freeze')}</th>
        <th scope="col">{t('settings.hotkeys.after')}</th>
      </tr>
    </thead>
    <tbody>
      {#each settings.hotkeys as binding (binding.action)}
        {@const flags = flagsFor(binding.action, issues, status, changed.has(binding.action))}
        {@const capture = isCaptureAction(binding.action)}
        {@const mode = ACTION_MODE[binding.action]}
        <tr class:problem={flags.some((f) => f.kind !== 'not_available')}>
          <th scope="row">{t(`action.${binding.action}` as StringKey)}</th>
          <td>
            <HotkeyRecorder bind:value={binding.accelerator} {isMac} />
            {#each flags as f, i (i)}
              <span class="badge {f.kind === 'not_available' ? '' : 'danger'}">{flagText(f)}</span>
            {/each}
          </td>
          <td class="muted">{mode ? t(mode) : '—'}</td>
          <td>
            {#if capture}
              <select bind:value={binding.delay_secs} aria-label={t('settings.hotkeys.delay')}>
                {#each DELAYS as d (d)}
                  <option value={d}>{d === 0 ? t('settings.hotkeys.noDelay') : t('settings.hotkeys.delaySeconds', { n: d })}</option>
                {/each}
              </select>
            {:else}—{/if}
          </td>
          <td>
            {#if capture}
              <select
                value={freezeToOverride(binding.freeze)}
                aria-label={t('settings.hotkeys.freeze')}
                onchange={(e) => (binding.freeze = overrideToFreeze(e.currentTarget.value as Override))}
              >
                <option value="default">{t('settings.hotkeys.useDefault')}</option>
                <option value="on">{t('settings.hotkeys.freezeOn')}</option>
                <option value="off">{t('settings.hotkeys.freezeOff')}</option>
              </select>
            {:else}—{/if}
          </td>
          <td>
            {#if capture}
              <select
                value={binding.after_capture ?? 'default'}
                aria-label={t('settings.hotkeys.after')}
                onchange={(e) => {
                  const v = e.currentTarget.value;
                  binding.after_capture = v === 'default' ? null : (v as AfterCapture);
                }}
              >
                <option value="default">{t('settings.hotkeys.useDefault')}</option>
                {#each AFTER as a (a)}
                  <option value={a}>{t(`after.${a}` as StringKey)}</option>
                {/each}
              </select>
            {:else}—{/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  <div class="inline">
    <button onclick={() => void reset()}>{t('settings.hotkeys.reset')}</button>
    <span class="hint">{t('settings.hotkeys.saveHint')}</span>
  </div>
</section>

<style>
  .hotkeys {
    border-collapse: collapse;
    inline-size: 100%;
  }

  th,
  td {
    padding-block: 6px;
    padding-inline: 8px;
    border-block-end: 1px solid var(--border);
    text-align: start;
    vertical-align: middle;
  }

  thead th {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
  }

  tbody th {
    font-weight: 500;
    white-space: nowrap;
  }

  td .badge {
    margin-inline-start: 6px;
  }

  tr.problem {
    background: var(--danger-soft);
  }

  tr.problem th {
    color: var(--danger);
  }
</style>
```

- [ ] **Step 5: Output and History tabs**

`ui/src/settings/Output.svelte`:
```svelte
<script lang="ts">
  import { t, type StringKey } from '../lib/i18n';
  import type { AfterCapture, ImageFormat, OutputResolution, Settings } from '../lib/settings-types';
  import * as api from './api';

  let { settings = $bindable() }: { settings: Settings } = $props();

  const AFTER: AfterCapture[] = ['open_editor', 'instant', 'copy_with_preview', 'pin'];
  const FORMATS: ImageFormat[] = ['png', 'jpeg', 'webp'];
  const RESOLUTIONS: OutputResolution[] = ['native', 'standard'];
  const TOKENS = ['app', 'stamp', 'rand', 'date', 'time', 'day', 'month', 'year', 'hour', 'minute', 'second', 'mode', 'n'];

  let example = $state('');
  let timer = 0;

  $effect(() => {
    const pattern = settings.output.filename_pattern;
    const format = settings.output.format;
    window.clearTimeout(timer);
    timer = window.setTimeout(() => {
      api.filenamePreview(pattern, format).then(
        (name) => (example = name),
        () => (example = ''),
      );
    }, 150);
  });

  async function chooseFolder() {
    const path = await api.pickFolder(t('settings.output.chooseFolder'));
    if (path) settings.output.save_folder = path;
  }
</script>

<section class="tab">
  <label class="field">
    <span>{t('settings.output.defaultAction')}</span>
    <select bind:value={settings.output.default_action}>
      {#each AFTER as a (a)}
        <option value={a}>{t(`after.${a}` as StringKey)}</option>
      {/each}
    </select>
  </label>
  <div class="field">
    <label class="row"><input type="checkbox" bind:checked={settings.output.copy_to_clipboard} /> {t('settings.output.copy')}</label>
    <label class="row"><input type="checkbox" bind:checked={settings.output.save_to_file} /> {t('settings.output.saveToFile')}</label>
    <p class="hint">{t('settings.output.instantHint')}</p>
  </div>
  <div class="field">
    <span>{t('settings.output.folder')}</span>
    <div class="inline">
      <span class="path">{settings.output.save_folder ?? t('settings.output.askEveryTime')}</span>
      <button onclick={() => void chooseFolder()}>{t('common.choose')}</button>
      {#if settings.output.save_folder}
        <button class="ghost" onclick={() => (settings.output.save_folder = null)}>{t('common.clear')}</button>
      {/if}
    </div>
  </div>
  <div class="field">
    <label for="pattern">{t('settings.output.pattern')}</label>
    <input id="pattern" type="text" spellcheck="false" autocomplete="off" bind:value={settings.output.filename_pattern} />
    <span class="hint">{t('settings.output.preview', { name: example })}</span>
    <span class="hint">{t('settings.output.tokens')}</span>
    <div class="inline">
      {#each TOKENS as token (token)}
        <button class="ghost token" title={t(`token.${token}` as StringKey)} onclick={() => (settings.output.filename_pattern += '{' + token + '}')}>
          <code>{'{' + token + '}'}</code>
        </button>
      {/each}
    </div>
  </div>
  <fieldset class="field">
    <legend>{t('settings.output.format')}</legend>
    {#each FORMATS as f (f)}
      <label class="row"><input type="radio" name="format" value={f} bind:group={settings.output.format} /> {t(`settings.output.format.${f}` as StringKey)}</label>
    {/each}
    {#if settings.output.format === 'png'}
      <label class="field">
        <span>{t('settings.output.pngLevel', { n: settings.output.png_level })}</span>
        <input type="range" min="1" max="9" step="1" bind:value={settings.output.png_level} />
        <span class="hint">{t('settings.output.pngHint')}</span>
      </label>
    {:else if settings.output.format === 'jpeg'}
      <label class="field">
        <span>{t('settings.output.jpegQuality', { n: settings.output.jpeg_quality })}</span>
        <input type="range" min="1" max="100" step="1" bind:value={settings.output.jpeg_quality} />
      </label>
    {:else}
      <p class="hint">{t('settings.output.webpHint')}</p>
    {/if}
  </fieldset>
  <fieldset class="field">
    <legend>{t('settings.output.resolution')}</legend>
    {#each RESOLUTIONS as r (r)}
      <label class="row"><input type="radio" name="resolution" value={r} bind:group={settings.output.resolution} /> {t(`settings.output.resolution.${r}` as StringKey)}</label>
    {/each}
  </fieldset>
</section>

<style>
  .token {
    padding-inline: 4px;
    min-block-size: 22px;
  }
</style>
```

`ui/src/settings/HistoryTab.svelte`:
```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import ChoiceDialog from '../lib/ChoiceDialog.svelte';
  import ConfirmDialog from '../lib/ConfirmDialog.svelte';
  import { formatBytes } from '../lib/format';
  import { t } from '../lib/i18n';
  import type { Settings } from '../lib/settings-types';
  import * as api from './api';
  import { LIMITS, clampInt } from './form';

  let {
    settings = $bindable(),
    onLocationChanged,
  }: {
    settings: Settings;
    onLocationChanged: (saved: Settings) => void;
  } = $props();

  let location = $state<api.LocationInfo | null>(null);
  let stats = $state<api.HistoryStats | null>(null);
  /** A chosen folder waiting for "Move" / "Start fresh" / "Use that history". */
  let pending = $state<{ path: string | null; hasHistory: boolean } | null>(null);
  let busy = $state(false);
  let message = $state('');
  let confirmClear = $state(false);

  async function refresh() {
    location = await api.historyLocation().catch(() => null);
    stats = await api.historyStats().catch(() => null);
  }

  async function choose(path: string | null) {
    message = '';
    try {
      const info = await api.inspectHistoryFolder(path);
      if (!info.isCurrent) pending = { path, hasHistory: info.hasHistory };
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    }
  }

  async function changeFolder() {
    const path = await api.pickFolder(t('settings.history.chooseFolder'));
    if (path) await choose(path);
  }

  async function apply(mode: 'move' | 'fresh') {
    const p = pending;
    pending = null;
    if (!p) return;
    busy = true;
    message = mode === 'move' ? t('settings.history.moving') : '';
    try {
      const r = await api.changeHistoryLocation(p.path, mode);
      onLocationChanged(r.settings);
      message = r.moved
        ? t('settings.history.moved', { count: r.moved.captures, size: formatBytes(r.moved.bytes) }) +
          (r.moved.leftBehind ? ` ${t('settings.history.leftBehind', { n: r.moved.leftBehind })}` : '')
        : t('settings.history.switched');
      if (r.notice) message += ` ${r.notice}`;
      await refresh();
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    } finally {
      busy = false;
    }
  }

  async function clearAll(includeStarred: boolean) {
    confirmClear = false;
    try {
      await api.historyClear(includeStarred);
      await refresh();
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    }
  }

  onMount(() => {
    void refresh();
  });
</script>

<section class="tab">
  <label class="row"><input type="checkbox" bind:checked={settings.history.enabled} /> {t('settings.history.enabled')}</label>

  <div class="field">
    <span>{t('settings.history.location')}</span>
    <span class="path">{location ? location.path : '…'}</span>
    {#if location?.isDefault}<span class="hint">{t('settings.history.default')}</span>{/if}
    <div class="inline">
      <button onclick={() => void changeFolder()} disabled={busy}>{t('settings.history.change')}</button>
      {#if location && !location.isDefault}
        <button class="ghost" onclick={() => void choose(null)} disabled={busy}>{t('settings.history.useDefault')}</button>
      {/if}
    </div>
  </div>

  <div class="field">
    <label class="row">
      <input
        type="checkbox"
        checked={settings.history.max_age_days !== null}
        onchange={(e) => (settings.history.max_age_days = e.currentTarget.checked ? 30 : null)}
      />
      {t('settings.history.maxAge')}
      <input
        type="number"
        min={LIMITS.maxAgeDays[0]}
        max={LIMITS.maxAgeDays[1]}
        disabled={settings.history.max_age_days === null}
        value={settings.history.max_age_days ?? 30}
        onchange={(e) => (settings.history.max_age_days = clampInt(e.currentTarget.valueAsNumber, ...LIMITS.maxAgeDays))}
      />
      {t('settings.history.days')}
    </label>
    <label class="row">
      <input
        type="checkbox"
        checked={settings.history.max_size_mb !== null}
        onchange={(e) => (settings.history.max_size_mb = e.currentTarget.checked ? 2048 : null)}
      />
      {t('settings.history.maxSize')}
      <input
        type="number"
        min={LIMITS.maxSizeMb[0]}
        max={LIMITS.maxSizeMb[1]}
        disabled={settings.history.max_size_mb === null}
        value={settings.history.max_size_mb ?? 2048}
        onchange={(e) => (settings.history.max_size_mb = clampInt(e.currentTarget.valueAsNumber, ...LIMITS.maxSizeMb))}
      />
      {t('settings.history.mb')}
    </label>
    <p class="hint">{t('settings.history.starredKept')}</p>
  </div>

  <div class="field">
    {#if stats}
      <span>{t('settings.history.usage', { count: stats.count, size: formatBytes(stats.bytes) })}</span>
    {/if}
    <div class="inline">
      <button onclick={() => void api.openHistory()}>{t('settings.history.open')}</button>
      <button onclick={() => (confirmClear = true)}>{t('settings.history.clearAll')}</button>
    </div>
  </div>

  {#if message}<p role="status">{message}</p>{/if}
</section>

<ChoiceDialog
  open={pending !== null && !pending.hasHistory}
  title={t('settings.history.moveTitle')}
  message={t('settings.history.moveMessage')}
  choices={[
    { value: 'fresh', label: t('settings.history.fresh') },
    { value: 'move', label: t('settings.history.move'), primary: true },
  ]}
  onchoose={(v) => void apply(v === 'move' ? 'move' : 'fresh')}
  oncancel={() => (pending = null)}
/>

<ConfirmDialog
  open={pending !== null && pending.hasHistory}
  title={t('settings.history.useExistingTitle')}
  message={t('settings.history.useExistingMessage')}
  confirmLabel={t('settings.history.useExisting')}
  onconfirm={() => void apply('fresh')}
  oncancel={() => (pending = null)}
/>

<ConfirmDialog
  open={confirmClear}
  title={t('history.clearAllTitle')}
  message={t('history.clearAllMessage')}
  confirmLabel={t('history.clearAllConfirm')}
  danger
  checkboxLabel={t('history.clearAllStarred')}
  onconfirm={(checked) => void clearAll(checked)}
  oncancel={() => (confirmClear = false)}
/>

<style>
  input[type='number'] {
    inline-size: 96px;
  }
</style>
```

- [ ] **Step 6: The window**

`ui/src/settings/Settings.svelte`:
```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { t, type StringKey } from '../lib/i18n';
  import type { HotkeyAction, Settings } from '../lib/settings-types';
  import { applyTheme } from '../lib/theme';
  import * as api from './api';
  import Capture from './Capture.svelte';
  import { TABS, clone, isDirty, type Tab } from './form';
  import General from './General.svelte';
  import HistoryTab from './HistoryTab.svelte';
  import Hotkeys from './Hotkeys.svelte';
  import type { HotkeyStatus } from './hotkeys';
  import Output from './Output.svelte';
  import Permissions from './Permissions.svelte';

  const isMac = navigator.userAgent.includes('Mac');

  let saved = $state.raw<Settings | null>(null);
  let draft = $state<Settings | null>(null);
  let status = $state.raw<Partial<Record<HotkeyAction, HotkeyStatus>>>({});
  let tab = $state<Tab>('general');
  let message = $state('');
  let saving = $state(false);
  let failed = $state(false);

  const dirty = $derived(saved !== null && draft !== null && isDirty(draft, saved));

  // Preview the theme while choosing it; Revert or closing without saving undoes it.
  $effect(() => {
    if (draft) applyTheme(document.documentElement, draft.general.theme);
  });

  async function load() {
    try {
      const s = await api.getSettings();
      saved = s;
      draft = clone(s);
      status = await api.hotkeyStatus();
    } catch {
      failed = true;
    }
  }

  async function save() {
    if (!draft || saving || !dirty) return;
    saving = true;
    message = '';
    try {
      await api.saveSettings(clone(draft));
      const s = await api.getSettings();
      saved = s;
      draft = clone(s);
      status = await api.hotkeyStatus();
      message = t('settings.saved');
    } catch (e) {
      message = t('common.failed', { reason: String(e) });
    } finally {
      saving = false;
    }
  }

  function revert() {
    if (saved) draft = clone(saved);
    message = '';
  }

  /** The history folder changed (already saved): keep the other unsaved edits. */
  function locationChanged(s: Settings) {
    saved = s;
    if (draft) draft.history.location = s.history.location;
  }

  function onKey(e: KeyboardEvent) {
    if ((isMac ? e.metaKey : e.ctrlKey) && e.code === 'KeyS') {
      e.preventDefault();
      void save();
    }
  }

  onMount(() => {
    void load();
  });
</script>

<svelte:window onkeydown={onKey} />

{#if failed}
  <p class="error loading">{t('settings.loadFailed')}</p>
{:else if draft && saved}
  <div class="settings">
    <nav class="tabs" role="tablist" aria-orientation="vertical">
      {#each TABS as id (id)}
        <button role="tab" id="tab-{id}" class="ghost" aria-selected={tab === id} aria-controls="panel" onclick={() => (tab = id)}>
          {t(`settings.tab.${id}` as StringKey)}
        </button>
      {/each}
    </nav>
    <div class="panel" id="panel" role="tabpanel" aria-labelledby="tab-{tab}">
      <h1>{t(`settings.tab.${tab}` as StringKey)}</h1>
      {#if tab === 'general'}
        <General bind:settings={draft} />
      {:else if tab === 'capture'}
        <Capture bind:settings={draft} />
      {:else if tab === 'hotkeys'}
        <Hotkeys bind:settings={draft} {saved} {status} />
      {:else if tab === 'output'}
        <Output bind:settings={draft} />
      {:else if tab === 'history'}
        <HistoryTab bind:settings={draft} onLocationChanged={locationChanged} />
      {:else}
        <Permissions />
      {/if}
    </div>
    <footer class="footer">
      <span class="message" role="status">{dirty ? t('settings.unsaved') : message}</span>
      <button onclick={revert} disabled={!dirty || saving}>{t('common.revert')}</button>
      <button class="primary" onclick={() => void save()} disabled={!dirty || saving}>{t('common.save')}</button>
    </footer>
  </div>
{:else}
  <p class="muted loading">{t('common.loading')}</p>
{/if}

<style>
  .settings {
    display: grid;
    grid-template-columns: 180px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) auto;
    block-size: 100%;
  }

  .tabs {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 12px;
    border-inline-end: 1px solid var(--border);
    background: var(--surface);
  }

  .tabs button {
    justify-content: flex-start;
  }

  .tabs button[aria-selected='true'] {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .panel {
    display: grid;
    align-content: start;
    gap: 16px;
    padding: 20px;
    overflow: auto;
  }

  .footer {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 8px;
    padding-block: 10px;
    padding-inline: 16px;
    border-block-start: 1px solid var(--border);
    background: var(--surface);
  }

  .message {
    margin-inline-end: auto;
    color: var(--text-muted);
  }

  .loading {
    padding: 24px;
  }
</style>
```

- [ ] **Step 7: Check and build**

```bash
pnpm check && pnpm test && pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
pnpm tauri build --debug --no-bundle
```
Expected: clean; `dist/settings.html` exists; the CSS guard passes for `settings/`; no Svelte warnings.

- [ ] **Step 8: Commit**

```bash
git add ui vite.config.ts
git commit -m "feat(settings): Add the settings window with all six tabs

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 9: OWNER RUN — settings on macOS**

Ask the owner to run `pnpm tauri dev` and check (tray → **Settings…**):
1. General: toggle "Launch SnapJaw at login", Save; System Settings → General → Login Items lists SnapJaw (turn it off again). Theme Dark/Light previews at once and, after Save, any open editor or History window follows. "Show log file" reveals `snapjaw.log` in Finder. Hide the tray icon and Save: the icon goes; run `./target/debug/snapjaw` (or `pnpm tauri dev` again) and the Settings window comes to the front; show the icon again.
2. Capture: turn on multi-capture, Save, **Alt+Shift+1**: Shift+drag works without editing JSON.
3. Hotkeys: click the Region shortcut and press ⌥⇧1 while recording: no capture starts (hotkeys paused) and the field shows ⌥⇧1. Set Window to the same shortcut: both rows turn red with "Same shortcut as …". Set Region to ⌘⇧3 (owned by macOS screenshots) and Save: that row says "In use by another app" (or it registers — report which), the other hotkeys still work. Set a delay of 3 s on Region and Save: the overlay appears 3 s after the hotkey. Reset to defaults, Save.
4. Output: file name `{date}_{mode}_{n}` shows "Example: 2026-…_region_1.png" live; Format JPG with quality 60 + Save, then an Instant capture (After a capture: "Copy and save at once") writes a `.jpg`. Choose a save folder, then Clear it ("Ask every time"). Set things back.
5. History: "Change…" → pick a new empty folder → "Move existing history": the message reports the moved count; the folder now has `history.db` + month folders; `~/Library/Application Support/org.snapjaw.desktop/history` is gone; History shows every capture. "Use the default folder" → "Move existing history" brings it back. Then "Change…" to another empty folder → "Start fresh here": History is empty; switching back with "Use the default folder" shows "That folder already has a SnapJaw history" → "Use that history": the old captures are back.
6. Permissions: both rows show their state; "Open System Settings" opens the right pane; after toggling Screen Recording there and returning, the badge updates (macOS may ask to reopen SnapJaw).
7. Unsaved edits show "Unsaved changes"; Revert restores them; ⌘S saves.

---
### Task 8: First-run window, follow-ups and the final owner run

1b-ii Task 7 shows two native dialogs on first run (`startup::first_run`: "Choose Folder… / Skip", then a folder picker) and writes settings either way. This task keeps that contract (one-time, skippable, settings written on any exit) and replaces the dialogs with a window that also shows the permissions and the default hotkeys.

**Files:**
- Create: `app/src/welcome.rs`, `app/capabilities/welcome.json`, `ui/welcome.html`, `ui/src/welcome/main.ts`, `ui/src/welcome/api.ts`, `ui/src/welcome/Welcome.svelte`, `ui/src/lib/i18n/welcome.en.ts`, `docs/superpowers/followups/1c-ui-followups.md`
- Modify: `app/src/startup.rs`, `app/src/lib.rs`, `app/src/command_list.rs`, `app/src/acl_tests.rs`, `ui/src/lib/i18n/index.ts`, `vite.config.ts`, `docs/superpowers/followups/1b-app-shell-followups.md`

**Interfaces:**
- Produces:
  - `welcome::open_window(&AppHandle)`; when the window is destroyed (Done, Skip or the close button) settings are saved, so the settings file exists and first run does not repeat. If the window cannot be created, settings are saved at once (no loop).
  - Commands (welcome window): `welcome_finish(saveFolder: Option<String>)`, `open_settings()`; plus `get_settings`, `pick_folder`, `permissions_status`, `open_permission_settings`
  - `startup::first_run(&AppHandle)` now opens this window.

- [ ] **Step 1: Backend**

`app/src/welcome.rs`:
```rust
//! First run (spec §3, owner decision 2026-11-26): a welcome window that asks for
//! the save folder (skippable), shows the macOS permissions and the default
//! hotkeys. Settings are written when it closes, however it closes, so it is
//! shown once.

use crate::settings_view;
use crate::state::{AppState, lock};
use crate::windows;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};

pub fn open_window(app: &AppHandle) {
    match windows::open(app, windows::WELCOME_LABEL, &windows::WELCOME) {
        Ok((window, true)) => {
            let app = app.clone();
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Destroyed) {
                    mark_done(&app);
                }
            });
        }
        Ok(_) => {}
        Err(e) => {
            tracing::warn!(error = %e, "welcome window could not be opened");
            // Never show a broken first run again on every start.
            mark_done(app);
        }
    }
}

/// Write the current settings; the settings file existing means "first run done".
fn mark_done(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    if let Err(e) = state.store.save(&settings) {
        tracing::warn!(error = %e, "settings could not be saved");
    }
}

/// Done/Skip: keep the chosen folder (if any) and close; closing saves settings.
#[tauri::command]
pub async fn welcome_finish(
    app: AppHandle,
    window: WebviewWindow,
    save_folder: Option<String>,
) -> Result<(), String> {
    if let Some(folder) = save_folder {
        lock(&app.state::<AppState>().settings).output.save_folder = Some(PathBuf::from(folder));
    }
    window.destroy().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_settings(app: AppHandle) {
    settings_view::open_window(&app);
}
```

In `app/src/startup.rs`, replace the whole `first_run` function (doc comment included) with:
```rust
/// First run: the welcome window asks for the save folder (skippable) and shows
/// permissions; settings are written when it closes, so this runs once. Skipping
/// leaves `save_folder = None`, so each save asks (spec §3).
pub fn first_run(app: &AppHandle) {
    crate::welcome::open_window(app);
}
```
and delete the now unused import line `use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};`.

`app/src/lib.rs`: add `pub mod welcome;`, and add `welcome::welcome_finish, welcome::open_settings,` to `generate_handler![…]`.

`app/src/command_list.rs`: append `"welcome_finish", "open_settings",`.

`app/capabilities/welcome.json`:
```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "welcome",
  "description": "First-run window: choose the save folder, see permissions, finish.",
  "windows": ["welcome"],
  "permissions": [
    "core:event:default",
    "allow-get-settings",
    "allow-pick-folder",
    "allow-permissions-status",
    "allow-open-permission-settings",
    "allow-welcome-finish",
    "allow-open-settings"
  ]
}
```
`app/src/acl_tests.rs`: add `("welcome", include_str!("../capabilities/welcome.json")),` to `CAPABILITIES`.

- [ ] **Step 2: The page**

`ui/src/lib/i18n/welcome.en.ts`:
```ts
export const welcome = {
  'welcome.title': 'Welcome to SnapJaw',
  'welcome.intro': 'SnapJaw lives in the menu bar (the system tray on Windows and Linux). Three quick things before you start:',
  'welcome.folderTitle': 'Where should screenshots be saved?',
  'welcome.folderHint': 'You can skip this. SnapJaw then asks each time it saves, and you can pick a folder later in Settings → Output.',
  'welcome.noFolder': 'Ask every time',
  'welcome.chooseFolder': 'Folder for saved screenshots',
  'welcome.permissionsTitle': 'Permissions',
  'welcome.hotkeysTitle': 'Hotkeys',
  'welcome.hotkeys':
    'Capture a region with {region}, a window with {window}, the active screen with {screen} and all screens with {all}. {history} opens History.',
  'welcome.openSettings': 'Change hotkeys in Settings',
  'welcome.done': 'Done',
  'welcome.skip': 'Skip and finish',
} as const;
```
In `ui/src/lib/i18n/index.ts` add `import { welcome } from './welcome.en';` and include `...welcome` in `en`.

`ui/welcome.html`:
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Welcome to SnapJaw</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/welcome/main.ts"></script>
  </body>
</html>
```

`ui/src/welcome/main.ts`:
```ts
import '../settings/settings.css';
import { boot } from '../lib/page';
import Welcome from './Welcome.svelte';

void boot(Welcome);
```

`ui/src/welcome/api.ts`:
```ts
import { invoke } from '@tauri-apps/api/core';

export const finish = (saveFolder: string | null) => invoke<void>('welcome_finish', { saveFolder });
export const openSettings = () => invoke<void>('open_settings');
```

`ui/src/welcome/Welcome.svelte`:
```svelte
<script lang="ts">
  import { t } from '../lib/i18n';
  import * as settingsApi from '../settings/api';
  import { displayAccel } from '../settings/hotkeys';
  import Permissions from '../settings/Permissions.svelte';
  import * as api from './api';

  const isMac = navigator.userAgent.includes('Mac');
  const keys = {
    region: displayAccel('Alt+Shift+1', isMac),
    window: displayAccel('Alt+Shift+2', isMac),
    screen: displayAccel('Alt+Shift+3', isMac),
    all: displayAccel('Alt+Shift+4', isMac),
    history: displayAccel('Alt+Shift+H', isMac),
  };

  let folder = $state<string | null>(null);
  let finishing = $state(false);

  async function choose() {
    const path = await settingsApi.pickFolder(t('welcome.chooseFolder'));
    if (path) folder = path;
  }

  async function finish() {
    finishing = true;
    try {
      await api.finish(folder);
    } catch {
      finishing = false;
    }
  }
</script>

<div class="welcome">
  <header>
    <h1>{t('welcome.title')}</h1>
    <p class="muted">{t('welcome.intro')}</p>
  </header>

  <section class="card">
    <h2>{t('welcome.folderTitle')}</h2>
    <p class="hint">{t('welcome.folderHint')}</p>
    <div class="inline">
      <span class="path">{folder ?? t('welcome.noFolder')}</span>
      <button onclick={() => void choose()}>{t('common.choose')}</button>
      {#if folder}
        <button class="ghost" onclick={() => (folder = null)}>{t('common.clear')}</button>
      {/if}
    </div>
  </section>

  <section class="card">
    <h2>{t('welcome.permissionsTitle')}</h2>
    <Permissions />
  </section>

  <section class="card">
    <h2>{t('welcome.hotkeysTitle')}</h2>
    <p>{t('welcome.hotkeys', keys)}</p>
    <div><button class="ghost" onclick={() => void api.openSettings()}>{t('welcome.openSettings')}</button></div>
  </section>

  <footer>
    <button class="primary" onclick={() => void finish()} disabled={finishing}>
      {folder ? t('welcome.done') : t('welcome.skip')}
    </button>
  </footer>
</div>

<style>
  .welcome {
    display: grid;
    gap: 14px;
    align-content: start;
    block-size: 100%;
    padding: 20px;
    overflow: auto;
  }

  header {
    display: grid;
    gap: 6px;
  }

  .card {
    display: grid;
    gap: 10px;
    padding: 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }

  footer {
    display: flex;
    justify-content: flex-end;
  }
</style>
```

In `vite.config.ts`, add `'welcome'` to `pages` (it now reads `['overlay', 'editor', 'preview', 'history', 'settings', 'welcome']`).

- [ ] **Step 3: Follow-ups**

Create `docs/superpowers/followups/1c-ui-followups.md`:
```markdown
# SnapJaw 1c (UI windows): follow-ups

## For phase 2
- OCR: implement `ocr_status` / `ocr_recognize` in `app/src/ocr.rs`; the editor's OCR panel switches on by itself when `available` is true. It passes the crop (or `null` for the whole image) as the area.
- Pin window: set `AfterCaptureHandlers.pin` (`app/src/lib.rs`), enable the Pin buttons (editor toolbar, history cards), add `PinLast` to `registration::implemented`.
- Colour picker and ruler overlay modes; "Also pause media" (its Capture-tab checkbox stays disabled until then).
- Translations: add `ui/src/lib/i18n/*.<lang>.ts`, extend `SUPPORTED`, enable the Language select; move Rust-side texts (toasts, native dialogs, window titles, tray menu, error strings) into a table.

## Known limitations
- History thumbnails show the original capture; edited captures carry an "Edited" badge (copying one from History flattens it first).
- The copy-with-preview thumbnail always appears on the primary monitor.
- After any change the history list reloads its first page; items loaded with "Show more" have to be loaded again.
- Closing the settings window with unsaved changes discards them without asking.
- Folder names travel to the UI as UTF-8 (lossy): a folder whose name is not valid Unicode cannot be picked in Settings.
- Recording a shortcut that macOS reserves for a menu (for example ⌘Q) may trigger that menu instead.
```
Add the owner's results from Step 6 (timings, anything that failed) above `## Known limitations`.

In `docs/superpowers/followups/1b-app-shell-followups.md`, append:
```markdown
## Resolved in 1c (2026-11-26)
- Editor and preview registered in `AfterCaptureHandlers`; "Open editor" and "Copy + preview" no longer fall back to Instant.
- Settings window: hotkey rows from `hotkey_status`, live conflicts from `find_conflicts`, saving via `save_settings`.
- History location: "Move existing history" (copy, verify, remove) / "Start fresh here".
- Tray: "Open History…", "Open Last Capture", "Settings…"; `OpenHistory` and `OpenLast` hotkeys registered.
```

- [ ] **Step 4: Build and test**

```bash
pnpm check && pnpm test && pnpm build
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
pnpm tauri build --debug --no-bundle
```
Expected: clean; all Rust and vitest suites pass (the ACL test now covers six capability files); `dist/` has all six pages.

- [ ] **Step 5: Commit**

```bash
git add app ui vite.config.ts docs/superpowers/followups
git commit -m "feat(app): Replace the first-run dialogs with a welcome window

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 6: OWNER RUN — first run, release build, Windows spot check**

macOS, development build:
1. Quit SnapJaw, move `~/Library/Application Support/org.snapjaw.desktop/settings.json` aside, run `pnpm tauri dev`: the Welcome window appears (no native dialogs). It lists the permission states and the hotkeys as ⌥⇧1 … ⌥⇧H. Choose a folder, click Done: Settings → Output shows that folder. Quit and start again: no Welcome.
2. Repeat with the close button instead of Done: settings are written, folder stays "Ask every time", no Welcome on the next start. Restore your `settings.json`.

macOS, release bundle:
3. `pnpm tauri build --bundles app`, then `open target/release/bundle/macos/SnapJaw.app`. Screen Recording is requested for SnapJaw itself (not the terminal); grant it, reopen the app, and run one capture of each mode with the default "Open editor" action. Check Copy, Save, History and Settings once more in this build (CSP and ACL are enforced the same way, but this is the build users get).
4. Time **Alt+Shift+4** → editor → Copy on all three monitors and note it for the follow-ups.

Windows (125 % scaling), from a clone of this branch with `pnpm install` and `pnpm tauri dev`:
5. Editor: draw, Copy (paste into Paint), Save into a folder whose path contains spaces, "Open folder" selects the file in Explorer.
6. History opens with **Alt+Shift+H**; thumbnails load (`http://snapjaw.localhost/…`); Copy and Delete work.
7. Settings: the Hotkeys tab shows Ctrl/Alt/Shift names; "Show log file" opens Explorer; the Permissions tab says no permissions are needed.

Report pass/fail per item plus the timing from item 4.
