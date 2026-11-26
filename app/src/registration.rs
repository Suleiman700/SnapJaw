//! Which hotkeys the shell registers, and how each one fared.

use crate::history_view::HISTORY_WINDOW_READY;
use serde::Serialize;
use snapjaw_core::hotkeys::{Accelerator, ConflictKind, HotkeyAction, Platform, find_conflicts};
use snapjaw_core::settings::Settings;
use std::collections::BTreeMap;

/// Actions this build can run. Phase 3 (scrolling) adds its own here.
pub fn implemented(action: HotkeyAction) -> bool {
    match action {
        HotkeyAction::CaptureRegion
        | HotkeyAction::CaptureWindow
        | HotkeyAction::CaptureScreen
        | HotkeyAction::CaptureAllScreens
        | HotkeyAction::ScrollingCapture
        | HotkeyAction::Ocr
        | HotkeyAction::ColorPicker
        | HotkeyAction::Ruler
        | HotkeyAction::PinLast
        | HotkeyAction::OpenLast => true,
        // Until the History window exists the hotkey reports "Coming in a later version".
        HotkeyAction::OpenHistory => HISTORY_WINDOW_READY,
    }
}

/// Per-action result shown by the settings UI (plan 1c).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum HotkeyStatus {
    Registered,
    Unbound,
    /// The action exists in settings but this build cannot run it yet.
    NotAvailable,
    /// Another SnapJaw action uses the same shortcut and was registered first.
    Conflict {
        with: HotkeyAction,
    },
    /// The OS refused the shortcut, usually because another app owns it.
    InUse,
}

/// Bindings to register (canonical accelerator text) plus the statuses already
/// known without touching the OS. Of two actions on one key, the first wins.
pub fn plan(
    settings: &Settings,
    platform: Platform,
) -> (
    Vec<(HotkeyAction, String)>,
    BTreeMap<HotkeyAction, HotkeyStatus>,
) {
    let mut status = BTreeMap::new();
    let mut losers = BTreeMap::new();
    for c in find_conflicts(&settings.hotkeys, platform) {
        if c.kind == ConflictKind::SameKey {
            losers.entry(c.second).or_insert(c.first);
        }
    }
    let mut register = Vec::new();
    for b in &settings.hotkeys {
        let Some(raw) = b.accelerator.as_deref() else {
            status.insert(b.action, HotkeyStatus::Unbound);
            continue;
        };
        if !implemented(b.action) {
            status.insert(b.action, HotkeyStatus::NotAvailable);
            continue;
        }
        if let Some(first) = losers.get(&b.action) {
            status.insert(b.action, HotkeyStatus::Conflict { with: *first });
            continue;
        }
        match Accelerator::parse(raw) {
            Ok(acc) => register.push((b.action, acc.to_canonical())),
            // `normalize` already unbinds invalid text; treat leftovers as unbound.
            Err(_) => {
                status.insert(b.action, HotkeyStatus::Unbound);
            }
        }
    }
    (register, status)
}
#[cfg(test)]
mod tests {
    use super::*;
    use snapjaw_core::hotkeys::HotkeyBinding;

    #[test]
    fn defaults_register_the_capture_modes_and_history() {
        let (reg, status) = plan(&Settings::default(), Platform::Other);
        let mut expected = vec![
            (HotkeyAction::CaptureRegion, "Alt+Shift+1".to_string()),
            (HotkeyAction::CaptureWindow, "Alt+Shift+2".to_string()),
            (HotkeyAction::CaptureScreen, "Alt+Shift+3".to_string()),
            (HotkeyAction::CaptureAllScreens, "Alt+Shift+4".to_string()),
        ];
        if HISTORY_WINDOW_READY {
            expected.push((HotkeyAction::OpenHistory, "Alt+Shift+H".to_string()));
        } else {
            assert_eq!(
                status[&HotkeyAction::OpenHistory],
                HotkeyStatus::NotAvailable
            );
        }
        assert_eq!(reg, expected);
        assert_eq!(status[&HotkeyAction::Ocr], HotkeyStatus::Unbound);
    }

    #[test]
    fn tools_register_when_bound() {
        let s = Settings {
            hotkeys: vec![
                HotkeyBinding::new(HotkeyAction::Ocr, Some("Alt+Shift+O")),
                HotkeyBinding::new(HotkeyAction::ColorPicker, Some("Alt+Shift+C")),
                HotkeyBinding::new(HotkeyAction::Ruler, Some("Alt+Shift+R")),
            ],
            ..Settings::default()
        };
        let (reg, status) = plan(&s, Platform::Other);
        assert_eq!(reg.len(), 3);
        assert!(status.is_empty());
    }

    #[test]
    fn pin_last_registers_when_bound() {
        let s = Settings {
            hotkeys: vec![HotkeyBinding::new(
                HotkeyAction::PinLast,
                Some("Alt+Shift+P"),
            )],
            ..Settings::default()
        };
        let (reg, _) = plan(&s, Platform::Other);
        assert_eq!(
            reg,
            vec![(HotkeyAction::PinLast, "Alt+Shift+P".to_string())]
        );
    }

    #[test]
    fn second_action_on_the_same_key_is_a_conflict() {
        let s = Settings {
            hotkeys: vec![
                HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("Alt+Shift+1")),
                HotkeyBinding::new(HotkeyAction::CaptureWindow, Some("shift+alt+1")),
            ],
            ..Settings::default()
        };
        let (reg, status) = plan(&s, Platform::Other);
        assert_eq!(reg.len(), 1);
        assert_eq!(
            status[&HotkeyAction::CaptureWindow],
            HotkeyStatus::Conflict {
                with: HotkeyAction::CaptureRegion
            }
        );
    }

    #[test]
    fn status_serializes_for_the_ui() {
        let json = serde_json::to_string(&HotkeyStatus::Conflict {
            with: HotkeyAction::CaptureRegion,
        })
        .unwrap();
        assert_eq!(json, r#"{"status":"conflict","with":"capture_region"}"#);
    }

    #[test]
    fn scrolling_capture_registers_when_bound() {
        assert!(implemented(HotkeyAction::ScrollingCapture));
        let s = Settings {
            hotkeys: vec![HotkeyBinding::new(
                HotkeyAction::ScrollingCapture,
                Some("Alt+Shift+5"),
            )],
            ..Settings::default()
        };
        let (reg, status) = plan(&s, Platform::Other);
        assert_eq!(
            reg,
            vec![(HotkeyAction::ScrollingCapture, "Alt+Shift+5".to_string())]
        );
        assert!(!status.contains_key(&HotkeyAction::ScrollingCapture));
    }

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
        assert_eq!(
            reg,
            vec![(HotkeyAction::OpenLast, "Alt+Shift+L".to_string())]
        );
    }
}
