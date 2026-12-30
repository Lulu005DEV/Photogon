//! Commands that make no sense in some colour modes are greyed out, and say
//! why.

use photogon_core::Document;
use photogon_core::filter::fx::FxKind;
use photogon_core::mode::ColorMode;

use super::Command;

const RESTRICTED: &str =
    "Indexed Color and Bitmap have no free choice of color. Choose Image > Mode > RGB Color.";
const ONE_CHANNEL: &str = "A picture with one channel has no colors to change.";
const RGB_ONLY: &str = "This works in RGB Color only. Choose Image > Mode > RGB Color.";
const INKS_OR_RGB: &str = "This works in RGB and CMYK Color only.";
const NOT_LIGHT: &str =
    "This does not work at 32 bits a channel. Choose Image > Mode > 16 Bits/Channel.";
const DEEP: &str = "Only RGB and Grayscale pictures can have 32 bits a channel.";
const NO_LAYERS: &str = "A Multichannel picture has channels instead of layers.";

/// Why `command` cannot be used in the document's color mode, if it cannot.
pub fn reason(command: Command, doc: &Document) -> Option<&'static str> {
    use Command as C;
    let mode = &doc.info.mode;
    let effect = matches!(command, effect_commands!() | new_adjustment_commands!());
    if mode.is_restricted() && (effect || command == C::ApplyImage) {
        return Some(RESTRICTED);
    }
    if command == C::SkyReplacement && (mode.is_restricted() || mode.is_single_channel()) {
        return Some(RGB_ONLY);
    }
    if command == C::Trap && *mode != ColorMode::Cmyk {
        return Some("Trapping is for the inks of CMYK pictures.");
    }
    if command == C::ModeFloat
        && matches!(
            mode,
            ColorMode::Cmyk | ColorMode::Lab | ColorMode::Multichannel
        )
    {
        return Some(DEEP);
    }
    let colors = matches!(
        command,
        C::Vibrance
            | C::ColorAndVibrance
            | C::HueSaturation
            | C::ColorBalance
            | C::BlackWhite
            | C::Desaturate
            | C::PhotoFilter
            | C::ChannelMixer
            | C::SelectiveColor
            | C::ReplaceColor
            | C::AutoColor
            | C::MatchColor
    );
    if mode.is_single_channel() && colors {
        return Some(ONE_CHANNEL);
    }
    if doc.is_light() && !works_in_light(command) {
        return Some(NOT_LIGHT);
    }
    match mode {
        ColorMode::Cmyk | ColorMode::Lab | ColorMode::Multichannel => other(command, mode),
        _ => None,
    }
}

/// What Photoshop's manual lists for 32-bit pictures; the rest of the
/// adjustments and filters are for 8 and 16 bits.
fn works_in_light(command: Command) -> bool {
    use Command as C;
    let has = matches!(
        command,
        C::Levels
            | C::Exposure
            | C::Vibrance
            | C::HueSaturation
            | C::ChannelMixer
            | C::PhotoFilter
            | C::GaussianBlur
            | C::BoxBlur
            | C::MotionBlur
            | C::UnsharpMask
            | C::HighPass
            | C::AddNoise
            | C::Emboss
    );
    has || !matches!(command, effect_commands!() | new_adjustment_commands!())
}

/// The same for pictures that are neither RGB nor gray.
fn other(command: Command, mode: &ColorMode) -> Option<&'static str> {
    use Command as C;
    if matches!(
        command,
        C::Exposure
            | C::Vibrance
            | C::BlackWhite
            | C::ColorLookup
            | C::MatchColor
            | C::AutoColor
            | C::FilterGallery
            | C::CameraRawFilter
            | C::VanishingPoint
            | C::SkyReplacement
            | C::AutoBlend
            | new_adjustment_commands!()
    ) {
        return Some(RGB_ONLY);
    }
    if *mode == ColorMode::Cmyk {
        return None;
    }
    if matches!(command, C::ChannelMixer | C::SelectiveColor) {
        return Some(INKS_OR_RGB);
    }
    if *mode == ColorMode::Lab {
        return None;
    }
    let colors = matches!(
        command,
        C::HueSaturation
            | C::ColorBalance
            | C::Desaturate
            | C::PhotoFilter
            | C::ReplaceColor
            | C::GradientMap
    );
    if colors {
        return Some(RGB_ONLY);
    }
    needs_layers(command).then_some(NO_LAYERS)
}

/// Commands that make layers or change how they stack.
fn needs_layers(command: Command) -> bool {
    use Command as C;
    matches!(
        command,
        composite_commands!()
            | layer_more_commands!()
            | vector_mask_commands!()
            | smart_commands!()
            | type_commands!()
            | shape_commands!()
            | mask_more_commands!()
    ) || matches!(
        command,
        C::NewLayer
            | C::Flatten
            | C::MergeDown
            | C::MergeVisible
            | C::StampVisible
            | C::LayerFromBackground
            | C::BackgroundFromLayer
            | C::Rasterize
            | C::RasterizeStyle
            | C::RasterizeAll
            | C::StyleToLayers
            | C::FlattenStyles
            | C::FlattenMasks
            | C::Paste
            | C::PasteInPlace
            | C::PasteInto
            | C::PasteOutside
    )
}

pub fn blocked(command: Command, doc: &Document) -> bool {
    reason(command, doc).is_some()
}

/// Why a filter from the table cannot be used, if it cannot.
pub fn filter_reason(kind: FxKind, doc: &Document) -> Option<&'static str> {
    let mode = &doc.info.mode;
    if mode.is_restricted() {
        return Some(RESTRICTED);
    }
    if !mode.has_filter(kind) {
        return Some(RGB_ONLY);
    }
    (!doc.offers_filter(kind)).then_some(NOT_LIGHT)
}
