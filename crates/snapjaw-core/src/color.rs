//! Colours picked on screen (spec §2 colour picker): text for the clipboard.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorFormat {
    /// `#1F6FEB`
    #[default]
    Hex,
    /// `rgb(31, 111, 235)`
    Rgb,
}

impl ColorFormat {
    /// The format Shift+click copies instead of the default.
    pub fn other(self) -> Self {
        match self {
            ColorFormat::Hex => ColorFormat::Rgb,
            ColorFormat::Rgb => ColorFormat::Hex,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn format(self, format: ColorFormat) -> String {
        let Rgb { r, g, b } = self;
        match format {
            ColorFormat::Hex => format!("#{r:02X}{g:02X}{b:02X}"),
            ColorFormat::Rgb => format!("rgb({r}, {g}, {b})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        let c = Rgb {
            r: 31,
            g: 111,
            b: 235,
        };
        assert_eq!(c.format(ColorFormat::Hex), "#1F6FEB");
        assert_eq!(c.format(ColorFormat::Rgb), "rgb(31, 111, 235)");
        let black = Rgb { r: 0, g: 0, b: 0 };
        assert_eq!(black.format(ColorFormat::Hex), "#000000");
        assert_eq!(ColorFormat::Hex.other(), ColorFormat::Rgb);
        assert_eq!(ColorFormat::Rgb.other(), ColorFormat::Hex);
        assert_eq!(ColorFormat::default(), ColorFormat::Hex);
        assert_eq!(
            serde_json::to_string(&ColorFormat::Rgb).unwrap(),
            r#""rgb""#
        );
    }
}
