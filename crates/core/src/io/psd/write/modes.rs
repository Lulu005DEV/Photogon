//! Blend modes by the two names a PSD has for them: one in layer records and
//! one in settings.

use super::desc::Val;
use crate::blend::BlendMode;

/// The four letters in a layer's record, and the name in settings.
fn names(mode: BlendMode) -> (&'static [u8; 4], &'static str) {
    use BlendMode as B;
    match mode {
        B::PassThrough => (b"pass", "passThrough"),
        B::Normal => (b"norm", "Nrml"),
        B::Dissolve => (b"diss", "Dslv"),
        B::Darken => (b"dark", "Drkn"),
        B::Multiply => (b"mul ", "Mltp"),
        B::ColorBurn => (b"idiv", "CBrn"),
        B::LinearBurn => (b"lbrn", "linearBurn"),
        B::DarkerColor => (b"dkCl", "darkerColor"),
        B::Lighten => (b"lite", "Lghn"),
        B::Screen => (b"scrn", "Scrn"),
        B::ColorDodge => (b"div ", "CDdg"),
        B::LinearDodge => (b"lddg", "linearDodge"),
        B::LighterColor => (b"lgCl", "lighterColor"),
        B::Overlay => (b"over", "Ovrl"),
        B::SoftLight => (b"sLit", "SftL"),
        B::HardLight => (b"hLit", "HrdL"),
        B::VividLight => (b"vLit", "vividLight"),
        B::LinearLight => (b"lLit", "linearLight"),
        B::PinLight => (b"pLit", "pinLight"),
        B::HardMix => (b"hMix", "hardMix"),
        B::Difference => (b"diff", "Dfrn"),
        B::Exclusion => (b"smud", "Xclu"),
        B::Subtract => (b"fsub", "blendSubtraction"),
        B::Divide => (b"fdiv", "blendDivide"),
        B::Hue => (b"hue ", "H   "),
        B::Saturation => (b"sat ", "Strt"),
        B::Color => (b"colr", "Clr "),
        B::Luminosity => (b"lum ", "Lmns"),
    }
}

pub fn letters(mode: BlendMode) -> &'static [u8; 4] {
    names(mode).0
}

pub fn choice(mode: BlendMode) -> Val {
    Val::pick("BlnM", names(mode).1)
}

/// What Photoshop 2026 and later write in settings, for the modes whose name
/// there used to be four letters.
fn long(mode: BlendMode) -> &'static str {
    use BlendMode as B;
    match mode {
        B::Normal => "normal",
        B::Dissolve => "dissolve",
        B::Darken => "darken",
        B::Multiply => "multiply",
        B::ColorBurn => "colorBurn",
        B::Lighten => "lighten",
        B::Screen => "screen",
        B::ColorDodge => "colorDodge",
        B::Overlay => "overlay",
        B::SoftLight => "softLight",
        B::HardLight => "hardLight",
        B::Difference => "difference",
        B::Exclusion => "exclusion",
        B::Hue => "hue",
        B::Saturation => "saturation",
        B::Color => "color",
        B::Luminosity => "luminosity",
        _ => names(mode).1,
    }
}

/// The mode that settings call `name`.
pub fn named(name: &str) -> Option<BlendMode> {
    let mut all = BlendMode::ALL.into_iter();
    all.find(|m| names(*m).1 == name || long(*m) == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mode_is_found_by_its_old_and_its_new_name() {
        for mode in BlendMode::ALL {
            assert_eq!(named(names(mode).1), Some(mode));
            assert_eq!(named(long(mode)), Some(mode));
        }
        assert_eq!(named("colorDodge"), Some(BlendMode::ColorDodge));
        assert_eq!(named("blendSubtraction"), Some(BlendMode::Subtract));
        assert_eq!(named("nothing"), None);
    }
}
