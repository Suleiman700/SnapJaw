use crate::mode::CaptureMode;
use chrono::NaiveDateTime;
use std::path::{Path, PathBuf};

pub const DEFAULT_PATTERN: &str = "SnapJaw {date} {time}";
const FALLBACK: &str = "SnapJaw";
const ILLEGAL: &str = "/\\:*?\"<>|";

/// Expand `{date}`, `{time}`, `{mode}` and `{n}`, then make the result a safe
/// filename stem on every OS.
pub fn expand_pattern(pattern: &str, at: NaiveDateTime, mode: CaptureMode, n: u32) -> String {
    let raw = pattern
        .replace("{date}", &at.format("%Y-%m-%d").to_string())
        .replace("{time}", &at.format("%H.%M.%S").to_string())
        .replace("{mode}", mode.as_str())
        .replace("{n}", &n.to_string());
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || ILLEGAL.contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        FALLBACK.to_string()
    } else {
        trimmed.to_string()
    }
}

/// `dir/stem.ext`, or `dir/stem (N).ext` with the first free N ≥ 2.
pub fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2u32..)
        .map(|i| dir.join(format!("{stem} ({i}).{ext}")))
        .find(|p| !p.exists())
        .expect("unbounded range always finds a free name")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, 26)
            .unwrap()
            .and_hms_opt(14, 5, 9)
            .unwrap()
    }

    #[test]
    fn default_pattern() {
        assert_eq!(
            expand_pattern(DEFAULT_PATTERN, at(), CaptureMode::Region, 1),
            "SnapJaw 2026-11-26 14.05.09"
        );
    }

    #[test]
    fn mode_and_counter_tokens() {
        assert_eq!(
            expand_pattern("{mode}-{n}", at(), CaptureMode::AllScreens, 7),
            "all_screens-7"
        );
    }

    #[test]
    fn illegal_characters_are_replaced() {
        assert_eq!(
            expand_pattern("a/b:c*d?\"e<f>g|h\\i", at(), CaptureMode::Region, 1),
            "a-b-c-d--e-f-g-h-i"
        );
    }

    #[test]
    fn blank_result_falls_back() {
        assert_eq!(
            expand_pattern("  .. ", at(), CaptureMode::Region, 1),
            "SnapJaw"
        );
        assert_eq!(
            expand_pattern("shot. ", at(), CaptureMode::Region, 1),
            "shot"
        );
    }

    #[test]
    fn unique_path_adds_counter() {
        let dir = tempfile::tempdir().unwrap();
        let first = unique_path(dir.path(), "shot", "png");
        assert_eq!(first, dir.path().join("shot.png"));
        std::fs::write(&first, b"x").unwrap();
        assert_eq!(
            unique_path(dir.path(), "shot", "png"),
            dir.path().join("shot (2).png")
        );
    }
}
