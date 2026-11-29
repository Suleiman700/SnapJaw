use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyAction {
    CaptureRegion,
    CaptureWindow,
    CaptureScreen,
    CaptureAllScreens,
    ScrollingCapture,
    Ocr,
    ColorPicker,
    Ruler,
    PinLast,
    OpenLast,
    OpenHistory,
}

impl HotkeyAction {
    pub const ALL: [HotkeyAction; 11] = [
        HotkeyAction::CaptureRegion,
        HotkeyAction::CaptureWindow,
        HotkeyAction::CaptureScreen,
        HotkeyAction::CaptureAllScreens,
        HotkeyAction::ScrollingCapture,
        HotkeyAction::Ocr,
        HotkeyAction::ColorPicker,
        HotkeyAction::Ruler,
        HotkeyAction::PinLast,
        HotkeyAction::OpenLast,
        HotkeyAction::OpenHistory,
    ];

    /// Actions that open the capture overlay and honour the delay. Capture modes
    /// also honour freeze and after-capture; tools (`is_tool`) always freeze and
    /// have no after-capture step.
    pub fn is_capture(self) -> bool {
        !matches!(
            self,
            HotkeyAction::PinLast | HotkeyAction::OpenLast | HotkeyAction::OpenHistory
        )
    }

    /// OCR, colour picker and ruler: a frozen overlay with that tool (spec §2).
    pub fn is_tool(self) -> bool {
        matches!(
            self,
            HotkeyAction::Ocr | HotkeyAction::ColorPicker | HotkeyAction::Ruler
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterCapture {
    #[default]
    OpenEditor,
    Instant,
    CopyWithPreview,
    Pin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub action: HotkeyAction,
    #[serde(default)]
    pub accelerator: Option<String>,
    #[serde(default)]
    pub delay_secs: u8,
    /// `None` = use the global freeze setting.
    #[serde(default)]
    pub freeze: Option<bool>,
    /// `None` = use the global default action.
    #[serde(default)]
    pub after_capture: Option<AfterCapture>,
}

impl HotkeyBinding {
    pub fn new(action: HotkeyAction, accelerator: Option<&str>) -> Self {
        Self {
            action,
            accelerator: accelerator.map(str::to_string),
            delay_secs: 0,
            freeze: None,
            after_capture: None,
        }
    }
}

pub const ALLOWED_DELAYS: [u8; 4] = [0, 3, 5, 10];

pub fn default_bindings() -> Vec<HotkeyBinding> {
    HotkeyAction::ALL
        .iter()
        .map(|&action| {
            let key = match action {
                HotkeyAction::CaptureRegion => Some("Alt+Shift+1"),
                HotkeyAction::CaptureWindow => Some("Alt+Shift+2"),
                HotkeyAction::CaptureScreen => Some("Alt+Shift+3"),
                HotkeyAction::CaptureAllScreens => Some("Alt+Shift+4"),
                HotkeyAction::OpenHistory => Some("Alt+Shift+H"),
                _ => None,
            };
            HotkeyBinding::new(action, key)
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Modifier {
    CmdOrCtrl,
    Ctrl,
    Alt,
    Shift,
    Super,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Other,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Platform::MacOs
        } else {
            Platform::Other
        }
    }
}

const NAMED_KEYS: [&str; 20] = [
    "Space",
    "Enter",
    "Tab",
    "Escape",
    "Backspace",
    "Delete",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Up",
    "Down",
    "Left",
    "Right",
    "PrintScreen",
    "Minus",
    "Equal",
    "Comma",
    "Period",
    "Slash",
];

/// A parsed, normalised global shortcut.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Accelerator {
    pub modifiers: BTreeSet<Modifier>,
    pub key: String,
}

impl Accelerator {
    pub fn parse(input: &str) -> Result<Self> {
        let err = |why: &'static str| Error::InvalidAccelerator(input.to_string(), why);
        let tokens: Vec<&str> = input.split('+').map(str::trim).collect();
        if tokens.iter().all(|t| t.is_empty()) {
            return Err(err("empty"));
        }
        if tokens.iter().any(|t| t.is_empty()) {
            return Err(err("empty part"));
        }
        let mut modifiers = BTreeSet::new();
        let mut key = None;
        for token in tokens {
            if let Some(m) = parse_modifier(token) {
                if !modifiers.insert(m) {
                    return Err(err("repeated modifier"));
                }
                continue;
            }
            if key.is_some() {
                return Err(err("more than one key"));
            }
            key = Some(parse_key(token).ok_or_else(|| err("unknown key"))?);
        }
        let key = key.ok_or_else(|| err("missing key"))?;
        if modifiers.contains(&Modifier::CmdOrCtrl)
            && (modifiers.contains(&Modifier::Ctrl) || modifiers.contains(&Modifier::Super))
        {
            return Err(err("CmdOrCtrl already means Ctrl or Cmd"));
        }
        if modifiers.is_empty() && !is_function_key(&key) {
            return Err(err("needs a modifier"));
        }
        Ok(Self { modifiers, key })
    }

    /// Canonical form, e.g. `CmdOrCtrl+Shift+A` (accepted by Tauri's global-shortcut plugin).
    pub fn to_canonical(&self) -> String {
        let mut parts: Vec<&str> = self
            .modifiers
            .iter()
            .map(|m| match m {
                Modifier::CmdOrCtrl => "CmdOrCtrl",
                Modifier::Ctrl => "Ctrl",
                Modifier::Alt => "Alt",
                Modifier::Shift => "Shift",
                Modifier::Super => "Super",
            })
            .collect();
        parts.push(&self.key);
        parts.join("+")
    }

    /// Physical key combination on `platform` (CmdOrCtrl resolved).
    fn resolved(&self, platform: Platform) -> (BTreeSet<Modifier>, String) {
        let modifiers = self
            .modifiers
            .iter()
            .map(|&m| match (m, platform) {
                (Modifier::CmdOrCtrl, Platform::MacOs) => Modifier::Super,
                (Modifier::CmdOrCtrl, Platform::Other) => Modifier::Ctrl,
                (m, _) => m,
            })
            .collect();
        (modifiers, self.key.clone())
    }
}

fn parse_modifier(token: &str) -> Option<Modifier> {
    match token.to_ascii_lowercase().as_str() {
        "cmdorctrl" | "commandorcontrol" => Some(Modifier::CmdOrCtrl),
        "ctrl" | "control" => Some(Modifier::Ctrl),
        "alt" | "option" => Some(Modifier::Alt),
        "shift" => Some(Modifier::Shift),
        "super" | "cmd" | "command" | "meta" => Some(Modifier::Super),
        _ => None,
    }
}

fn parse_key(token: &str) -> Option<String> {
    let mut chars = token.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return c
            .is_ascii_alphanumeric()
            .then(|| c.to_ascii_uppercase().to_string());
    }
    let upper = token.to_ascii_uppercase();
    if is_function_key(&upper) {
        return Some(upper);
    }
    NAMED_KEYS
        .iter()
        .find(|k| k.eq_ignore_ascii_case(token))
        .map(|k| k.to_string())
}

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    /// Both bindings resolve to the same physical shortcut.
    SameKey,
    /// The same action is bound twice.
    DuplicateAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub first: HotkeyAction,
    pub second: HotkeyAction,
    pub kind: ConflictKind,
    /// Canonical shortcut for `SameKey`; the first binding's shortcut, if any,
    /// for `DuplicateAction`.
    pub accelerator: Option<String>,
}

/// Every pair of bindings that clash on `platform`: same physical shortcut, or the
/// same action listed twice. Unbound and unparsable bindings never clash on keys
/// (invalid ones are reported by the settings UI via `Accelerator::parse`).
pub fn find_conflicts(bindings: &[HotkeyBinding], platform: Platform) -> Vec<Conflict> {
    let parsed: Vec<(HotkeyAction, Option<Accelerator>)> = bindings
        .iter()
        .map(|b| {
            let acc = b
                .accelerator
                .as_deref()
                .and_then(|raw| Accelerator::parse(raw).ok());
            (b.action, acc)
        })
        .collect();
    let mut conflicts = Vec::new();
    for (i, (first, a)) in parsed.iter().enumerate() {
        for (second, b) in &parsed[i + 1..] {
            let same_key = match (a, b) {
                (Some(a), Some(b)) => a.resolved(platform) == b.resolved(platform),
                _ => false,
            };
            let kind = if same_key {
                ConflictKind::SameKey
            } else if first == second {
                ConflictKind::DuplicateAction
            } else {
                continue;
            };
            conflicts.push(Conflict {
                first: *first,
                second: *second,
                kind,
                accelerator: a.as_ref().map(Accelerator::to_canonical),
            });
        }
    }
    conflicts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why(input: &str) -> &'static str {
        match Accelerator::parse(input) {
            Err(Error::InvalidAccelerator(_, why)) => why,
            other => panic!("expected InvalidAccelerator for {input:?}, got {other:?}"),
        }
    }

    #[test]
    fn parse_is_case_and_order_insensitive() {
        let a = Accelerator::parse("cmdorctrl+shift+a").unwrap();
        assert_eq!(a.to_canonical(), "CmdOrCtrl+Shift+A");
        assert_eq!(
            Accelerator::parse("Shift+Alt+1").unwrap(),
            Accelerator::parse("Alt+Shift+1").unwrap()
        );
        assert_eq!(
            Accelerator::parse("ctrl+pageup").unwrap().to_canonical(),
            "Ctrl+PageUp"
        );
        assert_eq!(
            Accelerator::parse("Option+Command+K")
                .unwrap()
                .to_canonical(),
            "Alt+Super+K"
        );
    }

    /// Strings the settings recorder (`ui/src/settings/hotkeys.ts`) produces.
    #[test]
    fn recorder_output_round_trips() {
        for (recorded, canonical) in [
            ("Alt+Shift+5", "Alt+Shift+5"),
            ("Super+Shift+5", "Shift+Super+5"),
            ("Super+Ctrl+Alt+Shift+K", "Ctrl+Alt+Shift+Super+K"),
            ("Ctrl+Shift+Slash", "Ctrl+Shift+Slash"),
            ("Alt+Comma", "Alt+Comma"),
            ("Alt+Space", "Alt+Space"),
            ("Ctrl+Up", "Ctrl+Up"),
            ("F5", "F5"),
        ] {
            assert_eq!(
                Accelerator::parse(recorded).unwrap().to_canonical(),
                canonical
            );
        }
    }

    #[test]
    fn function_keys_may_stand_alone() {
        assert_eq!(Accelerator::parse("f5").unwrap().to_canonical(), "F5");
        assert_eq!(why("F"), "needs a modifier");
        assert_eq!(why("F25"), "unknown key");
        assert_eq!(why("Ctrl+F25"), "unknown key");
        assert_eq!(why("Ctrl+F0"), "unknown key");
        assert_eq!(
            Accelerator::parse("Ctrl+F24").unwrap().to_canonical(),
            "Ctrl+F24"
        );
    }

    #[test]
    fn invalid_inputs_explain_why() {
        assert_eq!(why(""), "empty");
        assert_eq!(why("A"), "needs a modifier");
        assert_eq!(why("Ctrl+Shift"), "missing key");
        assert_eq!(why("Ctrl+A+B"), "more than one key");
        assert_eq!(why("Ctrl++A"), "empty part");
        assert_eq!(why("Ctrl+Ctrl+A"), "repeated modifier");
        assert_eq!(why("Ctrl+Foo"), "unknown key");
    }

    #[test]
    fn cmd_or_ctrl_resolves_per_platform() {
        let b = vec![
            HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("CmdOrCtrl+1")),
            HotkeyBinding::new(HotkeyAction::CaptureWindow, Some("Super+1")),
            HotkeyBinding::new(HotkeyAction::CaptureScreen, Some("Ctrl+1")),
        ];
        let mac = find_conflicts(&b, Platform::MacOs);
        assert_eq!(mac.len(), 1);
        assert_eq!(
            (mac[0].first, mac[0].second),
            (HotkeyAction::CaptureRegion, HotkeyAction::CaptureWindow)
        );
        let other = find_conflicts(&b, Platform::Other);
        assert_eq!(other.len(), 1);
        assert_eq!(
            (other[0].first, other[0].second),
            (HotkeyAction::CaptureRegion, HotkeyAction::CaptureScreen)
        );
    }

    #[test]
    fn every_pair_on_one_key_is_reported() {
        let b = vec![
            HotkeyBinding::new(HotkeyAction::CaptureRegion, Some("Alt+Shift+9")),
            HotkeyBinding::new(HotkeyAction::CaptureWindow, Some("shift+alt+9")),
            HotkeyBinding::new(HotkeyAction::CaptureScreen, Some("Option+Shift+9")),
        ];
        let pairs: Vec<_> = find_conflicts(&b, Platform::Other)
            .iter()
            .map(|c| (c.first, c.second, c.kind))
            .collect();
        use HotkeyAction::*;
        assert_eq!(
            pairs,
            vec![
                (CaptureRegion, CaptureWindow, ConflictKind::SameKey),
                (CaptureRegion, CaptureScreen, ConflictKind::SameKey),
                (CaptureWindow, CaptureScreen, ConflictKind::SameKey),
            ]
        );
    }

    #[test]
    fn duplicate_action_is_reported_even_when_unbound() {
        let b = vec![
            HotkeyBinding::new(HotkeyAction::Ocr, None),
            HotkeyBinding::new(HotkeyAction::Ocr, Some("Ctrl+O")),
        ];
        let c = find_conflicts(&b, Platform::Other);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].kind, ConflictKind::DuplicateAction);
        assert_eq!(c[0].accelerator, None);
    }

    #[test]
    fn cmd_or_ctrl_cannot_be_combined_with_ctrl_or_super() {
        assert_eq!(
            why("CmdOrCtrl+Ctrl+A"),
            "CmdOrCtrl already means Ctrl or Cmd"
        );
        assert_eq!(
            why("CmdOrCtrl+Cmd+A"),
            "CmdOrCtrl already means Ctrl or Cmd"
        );
        assert!(Accelerator::parse("CmdOrCtrl+Alt+A").is_ok());
    }

    #[test]
    fn alias_spellings_conflict_with_canonical_names() {
        let b = vec![
            HotkeyBinding::new(HotkeyAction::PinLast, Some("Option+Command+K")),
            HotkeyBinding::new(HotkeyAction::OpenLast, Some("Alt+Super+K")),
        ];
        let c = find_conflicts(&b, Platform::MacOs);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].accelerator.as_deref(), Some("Alt+Super+K"));
    }

    #[test]
    fn unbound_and_invalid_bindings_never_conflict() {
        let b = vec![
            HotkeyBinding::new(HotkeyAction::Ocr, None),
            HotkeyBinding::new(HotkeyAction::Ruler, None),
            HotkeyBinding::new(HotkeyAction::PinLast, Some("nonsense")),
            HotkeyBinding::new(HotkeyAction::OpenLast, Some("nonsense")),
        ];
        assert!(find_conflicts(&b, Platform::Other).is_empty());
    }

    #[test]
    fn defaults_cover_every_action_once_without_conflicts() {
        let d = default_bindings();
        assert_eq!(
            d.iter().map(|b| b.action).collect::<Vec<_>>(),
            HotkeyAction::ALL.to_vec()
        );
        assert!(find_conflicts(&d, Platform::MacOs).is_empty());
        assert!(find_conflicts(&d, Platform::Other).is_empty());
        let accel = |action| {
            d.iter()
                .find(|b| b.action == action)
                .and_then(|b| b.accelerator.as_deref())
        };
        assert_eq!(accel(HotkeyAction::CaptureRegion), Some("Alt+Shift+1"));
        assert_eq!(accel(HotkeyAction::CaptureWindow), Some("Alt+Shift+2"));
        assert_eq!(accel(HotkeyAction::CaptureScreen), Some("Alt+Shift+3"));
        assert_eq!(accel(HotkeyAction::CaptureAllScreens), Some("Alt+Shift+4"));
        assert_eq!(accel(HotkeyAction::OpenHistory), Some("Alt+Shift+H"));
        for action in [
            HotkeyAction::ScrollingCapture,
            HotkeyAction::Ocr,
            HotkeyAction::ColorPicker,
            HotkeyAction::Ruler,
            HotkeyAction::PinLast,
            HotkeyAction::OpenLast,
        ] {
            assert_eq!(accel(action), None, "{action:?} should be unbound");
        }
        let region = &d[0];
        assert_eq!(region.delay_secs, 0);
        for b in &d {
            if let Some(a) = &b.accelerator {
                Accelerator::parse(a).unwrap();
            }
        }
    }

    #[test]
    fn binding_json_fills_missing_fields() {
        let b: HotkeyBinding = serde_json::from_str(r#"{"action":"capture_region"}"#).unwrap();
        assert_eq!(b, HotkeyBinding::new(HotkeyAction::CaptureRegion, None));
    }

    #[test]
    fn capture_actions() {
        assert!(HotkeyAction::CaptureRegion.is_capture());
        assert!(HotkeyAction::Ocr.is_capture());
        assert!(!HotkeyAction::OpenHistory.is_capture());
    }

    #[test]
    fn tool_actions() {
        let tools: Vec<HotkeyAction> = HotkeyAction::ALL
            .into_iter()
            .filter(|a| a.is_tool())
            .collect();
        assert_eq!(
            tools,
            vec![
                HotkeyAction::Ocr,
                HotkeyAction::ColorPicker,
                HotkeyAction::Ruler
            ]
        );
        assert!(tools.iter().all(|a| a.is_capture()));
    }
}
