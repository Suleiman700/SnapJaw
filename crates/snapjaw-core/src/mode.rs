use serde::{Deserialize, Serialize};

/// How a capture was taken. Stored in history and usable in filenames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureMode {
    Region,
    Window,
    Screen,
    AllScreens,
    Multi,
    Scrolling,
}

impl CaptureMode {
    pub const ALL: [CaptureMode; 6] = [
        CaptureMode::Region,
        CaptureMode::Window,
        CaptureMode::Screen,
        CaptureMode::AllScreens,
        CaptureMode::Multi,
        CaptureMode::Scrolling,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            CaptureMode::Region => "region",
            CaptureMode::Window => "window",
            CaptureMode::Screen => "screen",
            CaptureMode::AllScreens => "all_screens",
            CaptureMode::Multi => "multi",
            CaptureMode::Scrolling => "scrolling",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.as_str() == s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_str_round_trips_and_matches_serde() {
        for m in CaptureMode::ALL {
            assert_eq!(CaptureMode::parse(m.as_str()), Some(m));
            assert_eq!(
                serde_json::to_string(&m).unwrap(),
                format!("\"{}\"", m.as_str())
            );
        }
        assert_eq!(CaptureMode::parse("nope"), None);
    }
}
