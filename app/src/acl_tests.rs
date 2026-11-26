//! The command allow-list, the capability files and `generate_handler!` agree.

use crate::command_list::COMMANDS;
use std::collections::BTreeSet;

/// Every capability file. Add new windows here.
const CAPABILITIES: &[(&str, &str)] = &[
    ("overlay", include_str!("../capabilities/overlay.json")),
    ("editor", include_str!("../capabilities/editor.json")),
    ("preview", include_str!("../capabilities/preview.json")),
    ("history", include_str!("../capabilities/history.json")),
    ("settings", include_str!("../capabilities/settings.json")),
    ("welcome", include_str!("../capabilities/welcome.json")),
    ("scroll", include_str!("../capabilities/scroll.json")),
    ("pin", include_str!("../capabilities/pin.json")),
];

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
