//! Controls for each adjustment.

use crate::widgets::Slider;
use egui::Ui;
use photogon_core::adjust::{Adjustment, Histogram};

use super::adjust_session::Session;
use super::{
    adjust_basic as basic, adjust_more as more, adjust_new as new, adjust_range as range,
    adjust_tools as tools,
};

pub(super) fn slider<N: egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    v: &mut N,
    low: N,
    high: N,
) {
    ui.add(Slider::new(v, low..=high).text(label));
}

/// Edits the adjustment in place; returns whether it changed.
pub fn controls(
    ui: &mut Ui,
    adjustment: &mut Adjustment,
    histogram: Option<&Histogram>,
    s: &mut Session,
) -> bool {
    let before = adjustment.clone();
    tools::named_presets(ui, adjustment);
    match adjustment {
        Adjustment::BrightnessContrast {
            brightness,
            contrast,
            legacy,
        } => {
            basic::brightness(ui, (brightness, contrast), legacy, histogram);
        }
        Adjustment::Light(l) => new::light(ui, l),
        Adjustment::ColorVibrance(c) => new::color(ui, c, s),
        Adjustment::ClarityDehaze(c) => new::clarity(ui, c),
        Adjustment::Grain(g) => new::grain(ui, g),
        Adjustment::Levels(all) => {
            tools::levels(ui, all, histogram, s);
        }
        Adjustment::Curves(all) => {
            tools::curves(ui, all, histogram, s);
        }
        Adjustment::HueSaturation {
            hue,
            saturation,
            lightness,
            colorize,
            ranges,
            limits,
        } => {
            let values = [hue, saturation, lightness];
            range::hue_saturation(ui, values, colorize, (ranges, limits), s);
        }
        Adjustment::Exposure {
            stops,
            offset,
            gamma,
        } => {
            slider(ui, "Exposure", stops, -5.0, 5.0);
            slider(ui, "Offset", offset, -0.5, 0.5);
            slider(ui, "Gamma", gamma, 0.1, 5.0);
        }
        Adjustment::Vibrance {
            vibrance,
            saturation,
        } => {
            slider(ui, "Vibrance", vibrance, -100, 100);
            slider(ui, "Saturation", saturation, -100, 100);
        }
        Adjustment::ColorBalance {
            shadows,
            midtones,
            highlights,
            keep_luminosity,
        } => {
            basic::balance(ui, [shadows, midtones, highlights], keep_luminosity, s);
        }
        Adjustment::BlackWhite {
            weights,
            others,
            tint,
        } => range::black_white(ui, weights, others, tint, s),
        Adjustment::PhotoFilter {
            colour,
            density,
            keep_luminosity,
        } => more::photo_filter(ui, colour, density, keep_luminosity, s),
        Adjustment::ChannelMixer { mono, rows, inks } => {
            more::channel_mixer(ui, mono, (rows, inks), s);
        }
        Adjustment::SelectiveColor { relative, shifts } => {
            more::selective_color(ui, relative, shifts, s);
        }
        Adjustment::ColorLookup(lookup) => more::colour_lookup(ui, lookup, s),
        Adjustment::ReplaceColor(replace) => more::replace_color(ui, replace, s),
        Adjustment::MatchColor(matched) => more::match_colour(ui, matched, s),
        Adjustment::GradientMap { dark, light, ramp } => {
            super::map_editor::show(ui, dark, light, ramp);
        }
        Adjustment::Threshold { level } => basic::threshold(ui, level, histogram),
        Adjustment::Posterize { levels } => slider(ui, "Levels", levels, 2, 64),
        Adjustment::Invert | Adjustment::Desaturate | Adjustment::Equalize { .. } => {
            ui.weak("No settings.");
        }
    }
    *adjustment != before
}
