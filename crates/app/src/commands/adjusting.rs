//! Which command makes an adjustment, and the settings it starts with.

use photogon_core::adjust::Adjustment;
use photogon_core::color::Rgba8;

use super::Command as C;
use super::effects::effect_of;
use crate::dialogs::Effect;

/// The command that adds this kind of adjustment.
pub fn command_of(a: &Adjustment) -> Option<C> {
    use Adjustment as A;
    Some(match a {
        A::BrightnessContrast { .. } => C::BrightnessContrast,
        A::Levels(_) => C::Levels,
        A::Curves(_) => C::Curves,
        A::Exposure { .. } => C::Exposure,
        A::Vibrance { .. } => C::Vibrance,
        A::Light(_) => C::Light,
        A::ColorVibrance(_) => C::ColorAndVibrance,
        A::ClarityDehaze(_) => C::ClarityDehaze,
        A::Grain(_) => C::GrainLayer,
        A::HueSaturation { .. } => C::HueSaturation,
        A::ColorBalance { .. } => C::ColorBalance,
        A::BlackWhite { .. } => C::BlackWhite,
        A::PhotoFilter { .. } => C::PhotoFilter,
        A::ChannelMixer { .. } => C::ChannelMixer,
        A::ColorLookup(_) => C::ColorLookup,
        A::SelectiveColor { .. } => C::SelectiveColor,
        A::GradientMap { .. } => C::GradientMap,
        A::Invert => C::Invert,
        A::Threshold { .. } => C::Threshold,
        A::Posterize { .. } => C::Posterize,
        _ => return None,
    })
}

/// "Curves", "Hue/Saturation" and so on.
pub fn title(a: &Adjustment) -> &'static str {
    command_of(a).map_or("Adjustment", |c| c.label().trim_end_matches('…'))
}

/// The settings a new layer of this kind starts with, for Reset.
pub fn starting(a: &Adjustment, fg: Rgba8, bg: Rgba8) -> Option<Adjustment> {
    match effect_of(command_of(a)?, fg, bg)? {
        Effect::Adjust(a) => Some(a),
        _ => None,
    }
}
