//! The list of blend modes, in the order menus show them.

use serde::{Deserialize, Serialize};

macro_rules! modes {
    ($($variant:ident => $label:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        pub enum BlendMode {
            /// Groups only: children blend straight into what is below.
            PassThrough,
            #[default]
            $($variant),+
        }

        impl BlendMode {
            /// Every mode a pixel layer can use.
            pub const ALL: [Self; [$($label),+].len()] = [$(Self::$variant),+];

            pub fn label(self) -> &'static str {
                match self {
                    Self::PassThrough => "Pass Through",
                    $(Self::$variant => $label),+
                }
            }
        }
    };
}

modes! {
    Normal => "Normal",
    Dissolve => "Dissolve",
    Darken => "Darken",
    Multiply => "Multiply",
    ColorBurn => "Color Burn",
    LinearBurn => "Linear Burn",
    DarkerColor => "Darker Color",
    Lighten => "Lighten",
    Screen => "Screen",
    ColorDodge => "Color Dodge",
    LinearDodge => "Linear Dodge (Add)",
    LighterColor => "Lighter Color",
    Overlay => "Overlay",
    SoftLight => "Soft Light",
    HardLight => "Hard Light",
    VividLight => "Vivid Light",
    LinearLight => "Linear Light",
    PinLight => "Pin Light",
    HardMix => "Hard Mix",
    Difference => "Difference",
    Exclusion => "Exclusion",
    Subtract => "Subtract",
    Divide => "Divide",
    Hue => "Hue",
    Saturation => "Saturation",
    Color => "Color",
    Luminosity => "Luminosity",
}
