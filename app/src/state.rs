//! Shared app state, managed by Tauri.

use crate::dispatch::Capabilities;
use crate::paths::AppPaths;
use crate::registration::HotkeyStatus;
use crate::session::Session;
use image::RgbaImage;
use snapjaw_core::geometry::Rect;
use snapjaw_core::history::HistoryStore;
use snapjaw_core::hotkeys::{AfterCapture, HotkeyAction};
use snapjaw_core::settings::{Settings, SettingsStore};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::AppHandle;

/// What an after-capture window receives (plan 1c: editor, preview; phase 2: pin).
pub struct Delivered {
    pub image: Arc<RgbaImage>,
    pub history_id: Option<i64>,
    /// The history entry is written after the handler returns; the handler's doc
    /// starts with `history_pending` and `flow` settles it (`Docs::settle_history`).
    pub history_pending: bool,
    pub file_stem: String,
    /// Desktop rectangle of a single area or window (pins open there).
    pub source: Option<Rect>,
    /// Output pixels per desktop unit.
    pub scale: f64,
}

/// Opens the window for a capture; returns the id of the doc it created.
pub type CaptureHandler = Box<dyn Fn(&AppHandle, &Delivered) -> Option<u64> + Send + Sync>;

/// Windows that take over after a capture. Each one left `None` falls back to the
/// Instant route (`dispatch::route`). Plan 1c sets `editor` and `preview`.
#[derive(Default)]
pub struct AfterCaptureHandlers {
    pub editor: Option<CaptureHandler>,
    pub preview: Option<CaptureHandler>,
    pub pin: Option<CaptureHandler>,
}

impl AfterCaptureHandlers {
    pub fn capabilities(&self) -> Capabilities {
        Capabilities {
            editor: self.editor.is_some(),
            preview: self.preview.is_some(),
            pin: self.pin.is_some(),
        }
    }

    pub fn get(&self, route: AfterCapture) -> Option<&CaptureHandler> {
        match route {
            AfterCapture::OpenEditor => self.editor.as_ref(),
            AfterCapture::CopyWithPreview => self.preview.as_ref(),
            AfterCapture::Pin => self.pin.as_ref(),
            AfterCapture::Instant => None,
        }
    }
}

pub struct AppState {
    pub paths: AppPaths,
    pub store: SettingsStore,
    pub settings: Mutex<Settings>,
    /// `None` when history is disabled or could not be opened.
    pub history: Mutex<Option<HistoryStore>>,
    /// The capture whose overlay is open, if any.
    pub session: Mutex<Option<Session>>,
    /// Set from trigger until the capture is delivered or cancelled.
    pub busy: AtomicBool,
    /// The editor doc that "Add capture" is capturing for: the running capture
    /// goes into it instead of the after-capture route.
    pub insert_into: Mutex<Option<u64>>,
    pub next_session: AtomicU64,
    /// `{n}` in file names: captures since launch.
    pub capture_count: AtomicU32,
    /// Registered shortcut id → action.
    pub shortcuts: Mutex<HashMap<u32, HotkeyAction>>,
    pub hotkey_status: Mutex<BTreeMap<HotkeyAction, HotkeyStatus>>,
    pub handlers: AfterCaptureHandlers,
}

impl AppState {
    pub fn new(
        paths: AppPaths,
        store: SettingsStore,
        settings: Settings,
        history: Option<HistoryStore>,
    ) -> Self {
        Self {
            paths,
            store,
            settings: Mutex::new(settings),
            history: Mutex::new(history),
            session: Mutex::new(None),
            busy: AtomicBool::new(false),
            insert_into: Mutex::new(None),
            next_session: AtomicU64::new(1),
            capture_count: AtomicU32::new(0),
            shortcuts: Mutex::new(HashMap::new()),
            hotkey_status: Mutex::new(BTreeMap::new()),
            handlers: AfterCaptureHandlers::default(),
        }
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }
}

/// Lock, recovering from a poisoned mutex (a panicked capture thread must not
/// disable the app).
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
