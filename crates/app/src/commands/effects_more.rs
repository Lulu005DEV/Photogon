//! The newer adjustments: the settings they start with, and the commands
//! that work their settings out from the picture.

use std::sync::Arc;

use egui::Context;
use photogon_core::adjust::{
    self, Adjustment as A, Histogram, Lookup, LookupKind, Matched, Replace, Stats,
};
use photogon_core::color::Rgba8;
use photogon_core::filter::Filter;
use photogon_core::filter::fx::{FxKind, Group};

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Choices, Dialog, Effect, EffectDialog, Gallery};

/// The starting settings of the adjustments that have a dialog.
pub(super) fn effect_of(command: Command, foreground: Rgba8, background: Rgba8) -> Option<Effect> {
    use Command as C;
    if command == C::FilterGallery {
        return Some(Effect::Stack(Gallery::new(gallery_choices(
            foreground, background,
        ))));
    }
    Some(Effect::Adjust(match command {
        C::Light => A::Light(adjust::Light::default()),
        C::ColorAndVibrance => A::ColorVibrance(adjust::ColorVibrance::default()),
        C::ClarityDehaze => A::ClarityDehaze(adjust::ClarityDehaze::default()),
        C::GrainLayer => A::Grain(adjust::Grain::default()),
        C::PhotoFilter => A::PhotoFilter {
            colour: [236, 138, 0, 255],
            density: 25,
            keep_luminosity: true,
        },
        C::ChannelMixer => A::ChannelMixer {
            mono: false,
            rows: [
                [100, 0, 0, 0],
                [0, 100, 0, 0],
                [0, 0, 100, 0],
                [40, 40, 20, 0],
            ],
            inks: None,
        },
        C::SelectiveColor => A::SelectiveColor {
            relative: true,
            shifts: [[0; 4]; 9],
        },
        C::ColorLookup => A::ColorLookup(Lookup::new("", LookupKind::Cube, String::new())),
        C::ReplaceColor => A::ReplaceColor(Replace {
            sample: foreground,
            ..Replace::default()
        }),
        _ => return None,
    }))
}

/// The commands that choose their own settings from the layer's histogram.
pub(super) fn automatic(command: Command) -> Option<fn(&Histogram) -> A> {
    match command {
        Command::AutoTone => Some(adjust::auto_tone),
        Command::AutoContrast => Some(adjust::auto_contrast),
        Command::AutoColor => Some(adjust::auto_color),
        Command::Equalize => Some(adjust::equalize),
        _ => None,
    }
}

impl PhotogonApp {
    pub(super) fn run_automatic(&mut self, ctx: &Context, command: Command, on_mask: bool) {
        let Some(make) = automatic(command) else {
            return;
        };
        // The histogram counts a layer's pixels, so a mask is left alone.
        if on_mask {
            return;
        }
        let title = command.label();
        self.edit_job(ctx, title, move |doc| {
            let histogram = adjust::histogram(doc, doc.active);
            Effect::Adjust(make(&histogram)).apply(doc)
        });
    }
}

/// Every filter the gallery can stack, with its starting settings.
pub fn gallery_choices(fg: Rgba8, bg: Rgba8) -> Choices {
    use Command as C;
    let legacy = [
        C::GaussianBlur,
        C::BoxBlur,
        C::MotionBlur,
        C::SharpenFilter,
        C::UnsharpMask,
        C::HighPass,
        C::AddNoise,
        C::Median,
        C::Mosaic,
        C::Emboss,
        C::FindEdges,
        C::Vignette,
    ];
    let mut list: Vec<(&'static str, Filter)> = legacy
        .into_iter()
        .filter_map(|c| match super::effects::effect_of(c, fg, bg) {
            Some(Effect::Filter(f)) => Some((c.label().trim_end_matches('…'), f)),
            _ => None,
        })
        .collect();
    for &kind in FxKind::ALL {
        if kind.spec().group != Group::Adjust {
            let name = kind.label().trim_end_matches('…');
            list.push((name, Filter::Fx(super::fx::new_fx(kind, fg, bg))));
        }
    }
    Arc::new(list)
}

impl PhotogonApp {
    /// Opens Match Color with every other open picture as a possible source,
    /// and none, which changes the picture by itself.
    pub(super) fn start_match_colour(&mut self, ctx: &Context) {
        let sources: Vec<(String, Stats)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.current)
            .map(|(_, t)| {
                let pixels = photogon_core::composite::render_look(&t.doc, t.doc.canvas());
                (t.name.clone(), adjust::stats_of(&pixels))
            })
            .collect();
        let Some(target) = self.tab().and_then(|t| {
            let layer = t.doc.active_layer()?;
            Some(adjust::stats_of(&t.doc.layer_shown(layer, t.doc.canvas())))
        }) else {
            return;
        };
        if !self.begin_preview() {
            return;
        }
        let first = usize::from(!sources.is_empty());
        let none = ("None".to_owned(), target);
        let sources: Vec<_> = std::iter::once(none).chain(sources).collect();
        let effect = Effect::Adjust(A::MatchColor(Matched {
            source: sources[first].1,
            target,
            luminance: 100,
            intensity: 100,
            fade: 0,
            neutralize: false,
        }));
        let mut dialog = EffectDialog::new("Match Color", effect, None);
        (dialog.session.sources, dialog.session.source) = (sources, first);
        self.dialog = Some(Dialog::Effect(Box::new(dialog)));
        ctx.request_repaint();
    }

    /// Counts the active layer's tones in the background for the open dialog.
    pub(super) fn request_histogram(&mut self, ctx: &Context) {
        let Some(doc) = self.preview.as_ref().map(|p| p.base.clone()) else {
            return;
        };
        self.jobs.spawn(ctx, "Histogram", move || {
            let histogram = adjust::histogram(&doc, doc.active);
            Box::new(move |app: &mut PhotogonApp| {
                if let Some(Dialog::Effect(dialog)) = &mut app.dialog {
                    dialog.histogram = Some(histogram);
                }
            })
        });
    }
}

/// Extra conditions of single commands, on top of having a layer to work on.
pub(super) fn possible(app: &PhotogonApp, command: Command) -> bool {
    match command {
        // Liquify works on the layer's pixels, not on a mask.
        Command::Liquify | Command::CameraRawFilter | Command::VanishingPoint => {
            app.tab().is_some_and(|t| t.mask_target().is_none())
        }
        _ => true,
    }
}
