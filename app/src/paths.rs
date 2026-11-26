//! Where SnapJaw keeps its files.

use snapjaw_core::settings::HistorySettings;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub settings_file: PathBuf,
    /// Used while `HistorySettings.location` is `None`.
    pub default_history_root: PathBuf,
    pub log_dir: PathBuf,
}

impl AppPaths {
    /// From the OS folders Tauri resolves (`app_config_dir`, `app_data_dir`, `app_log_dir`).
    pub fn from_dirs(config_dir: &Path, data_dir: &Path, log_dir: &Path) -> Self {
        Self {
            settings_file: config_dir.join("settings.json"),
            default_history_root: data_dir.join("history"),
            log_dir: log_dir.to_path_buf(),
        }
    }

    /// The folder the user picked, or the private default.
    pub fn history_root(&self, history: &HistorySettings) -> PathBuf {
        history
            .location
            .clone()
            .unwrap_or_else(|| self.default_history_root.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_root_prefers_the_chosen_location() {
        let p = AppPaths::from_dirs(Path::new("/cfg"), Path::new("/data"), Path::new("/logs"));
        assert_eq!(p.settings_file, Path::new("/cfg/settings.json"));
        let mut h = HistorySettings::default();
        assert_eq!(p.history_root(&h), Path::new("/data/history"));
        h.location = Some(PathBuf::from("/picked"));
        assert_eq!(p.history_root(&h), Path::new("/picked"));
    }
}
