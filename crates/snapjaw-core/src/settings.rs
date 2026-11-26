use crate::color::ColorFormat;
use crate::compose::{GapFill, MultiLayout, OutputResolution};
use crate::error::Result;
use crate::filename::DEFAULT_PATTERN;
use crate::hotkeys::{
    ALLOWED_DELAYS, Accelerator, AfterCapture, HotkeyAction, HotkeyBinding, default_bindings,
};
use crate::output::{EncodeOptions, ImageFormat};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const SETTINGS_VERSION: u32 = 1;
/// Largest gap between stacked multi-capture areas, in pixels.
pub const MAX_STACK_PADDING: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    pub launch_at_login: bool,
    pub show_tray_icon: bool,
    pub theme: Theme,
    pub language: String,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            launch_at_login: false,
            show_tray_icon: true,
            theme: Theme::System,
            language: "en".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureSettings {
    pub freeze: bool,
    pub pause_media: bool,
    pub multi_capture: bool,
    pub gap_fill: GapFill,
    pub multi_layout: MultiLayout,
    pub stack_padding: u32,
    pub show_cursor: bool,
    pub magnifier_zoom: u8,
    /// Active-screen mode waits for a click before capturing.
    pub screen_confirm: bool,
    /// What a colour-picker click copies (Shift+click copies the other format).
    pub color_format: ColorFormat,
}

impl Default for CaptureSettings {
    fn default() -> Self {
        Self {
            freeze: true,
            pause_media: false,
            multi_capture: false,
            gap_fill: GapFill::Black,
            multi_layout: MultiLayout::KeepPositions,
            stack_padding: 8,
            show_cursor: false,
            magnifier_zoom: 8,
            screen_confirm: false,
            color_format: ColorFormat::Hex,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputSettings {
    pub default_action: AfterCapture,
    pub copy_to_clipboard: bool,
    pub save_to_file: bool,
    /// `None` = not chosen yet; the app asks for a folder on every file save until one is chosen.
    pub save_folder: Option<PathBuf>,
    pub filename_pattern: String,
    pub format: ImageFormat,
    /// PNG compression level 1 (fastest) ..= 9 (smallest).
    pub png_level: u8,
    pub jpeg_quality: u8,
    pub resolution: OutputResolution,
}

impl OutputSettings {
    pub fn encode_options(&self) -> EncodeOptions {
        EncodeOptions {
            format: self.format,
            png_level: self.png_level,
            jpeg_quality: self.jpeg_quality,
        }
    }
}

impl Default for OutputSettings {
    fn default() -> Self {
        Self {
            default_action: AfterCapture::OpenEditor,
            copy_to_clipboard: true,
            save_to_file: true,
            save_folder: None,
            filename_pattern: DEFAULT_PATTERN.into(),
            format: ImageFormat::Png,
            png_level: 6,
            jpeg_quality: 85,
            resolution: OutputResolution::Native,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistorySettings {
    pub enabled: bool,
    /// History root folder. `None` = the private app-data folder.
    pub location: Option<PathBuf>,
    pub max_age_days: Option<u32>,
    pub max_size_mb: Option<u64>,
}

impl Default for HistorySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            location: None,
            max_age_days: Some(30),
            max_size_mb: Some(2048),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub general: GeneralSettings,
    pub capture: CaptureSettings,
    pub hotkeys: Vec<HotkeyBinding>,
    pub output: OutputSettings,
    pub history: HistorySettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            general: GeneralSettings::default(),
            capture: CaptureSettings::default(),
            hotkeys: default_bindings(),
            output: OutputSettings::default(),
            history: HistorySettings::default(),
        }
    }
}

impl Settings {
    pub fn binding(&self, action: HotkeyAction) -> Option<&HotkeyBinding> {
        self.hotkeys.iter().find(|b| b.action == action)
    }

    /// Scrolling capture always needs the live screen, so it never freezes; the
    /// tools (OCR, colour picker, ruler) always work on a frozen screen.
    pub fn effective_freeze(&self, action: HotkeyAction) -> bool {
        if action == HotkeyAction::ScrollingCapture {
            return false;
        }
        if action.is_tool() {
            return true;
        }
        self.binding(action)
            .and_then(|b| b.freeze)
            .unwrap_or(self.capture.freeze)
    }

    pub fn effective_after_capture(&self, action: HotkeyAction) -> AfterCapture {
        self.binding(action)
            .and_then(|b| b.after_capture)
            .unwrap_or(self.output.default_action)
    }

    /// Repair values from a loaded file: one binding per action (first wins),
    /// missing actions get defaults, invalid delays reset to 0, unparsable
    /// accelerators unbound, numeric ranges clamped, a blank filename pattern
    /// reset to the default, version bumped.
    pub fn normalize(&mut self) {
        let mut seen = HashSet::new();
        self.hotkeys.retain(|b| seen.insert(b.action));
        for d in default_bindings() {
            if !seen.contains(&d.action) {
                self.hotkeys.push(d);
            }
        }
        self.hotkeys.sort_by_key(|b| b.action);
        for b in &mut self.hotkeys {
            if !ALLOWED_DELAYS.contains(&b.delay_secs) {
                b.delay_secs = 0;
            }
            if b.accelerator
                .as_deref()
                .is_some_and(|a| Accelerator::parse(a).is_err())
            {
                // Never log the accelerator text itself; the action name is enough.
                tracing::warn!(action = ?b.action, "invalid hotkey in settings; unbound");
                b.accelerator = None;
            }
        }
        self.capture.stack_padding = self.capture.stack_padding.min(MAX_STACK_PADDING);
        if self.output.filename_pattern.trim().is_empty() {
            self.output.filename_pattern = DEFAULT_PATTERN.into();
        }
        self.output.png_level = self.output.png_level.clamp(1, 9);
        self.output.jpeg_quality = self.output.jpeg_quality.clamp(1, 100);
        self.capture.magnifier_zoom = self.capture.magnifier_zoom.clamp(2, 32);
        self.version = SETTINGS_VERSION;
    }
}

#[derive(Debug)]
pub struct Loaded {
    pub settings: Settings,
    /// The file was unreadable (not UTF-8 or not valid settings JSON); it was moved to `backup_path()`.
    pub recovered_from_corrupt: bool,
    /// The file was written by a newer app version (`Some(file_version)`). It was copied to
    /// `<path>.v<N>.bak` and the known fields were loaded.
    pub newer_version: Option<u32>,
}

/// Reads and atomically writes `settings.json`.
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn backup_path(&self) -> PathBuf {
        with_suffix(&self.path, ".bak")
    }

    /// Missing file: defaults. Newer-version file: copied to `<path>.v<N>.bak`, known fields
    /// loaded. Older version: migrated. Any unreadable or invalid file (bad UTF-8, bad JSON, or
    /// a single invalid value such as a wrong type or unknown enum variant) resets the WHOLE file
    /// to defaults; the original is kept as `backup_path()` and `recovered_from_corrupt` is set.
    pub fn load(&self) -> Result<Loaded> {
        let bytes = match fs::read(&self.path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Loaded {
                    settings: Settings::default(),
                    recovered_from_corrupt: false,
                    newer_version: None,
                });
            }
            Err(e) => return Err(e.into()),
        };
        match serde_json::from_slice::<Settings>(&bytes) {
            Ok(mut settings) => {
                let file_version = settings.version;
                let mut newer_version = None;
                if file_version > SETTINGS_VERSION {
                    let copy = with_suffix(&self.path, &format!(".v{file_version}.bak"));
                    if let Err(e) = fs::copy(&self.path, copy) {
                        // Not fatal: the original stays in place until the next save.
                        tracing::warn!(kind = ?e.kind(), "could not keep a copy of the newer settings file");
                    }
                    tracing::warn!(file_version, "settings file was written by a newer version");
                    newer_version = Some(file_version);
                } else if file_version < SETTINGS_VERSION {
                    migrate(&mut settings, file_version);
                }
                settings.normalize();
                Ok(Loaded {
                    settings,
                    recovered_from_corrupt: false,
                    newer_version,
                })
            }
            Err(err) => {
                // Never log `%err`: its text can echo file content.
                tracing::warn!(
                    line = err.line(),
                    column = err.column(),
                    category = %format!("{:?}", err.classify()),
                    "settings file is corrupt; backing it up and using defaults"
                );
                if let Err(e) = rename_with_retry(&self.path, &self.backup_path()) {
                    // Not fatal: defaults still load; the next save replaces the file.
                    tracing::warn!(kind = ?e.kind(), "could not back up the corrupt settings file");
                }
                Ok(Loaded {
                    settings: Settings::default(),
                    recovered_from_corrupt: true,
                    newer_version: None,
                })
            }
        }
    }

    /// Write to a temp file, flush it to disk, then rename over the real one, so a
    /// crash or power loss leaves either the old or the new file, never a torn one.
    pub fn save(&self, settings: &Settings) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = with_suffix(&self.path, ".tmp");
        {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(&serde_json::to_vec_pretty(settings)?)?;
            file.sync_all()?;
        }
        rename_with_retry(&tmp, &self.path)?;
        sync_parent_dir(&self.path);
        Ok(())
    }
}

/// Windows refuses a rename while another process (antivirus, search indexer) has
/// the file open. Retry briefly on those errors only.
fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut attempt = 0;
    loop {
        match fs::rename(from, to) {
            Err(e) if attempt < 5 && is_transient_lock(&e) => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

/// ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32), ERROR_LOCK_VIOLATION (33).
fn is_transient_lock(e: &std::io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

/// Makes the rename itself durable. Best effort: some file systems refuse it.
#[cfg(unix)]
fn sync_parent_dir(path: &Path) {
    if let Some(Ok(dir)) = path.parent().map(fs::File::open) {
        let _ = dir.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_parent_dir(_path: &Path) {}

/// Upgrades a settings document written by an older version (`from < SETTINGS_VERSION`).
/// Currently a no-op: version 1 is the first version. Future versions add steps such as
/// `if from < 2 { ... }`, each converting the fields that changed.
fn migrate(_settings: &mut Settings, _from: u32) {}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn store() -> (tempfile::TempDir, SettingsStore) {
        let dir = tempfile::tempdir().unwrap();
        let s = SettingsStore::new(dir.path().join("cfg").join("settings.json"));
        (dir, s)
    }

    #[test]
    fn defaults_match_spec() {
        let s = Settings::default();
        assert_eq!(s.version, SETTINGS_VERSION);
        assert!(s.capture.freeze);
        assert!(!s.capture.pause_media);
        assert!(!s.capture.multi_capture);
        assert_eq!(s.capture.gap_fill, GapFill::Black);
        assert_eq!(s.capture.multi_layout, MultiLayout::KeepPositions);
        assert_eq!(s.capture.stack_padding, 8);
        assert_eq!(s.output.filename_pattern, "{app}_{stamp}_{rand}");
        assert_eq!(s.output.jpeg_quality, 85);
        assert_eq!(s.output.png_level, 6);
        assert_eq!(s.output.resolution, OutputResolution::Native);
        assert_eq!(s.output.encode_options(), EncodeOptions::default());
        assert_eq!(s.history.max_age_days, Some(30));
        assert_eq!(s.history.max_size_mb, Some(2048));
        assert_eq!(s.history.location, None);
        assert_eq!(s.hotkeys.len(), HotkeyAction::ALL.len());
    }

    #[test]
    fn history_location_round_trips() {
        let (_d, st) = store();
        let mut s = Settings::default();
        s.history.location = Some(PathBuf::from("/data/shots"));
        st.save(&s).unwrap();
        assert_eq!(
            st.load().unwrap().settings.history.location,
            Some(PathBuf::from("/data/shots"))
        );
    }

    #[test]
    fn normalize_unbinds_invalid_accelerators_and_fixes_pattern_and_padding() {
        let mut s = Settings::default();
        s.hotkeys[0].accelerator = Some("Ctrl+Nope".into());
        s.capture.stack_padding = 100_000;
        s.output.filename_pattern = "   ".into();
        s.normalize();
        assert_eq!(s.hotkeys[0].accelerator, None);
        assert_eq!(s.capture.stack_padding, MAX_STACK_PADDING);
        assert_eq!(s.output.filename_pattern, DEFAULT_PATTERN);
        assert_eq!(
            s.binding(HotkeyAction::CaptureWindow)
                .unwrap()
                .accelerator
                .as_deref(),
            Some("Alt+Shift+2")
        );
    }

    #[test]
    fn failed_corrupt_backup_still_loads_defaults() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        fs::write(st.path(), "{ not json").unwrap();
        // A non-empty directory where the backup should go makes the rename fail.
        fs::create_dir_all(st.backup_path().join("blocker")).unwrap();
        let loaded = st.load().unwrap();
        assert!(loaded.recovered_from_corrupt);
        assert_eq!(loaded.settings, Settings::default());
    }

    #[test]
    fn failed_newer_version_copy_still_loads() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        fs::write(st.path(), r#"{"version":2}"#).unwrap();
        fs::create_dir_all(with_suffix(st.path(), ".v2.bak").join("blocker")).unwrap();
        let loaded = st.load().unwrap();
        assert_eq!(loaded.newer_version, Some(2));
    }

    #[test]
    fn missing_file_gives_defaults() {
        let (_d, st) = store();
        let loaded = st.load().unwrap();
        assert_eq!(loaded.settings, Settings::default());
        assert!(!loaded.recovered_from_corrupt);
    }

    #[test]
    fn save_then_load_round_trips() {
        let (_d, st) = store();
        let mut s = Settings::default();
        s.capture.freeze = false;
        s.output.format = ImageFormat::Jpeg;
        s.hotkeys[0].delay_secs = 5;
        st.save(&s).unwrap();
        assert_eq!(st.load().unwrap().settings, s);
        assert!(!st.path().with_extension("json.tmp").exists());
    }

    #[test]
    fn corrupt_file_is_backed_up_and_defaults_used() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        fs::write(st.path(), "{ not json").unwrap();
        let loaded = st.load().unwrap();
        assert!(loaded.recovered_from_corrupt);
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(fs::read_to_string(st.backup_path()).unwrap(), "{ not json");
        assert!(!st.path().exists());
    }

    #[test]
    fn non_utf8_file_is_recovered_as_corrupt() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        let bytes: [u8; 4] = [0xff, 0xfe, 0x00, b'{'];
        fs::write(st.path(), bytes).unwrap();
        let loaded = st.load().unwrap();
        assert!(loaded.recovered_from_corrupt);
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(fs::read(st.backup_path()).unwrap(), bytes);
        assert!(!st.path().exists());
    }

    #[test]
    fn newer_version_is_copied_and_known_fields_load() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        let original = r#"{"version":2,"capture":{"freeze":false}}"#;
        fs::write(st.path(), original).unwrap();
        let loaded = st.load().unwrap();
        assert_eq!(loaded.newer_version, Some(2));
        assert!(!loaded.recovered_from_corrupt);
        assert!(!loaded.settings.capture.freeze);
        assert_eq!(loaded.settings.version, SETTINGS_VERSION);
        let copy = with_suffix(st.path(), ".v2.bak");
        assert_eq!(fs::read_to_string(&copy).unwrap(), original);
        assert!(st.path().exists());
    }

    #[test]
    fn older_version_loads_without_newer_flag() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        fs::write(st.path(), r#"{"version":0}"#).unwrap();
        let loaded = st.load().unwrap();
        assert_eq!(loaded.settings.version, SETTINGS_VERSION);
        assert_eq!(loaded.newer_version, None);
        assert!(!loaded.recovered_from_corrupt);
    }

    #[test]
    fn invalid_enum_value_resets_whole_file_and_keeps_backup() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        let original = r#"{"general":{"theme":"purple"}}"#;
        fs::write(st.path(), original).unwrap();
        let loaded = st.load().unwrap();
        assert!(loaded.recovered_from_corrupt);
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(fs::read_to_string(st.backup_path()).unwrap(), original);
    }

    #[test]
    fn old_output_section_gets_new_defaults() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        fs::write(
            st.path(),
            r#"{"output":{"format":"jpeg","jpeg_quality":70}}"#,
        )
        .unwrap();
        let s = st.load().unwrap().settings;
        assert_eq!(s.output.format, ImageFormat::Jpeg);
        assert_eq!(s.output.jpeg_quality, 70);
        assert_eq!(s.output.png_level, 6);
        assert_eq!(s.output.resolution, OutputResolution::Native);
    }

    #[test]
    fn partial_file_fills_defaults_and_all_hotkeys() {
        let (_d, st) = store();
        fs::create_dir_all(st.path().parent().unwrap()).unwrap();
        fs::write(st.path(), r#"{"capture":{"freeze":false},"hotkeys":[{"action":"ocr","accelerator":"Alt+Shift+O"}]}"#)
            .unwrap();
        let s = st.load().unwrap().settings;
        assert!(!s.capture.freeze);
        assert_eq!(s.capture.stack_padding, 8);
        assert_eq!(s.hotkeys.len(), HotkeyAction::ALL.len());
        assert_eq!(
            s.binding(HotkeyAction::Ocr).unwrap().accelerator.as_deref(),
            Some("Alt+Shift+O")
        );
        assert_eq!(
            s.binding(HotkeyAction::CaptureRegion)
                .unwrap()
                .accelerator
                .as_deref(),
            Some("Alt+Shift+1")
        );
        assert_eq!(s.version, SETTINGS_VERSION);
    }

    #[test]
    fn normalize_dedups_and_repairs_values() {
        let mut s = Settings::default();
        let mut dup = HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("Alt+Shift+9"));
        dup.delay_secs = 7;
        s.hotkeys.push(dup);
        s.hotkeys[1].delay_secs = 7;
        s.output.jpeg_quality = 0;
        s.output.png_level = 99;
        s.capture.magnifier_zoom = 200;
        s.normalize();
        assert_eq!(s.hotkeys.len(), HotkeyAction::ALL.len());
        assert_eq!(
            s.binding(HotkeyAction::CaptureRegion)
                .unwrap()
                .accelerator
                .as_deref(),
            Some("Alt+Shift+1")
        );
        assert_eq!(s.hotkeys[1].delay_secs, 0);
        assert_eq!(s.output.jpeg_quality, 1);
        assert_eq!(s.output.png_level, 9);
        s.output.png_level = 0;
        s.normalize();
        assert_eq!(s.output.png_level, 1);
        assert_eq!(s.capture.magnifier_zoom, 32);
    }

    #[test]
    fn effective_freeze_and_after_capture() {
        let mut s = Settings::default();
        assert!(s.effective_freeze(HotkeyAction::CaptureRegion));
        assert!(!s.effective_freeze(HotkeyAction::ScrollingCapture));
        s.hotkeys[0].freeze = Some(false);
        assert!(!s.effective_freeze(HotkeyAction::CaptureRegion));
        s.capture.freeze = false;
        assert!(!s.effective_freeze(HotkeyAction::CaptureWindow));
        assert_eq!(
            s.effective_after_capture(HotkeyAction::CaptureWindow),
            AfterCapture::OpenEditor
        );
        s.hotkeys[1].after_capture = Some(AfterCapture::Instant);
        assert_eq!(
            s.effective_after_capture(HotkeyAction::CaptureWindow),
            AfterCapture::Instant
        );
    }

    #[test]
    fn tools_always_freeze() {
        let mut s = Settings::default();
        s.capture.freeze = false;
        for b in &mut s.hotkeys {
            b.freeze = Some(false);
        }
        for tool in [
            HotkeyAction::Ocr,
            HotkeyAction::ColorPicker,
            HotkeyAction::Ruler,
        ] {
            assert!(s.effective_freeze(tool), "{tool:?}");
        }
        assert!(!s.effective_freeze(HotkeyAction::CaptureRegion));
    }

    #[test]
    fn color_format_defaults_to_hex_and_old_files_load() {
        assert_eq!(
            Settings::default().capture.color_format,
            crate::color::ColorFormat::Hex
        );
        let c: CaptureSettings = serde_json::from_str(r#"{"freeze":false}"#).unwrap();
        assert_eq!(c.color_format, crate::color::ColorFormat::Hex);
        let c: CaptureSettings = serde_json::from_str(r#"{"color_format":"rgb"}"#).unwrap();
        assert_eq!(c.color_format, crate::color::ColorFormat::Rgb);
    }
}
