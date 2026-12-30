//! Blend mode names on both sides of the PSD boundary.

use ag_psd::psd::BlendMode as Psd;

use crate::blend::BlendMode;

macro_rules! pairs {
    ($($name:ident),+) => {
        pub fn to_psd(mode: BlendMode) -> Psd {
            match mode {
                $(BlendMode::$name => Psd::$name),+
            }
        }

        /// `None` for modes Photogon does not have.
        pub fn from_psd(mode: Psd) -> Option<BlendMode> {
            match mode {
                $(Psd::$name => Some(BlendMode::$name),)+
                _ => None,
            }
        }
    };
}

pairs!(
    PassThrough,
    Normal,
    Dissolve,
    Darken,
    Multiply,
    ColorBurn,
    LinearBurn,
    DarkerColor,
    Lighten,
    Screen,
    ColorDodge,
    LinearDodge,
    LighterColor,
    Overlay,
    SoftLight,
    HardLight,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Difference,
    Exclusion,
    Subtract,
    Divide,
    Hue,
    Saturation,
    Color,
    Luminosity
);

/// The name Photoshop gives a mode inside an effect ("color burn").
pub fn name(mode: BlendMode) -> String {
    let mut out = String::new();
    for (i, c) in format!("{:?}", to_psd(mode)).chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    out
}

/// The mode with that name, if Photogon has it.
pub fn from_name(name: &str) -> Option<BlendMode> {
    std::iter::once(BlendMode::PassThrough)
        .chain(BlendMode::ALL)
        .find(|&m| self::name(m) == name)
}
