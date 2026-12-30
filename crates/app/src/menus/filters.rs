//! The Image > Adjustments and Filter menus.

use egui::Ui;
use photogon_core::filter::fx::{FxKind, Group};

use super::{fx, item, items, named};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::commands::Command as C;

pub fn adjustments(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    items(
        app,
        ui,
        &[C::BrightnessContrast, C::Levels, C::Curves, C::Exposure],
    );
    ui.separator();
    items(
        app,
        ui,
        &[
            C::Vibrance,
            C::HueSaturation,
            C::ColorBalance,
            C::BlackWhite,
            C::PhotoFilter,
            C::ChannelMixer,
            C::ColorLookup,
        ],
    );
    ui.separator();
    items(
        app,
        ui,
        &[
            C::Invert,
            C::Posterize,
            C::Threshold,
            C::GradientMap,
            C::SelectiveColor,
        ],
    );
    ui.separator();
    fx::fx_group(app, ui, photogon_core::filter::fx::Group::Adjust);
    ui.separator();
    items(
        app,
        ui,
        &[C::Desaturate, C::MatchColor, C::ReplaceColor, C::Equalize],
    );
}

/// The filters with a window of their own.
const WINDOWS: [C; 5] = [
    C::AdaptiveWideAngle,
    C::CameraRawFilter,
    C::LensCorrection,
    C::Liquify,
    C::VanishingPoint,
];

/// One entry of a filter submenu.
#[derive(Clone, Copy)]
enum Entry {
    Command(C),
    Fx(FxKind),
    Line,
}

use Entry::{Command as Do, Fx, Line};
use FxKind as K;

/// The submenus, in Photoshop's order inside and out.
const SUBMENUS: [(&str, &[Entry]); 9] = [
    (
        "Blur",
        &[
            Fx(K::Average),
            Fx(K::Blur),
            Fx(K::BlurMore),
            Do(C::BoxBlur),
            Do(C::GaussianBlur),
            Fx(K::LensBlur),
            Do(C::MotionBlur),
            Fx(K::RadialBlur),
            Fx(K::ShapeBlur),
            Fx(K::SmartBlur),
            Fx(K::SurfaceBlur),
        ],
    ),
    (
        "Blur Gallery",
        &[
            Fx(K::FieldBlur),
            Fx(K::IrisBlur),
            Fx(K::TiltShiftBlur),
            Fx(K::PathBlur),
            Fx(K::SpinBlur),
        ],
    ),
    (
        "Distort",
        &[
            Fx(K::Displace),
            Fx(K::Pinch),
            Fx(K::PolarCoordinates),
            Fx(K::Ripple),
            Fx(K::Shear),
            Fx(K::Spherize),
            Fx(K::Twirl),
            Fx(K::Wave),
            Fx(K::ZigZag),
        ],
    ),
    (
        "Noise",
        &[
            Do(C::AddNoise),
            Fx(K::Despeckle),
            Fx(K::DustScratches),
            Do(C::Median),
            Fx(K::ReduceNoise),
        ],
    ),
    (
        "Pixelate",
        &[
            Fx(K::ColourHalftone),
            Fx(K::Crystallize),
            Fx(K::Facet),
            Fx(K::Fragment),
            Fx(K::Mezzotint),
            Do(C::Mosaic),
            Fx(K::Pointillize),
        ],
    ),
    (
        "Render",
        &[
            Fx(K::Flame),
            Fx(K::PictureFrame),
            Fx(K::Tree),
            Line,
            Fx(K::Clouds),
            Fx(K::DifferenceClouds),
            Fx(K::Fibres),
            Fx(K::LensFlare),
            Fx(K::LightingEffects),
            Do(C::Vignette),
        ],
    ),
    (
        "Sharpen",
        &[
            Fx(K::ShakeReduction),
            Do(C::SharpenFilter),
            Fx(K::SharpenEdges),
            Fx(K::SharpenMore),
            Fx(K::SmartSharpen),
            Do(C::UnsharpMask),
        ],
    ),
    (
        "Stylize",
        &[
            Fx(K::Diffuse),
            Do(C::Emboss),
            Fx(K::Extrude),
            Do(C::FindEdges),
            Fx(K::OilPaint),
            Fx(K::Solarize),
            Fx(K::Tiles),
            Fx(K::TraceContour),
            Fx(K::Wind),
        ],
    ),
    (
        "Other",
        &[
            Fx(K::Custom),
            Do(C::HighPass),
            Fx(K::HsbHsl),
            Fx(K::Maximum),
            Fx(K::Minimum),
            Fx(K::Offset),
        ],
    ),
];

pub fn filters(app: &mut PhotogonApp, ui: &mut Ui) {
    item(app, ui, C::LastFilter);
    ui.separator();
    named(app, ui, C::ConvertToSmart, "Convert for Smart Filters");
    ui.separator();
    item(app, ui, C::FilterGallery);
    items(app, ui, &WINDOWS);
    ui.separator();
    let all = app.settings.view.gallery_names;
    for (name, entries) in SUBMENUS {
        ui.menu_button(name, |ui| {
            for &entry in entries {
                match entry {
                    Do(command) => item(app, ui, command),
                    Fx(kind) => fx::fx_item(app, ui, kind),
                    Line => {
                        ui.separator();
                    }
                }
            }
            if all {
                fx::gallery_part(app, ui, name);
            }
        });
    }
    if all {
        ui.separator();
        for group in Group::GALLERY {
            ui.menu_button(group.name(), |ui| fx::fx_group(app, ui, group));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_filter_has_one_place_in_the_menus() {
        let above = [K::AdaptiveWide, K::CameraRaw, K::LensCorrection];
        for &kind in FxKind::ALL {
            let listed = SUBMENUS
                .iter()
                .flat_map(|(_, entries)| entries.iter())
                .filter(|e| matches!(e, Fx(k) if *k == kind))
                .count();
            // Tone tools are adjustments; the gallery has a window.
            let elsewhere =
                above.contains(&kind) || kind.spec().group == Group::Adjust || kind.spec().gallery;
            assert_eq!(listed, usize::from(!elsewhere), "{}", kind.label());
        }
    }
}
