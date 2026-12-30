//! Image adjustments and filters.

use egui::Context;
use photogon_core::adjust::{Adjustment, LevelsChannel, straight_curves};
use photogon_core::color::Rgba8;
use photogon_core::doc::{MaskStart, add_mask};
use photogon_core::filter::Filter;
use photogon_core::paint::through_mask;
use photogon_core::select;
use photogon_core::{Layer, LayerKind};

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, Effect, EffectDialog};

/// The settings an effect command starts with.
pub(crate) fn effect_of(command: Command, fg: Rgba8, bg: Rgba8) -> Option<Effect> {
    use Adjustment as A;
    use Command as C;
    use Filter as F;
    Some(match command {
        C::BrightnessContrast => Effect::Adjust(A::BrightnessContrast {
            brightness: 0,
            contrast: 0,
            legacy: false,
        }),
        C::Levels => Effect::Adjust(A::Levels([LevelsChannel::default(); 5])),
        C::Curves => Effect::Adjust(A::Curves(straight_curves())),
        C::Exposure => Effect::Adjust(A::Exposure {
            stops: 0.0,
            offset: 0.0,
            gamma: 1.0,
        }),
        C::Vibrance => Effect::Adjust(A::Vibrance {
            vibrance: 0,
            saturation: 0,
        }),
        C::HueSaturation => Effect::Adjust(A::HueSaturation {
            hue: 0,
            saturation: 0,
            lightness: 0,
            colorize: false,
            ranges: None,
            limits: None,
        }),
        C::ColorBalance => Effect::Adjust(A::ColorBalance {
            shadows: [0; 3],
            midtones: [0; 3],
            highlights: [0; 3],
            keep_luminosity: true,
        }),
        C::BlackWhite => Effect::Adjust(A::BlackWhite {
            weights: [40, 40, 20],
            others: Some([60, 60, 80]),
            tint: None,
        }),
        C::GradientMap => Effect::Adjust(A::GradientMap {
            dark: fg,
            light: bg,
            ramp: None,
        }),
        C::Invert => Effect::Adjust(A::Invert),
        C::Desaturate => Effect::Adjust(A::Desaturate),
        C::Threshold => Effect::Adjust(A::Threshold { level: 128 }),
        C::Posterize => Effect::Adjust(A::Posterize { levels: 4 }),
        C::GaussianBlur => Effect::Filter(F::GaussianBlur { radius: 4.0 }),
        C::BoxBlur => Effect::Filter(F::BoxBlur { radius: 4 }),
        C::MotionBlur => Effect::Filter(F::MotionBlur {
            angle: 0.0,
            distance: 20,
        }),
        C::SharpenFilter => Effect::Filter(F::Sharpen { amount: 0.5 }),
        C::UnsharpMask => Effect::Filter(F::UnsharpMask {
            radius: 2.0,
            amount: 1.0,
            threshold: 0,
        }),
        C::HighPass => Effect::Filter(F::HighPass { radius: 6.0 }),
        C::AddNoise => Effect::Filter(F::AddNoise {
            amount: 0.1,
            gaussian: false,
            monochrome: true,
        }),
        C::Median => Effect::Filter(F::Median { radius: 2 }),
        C::Mosaic => Effect::Filter(F::Mosaic { cell: 12 }),
        C::Emboss => Effect::Filter(F::Emboss {
            angle: 135.0,
            height: 3.0,
            amount: 1.0,
        }),
        C::FindEdges => Effect::Filter(F::FindEdges),
        C::Vignette => Effect::Filter(F::Vignette { amount: 0.5 }),
        _ => return super::effects_more::effect_of(command, fg, bg),
    })
}

/// Whether adjustments and filters can run: a visible pixel layer is active,
/// or the mask of a visible layer is the thing being edited.
pub fn has_target(app: &PhotogonApp) -> bool {
    !app.jobs.is_busy()
        && app.tab().is_some_and(|t| {
            t.doc.active_layer().is_some_and(|l| {
                l.props.visible
                    && (t.mask_target().is_some() || matches!(l.props.kind, LayerKind::Raster))
            })
        })
}

/// A smart object takes filters and most adjustments as smart filters, which
/// can be changed later.
pub fn smart_target(app: &PhotogonApp, command: Command) -> bool {
    // The gallery stacks filters, each of which becomes a smart filter.
    let known = matches!(
        command,
        Command::FilterGallery | Command::Invert | Command::CameraRawFilter | Command::Liquify
    ) || command == Command::LastFilter && app.last_filter.is_some()
        || effect_of(command, app.foreground, app.background).is_some();
    known && super::smart::takes(command) && smart_layer(app)
}

/// The active layer is a visible smart object (and no mask is being edited).
pub fn smart_layer(app: &PhotogonApp) -> bool {
    !app.jobs.is_busy()
        && app.tab().is_some_and(|t| {
            t.mask_target().is_none()
                && t.doc
                    .active_layer()
                    .is_some_and(|l| l.props.visible && t.doc.source_of(l.id).is_some())
        })
}

impl PhotogonApp {
    /// Adds an adjustment layer, with a mask ready to paint on.
    pub fn new_adjustment_layer(&mut self, command: Command) {
        let effect = effect_of(command, self.foreground, self.background);
        let (Some(Effect::Adjust(settings)), Some(tab)) = (effect, self.tab_mut()) else {
            return;
        };
        let title = command.label().trim_end_matches('…');
        let step = format!("New {title} Layer");
        tab.edit(&step, |doc| {
            let name = doc.unique_name(title);
            let kind = LayerKind::Adjustment(Box::new(settings));
            let layer = Layer::new(doc.allocate_id(), name, kind);
            let id = doc.insert_above_active(layer);
            if add_mask(doc, id, MaskStart::RevealSelection) {
                select::deselect(doc);
            } else {
                add_mask(doc, id, MaskStart::RevealAll);
            }
        });
        // Properties shows the settings; painting still goes to the mask,
        // since the layer has no pixels.
        tab.mask_of = None;
    }

    pub(super) fn run_effect_command(&mut self, ctx: &Context, command: Command) {
        if let Some(tab) = self.tab_mut()
            && let Some(id) = tab.mask_target()
            && command == Command::Invert
        {
            tab.invert_edited_mask(id);
            return;
        }
        let on_mask = self.tab().is_some_and(|t| t.mask_target().is_some());
        if command == Command::LastFilter {
            if let Some((title, work)) = self.last_filter.clone() {
                if !on_mask {
                    self.record_work(&work);
                }
                self.edit_job(ctx, title, move |doc| match doc.active {
                    Some(id) if on_mask => through_mask(doc, id, |d, s| d.apply_work(s, &work)),
                    Some(id) => doc.apply_work(id, &work),
                    None => false,
                });
            }
            return;
        }
        match command {
            Command::MatchColor => return self.start_match_colour(ctx),
            Command::VanishingPoint => return crate::stage::plane::begin(self),
            Command::Liquify => return crate::stage::liquify::begin(self, ctx, None),
            Command::CameraRawFilter => return crate::develop::begin_filter(self, ctx, None),
            _ => {}
        }
        if super::effects_more::automatic(command).is_some() {
            self.run_automatic(ctx, command, on_mask);
            return;
        }
        let Some(effect) = effect_of(command, self.foreground, self.background) else {
            return;
        };
        let title = command.label().trim_end_matches('…');
        // Effects without settings apply straight away.
        let immediate = matches!(
            command,
            Command::Invert | Command::Desaturate | Command::FindEdges | Command::SharpenFilter
        );
        if immediate {
            if let Effect::Filter(filter) = effect {
                self.last_filter = Some((title, filter.into()));
            }
            self.record_effect(&effect, on_mask);
            self.edit_job(ctx, title, move |doc| effect.apply_masked(doc, on_mask));
            return;
        }
        if !self.begin_preview() {
            return;
        }
        // The histogram counts pixels, not mask values, so it is left out.
        if !on_mask && matches!(command, Command::Levels | Command::Curves) {
            self.request_histogram(ctx);
        }
        let mut dialog = EffectDialog::new(title, effect, None);
        dialog.on_mask = on_mask;
        self.dialog = Some(Dialog::Effect(Box::new(dialog)));
    }

    /// Shows the dialog for a filter, or applies it straight away when it has
    /// no settings.
    pub(super) fn start_filter(
        &mut self,
        ctx: &Context,
        title: &'static str,
        filter: Filter,
        immediate: bool,
    ) {
        let on_mask = self.tab().is_some_and(|t| t.mask_target().is_some());
        let effect = Effect::Filter(filter);
        if immediate {
            self.last_filter = Some((title, filter.into()));
            self.record_effect(&effect, on_mask);
            self.edit_job(ctx, title, move |doc| effect.apply_masked(doc, on_mask));
        } else if self.begin_preview() {
            let mut dialog = EffectDialog::new(title, effect, None);
            dialog.on_mask = on_mask;
            self.dialog = Some(Dialog::Effect(Box::new(dialog)));
        }
    }
}
