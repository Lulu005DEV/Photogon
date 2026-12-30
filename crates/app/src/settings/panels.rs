//! What the panels show: each panel's own options, set from its menu.

use photogon_core::Rgba8;
use photogon_core::color::to_hex;
use photogon_core::color_spaces::{rgb_to_hsb, rgb_to_lab};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThumbSize {
    None,
    Small,
    #[default]
    Medium,
    Large,
}

impl ThumbSize {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::None, "None"),
        (Self::Small, "Small"),
        (Self::Medium, "Medium"),
        (Self::Large, "Large"),
    ];

    /// The room a thumbnail has, in points.
    pub fn points(self) -> (f32, f32) {
        match self {
            Self::None => (0.0, 0.0),
            Self::Small => (24.0, 18.0),
            Self::Medium => (34.0, 26.0),
            Self::Large => (68.0, 52.0),
        }
    }
}

/// How the Info panel writes a color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Readout {
    /// The picture's own values, whatever its mode.
    Actual,
    Rgb,
    Cmyk,
    Web,
    Hsb,
    Lab,
    Gray,
    Opacity,
    /// All four inks together.
    TotalInk,
}

impl Readout {
    pub const ALL: [(Self, &'static str); 9] = [
        (Self::Actual, "Actual Color"),
        (Self::Rgb, "RGB Color"),
        (Self::Cmyk, "CMYK Color"),
        (Self::Web, "Web Color"),
        (Self::Hsb, "HSB Color"),
        (Self::Lab, "Lab Color"),
        (Self::Gray, "Grayscale"),
        (Self::Opacity, "Opacity"),
        (Self::TotalInk, "Total Ink"),
    ];

    pub fn text(self, c: Rgba8) -> String {
        let three = |names: [&str; 3], v: [f32; 3]| {
            let part = |i: usize| format!("{} {:.0}", names[i], v[i]);
            format!("{}  {}  {}", part(0), part(1), part(2))
        };
        match self {
            // What needs more than a color is told by `panels::seen`.
            Self::Actual | Self::Rgb | Self::Cmyk | Self::TotalInk => {
                three(["R", "G", "B"], [c[0], c[1], c[2]].map(f32::from))
            }
            Self::Web => to_hex(c).to_uppercase(),
            Self::Hsb => three(["H", "S", "B"], rgb_to_hsb(c)),
            Self::Lab => three(["L", "a", "b"], rgb_to_lab(c)),
            Self::Gray => {
                let [r, g, b, _] = c.map(f32::from);
                let light = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
                format!("K {:.0}%", (1.0 - light) * 100.0)
            }
            Self::Opacity => format!("{:.0}%", f32::from(c[3]) / 255.0 * 100.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelPrefs {
    pub thumbs: ThumbSize,
    /// Thumbnails show just what is on the layer, not the whole document.
    pub thumbs_layer_bounds: bool,
    /// A layer that gets a style shows its list of effects.
    pub expand_new_effects: bool,
    /// The bin in the Layers panel asks before it deletes.
    pub ask_before_bin: bool,
    pub info: [Readout; 2],
    /// Just the graph, without the numbers under it.
    pub histogram_compact: bool,
    /// The color of the box in the Navigator.
    pub navigator_box: [u8; 3],
    /// Tool Presets lists the presets of every tool.
    pub all_tool_presets: bool,
}

impl Default for PanelPrefs {
    fn default() -> Self {
        Self {
            thumbs: ThumbSize::default(),
            thumbs_layer_bounds: false,
            expand_new_effects: true,
            ask_before_bin: true,
            info: [Readout::Actual, Readout::Web],
            histogram_compact: false,
            navigator_box: [0xf2, 0x93, 0x3b],
            all_tool_presets: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readouts_write_the_same_color_in_each_way() {
        let red = [255, 0, 0, 128];
        assert_eq!(Readout::Rgb.text(red), "R 255  G 0  B 0");
        assert_eq!(Readout::Hsb.text(red), "H 0  S 100  B 100");
        assert_eq!(Readout::Web.text(red), "#FF0000");
        assert_eq!(Readout::Opacity.text(red), "50%");
        assert_eq!(Readout::Gray.text([255; 4]), "K 0%");
        assert!(Readout::Lab.text([0, 0, 0, 255]).starts_with("L 0"));
    }

    #[test]
    fn older_settings_get_the_defaults() {
        let p: PanelPrefs = serde_json::from_str(r#"{"thumbs":"Large"}"#).unwrap_or_default();
        assert_eq!(p.thumbs, ThumbSize::Large);
        assert_eq!(p.info, PanelPrefs::default().info);
    }
}
