//! Smart objects: their filters and the mask of those, and what else the
//! Smart Objects and Smart Filter menus hold.

use egui::Context;
use photogon_core::adjust::Adjustment;
use photogon_core::doc::{Link, LinkState, SmartSpec, SmartWork};
use photogon_core::filter::Filter;
use photogon_core::filter::window::Large;
use photogon_core::{LayerId, LayerKind};

use super::{Command, adjusting};
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, DisplaceDialog, Effect, EffectDialog};
use crate::files::FileRequest;
use crate::session::Tab;

/// The commands whose adjustment can be a smart filter. The others work out
/// their settings from the picture they are used on.
pub fn takes(command: Command) -> bool {
    use Command as C;
    !matches!(
        command,
        C::Desaturate | C::MatchColor | C::ReplaceColor | C::Equalize
    )
}

/// What a filter is called in its menu, without its settings.
pub fn title_of(work: &SmartWork) -> &'static str {
    use Command as C;
    let filter = match work {
        SmartWork::Adjust(a) => return adjusting::title(a),
        SmartWork::Filter(f) => f,
        SmartWork::Develop(_) => return "Camera Raw Filter",
        SmartWork::Liquify(_) => return "Liquify",
        SmartWork::Large(work) => return work.name(),
    };
    let command = match filter {
        Filter::GaussianBlur { .. } => C::GaussianBlur,
        Filter::BoxBlur { .. } => C::BoxBlur,
        Filter::MotionBlur { .. } => C::MotionBlur,
        Filter::Sharpen { .. } => C::SharpenFilter,
        Filter::UnsharpMask { .. } => C::UnsharpMask,
        Filter::HighPass { .. } => C::HighPass,
        Filter::AddNoise { .. } => C::AddNoise,
        Filter::Median { .. } => C::Median,
        Filter::Mosaic { .. } => C::Mosaic,
        Filter::Emboss { .. } => C::Emboss,
        Filter::FindEdges => C::FindEdges,
        Filter::Vignette { .. } => C::Vignette,
        Filter::Fx(fx) => return fx.kind.label().trim_end_matches('…'),
    };
    command.label().trim_end_matches('…')
}

/// Whether it has settings to go back to.
pub fn has_settings(work: &SmartWork) -> bool {
    match work {
        SmartWork::Adjust(a) => !matches!(**a, Adjustment::Invert | Adjustment::Desaturate),
        SmartWork::Filter(Filter::FindEdges) => false,
        SmartWork::Filter(Filter::Fx(fx)) => !fx.kind.spec().params.is_empty(),
        SmartWork::Filter(_)
        | SmartWork::Develop(_)
        | SmartWork::Liquify(_)
        | SmartWork::Large(_) => true,
    }
}

fn active(tab: &Tab) -> Option<(LayerId, &SmartSpec)> {
    let layer = tab.doc.active_layer()?;
    match &layer.props.kind {
        LayerKind::Smart(spec) => Some((layer.id, spec)),
        _ => None,
    }
}

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let Some(tab) = app
        .tab()
        .filter(|_| !app.jobs.is_busy() && app.preview.is_none())
    else {
        return false;
    };
    if command == C::EmbedAllLinked {
        return tab.doc.extras.sources.iter().any(|s| s.link.is_some());
    }
    if super::frames::is(command) {
        return super::frames::enabled(command, tab);
    }
    let Some((id, spec)) = active(tab) else {
        return false;
    };
    let filtered = !spec.filters.is_empty();
    match command {
        C::ExportContents | C::ConvertToLayers => tab.doc.source_of(id).is_some(),
        C::ResetTransform => tab.doc.source_of(id).is_some() && spec.is_transformed(),
        C::FilterMaskToggle => spec.filter_mask.plane.is_some(),
        _ => filtered,
    }
}

impl PhotogonApp {
    pub(super) fn run_smart(&mut self, command: Command) {
        use Command as C;
        let fonts = self.fonts.clone();
        if super::frames::is(command) {
            return self.run_frames(command);
        }
        let Some(tab) = self.tab_mut() else {
            return;
        };
        if command == C::EmbedAllLinked {
            let count = tab.edit("Embed All Linked", |doc| doc.embed_all());
            self.status = format!("{count} linked file(s) are now kept in the document.");
            return;
        }
        let Some((id, spec)) = active(tab) else {
            return;
        };
        let (off, mask_off) = (spec.filters_off, spec.filter_mask.off);
        match command {
            C::ExportContents => self.requests.push(FileRequest::ExportContents),
            C::ResetTransform => {
                tab.edit("Reset Transform", |doc| doc.reset_smart(id));
            }
            C::ConvertToLayers => {
                let made = tab.edit("Convert to Layers", |doc| {
                    doc.smart_to_layers(id, &mut fonts.library())
                });
                match made {
                    Some((made, lost)) => {
                        tab.chosen = vec![made];
                        if lost {
                            self.notice(
                                "The smart filters were left out: they cannot be split \
                                 over the layers. Undo brings the smart object back.",
                            );
                        }
                    }
                    None => self.notice("The smart object is empty."),
                }
            }
            C::SmartFiltersToggle => {
                let label = if off {
                    "Enable Smart Filters"
                } else {
                    "Disable Smart Filters"
                };
                tab.edit(label, |doc| doc.edit_smart(id, |s| s.filters_off = !off));
            }
            C::SmartFiltersClear => {
                tab.edit("Clear Smart Filters", |doc| {
                    doc.edit_smart_filters(id, Vec::clear)
                });
            }
            C::FilterMaskAdd => tab.toggle_filter_mask(id),
            C::FilterMaskToggle => {
                let label = if mask_off {
                    "Enable Filter Mask"
                } else {
                    "Disable Filter Mask"
                };
                tab.edit(label, |doc| {
                    doc.edit_smart(id, |s| s.filter_mask.off = !mask_off)
                });
            }
            _ => {}
        }
    }

    /// Opens the settings of a smart filter that is already there.
    pub fn edit_smart_filter(&mut self, ctx: &Context, id: LayerId, i: usize) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        tab.doc.active = Some(id);
        tab.chosen = vec![id];
        let Some((_, spec)) = active(tab) else {
            return;
        };
        let Some(work) = spec.filters.get(i).map(|f| f.work.clone()) else {
            return;
        };
        match &work {
            SmartWork::Develop(_) => return crate::develop::begin_filter(self, ctx, Some(i)),
            SmartWork::Liquify(_) => return crate::stage::liquify::begin(self, ctx, Some(i)),
            SmartWork::Large(work) => {
                if let Large::Displace(d) = &**work {
                    let dialog = DisplaceDialog::again(d.clone(), id, i);
                    self.dialog = Some(Dialog::Displace(Box::new(dialog)));
                } else {
                    crate::stage::large::edit(self, i);
                }
                return;
            }
            _ => {}
        }
        if !has_settings(&work) || !self.begin_preview() {
            return;
        }
        let title = title_of(&work);
        let effect = match work {
            SmartWork::Filter(f) => Effect::Filter(f),
            SmartWork::Adjust(a) => Effect::Adjust(*a),
            SmartWork::Develop(_) | SmartWork::Liquify(_) | SmartWork::Large(_) => return,
        };
        if matches!(
            effect,
            Effect::Adjust(Adjustment::Levels(_) | Adjustment::Curves(_))
        ) {
            self.request_histogram(ctx);
        }
        let mut dialog = EffectDialog::new(title, effect, None);
        dialog.edits = Some((id, i));
        self.dialog = Some(Dialog::Effect(Box::new(dialog)));
    }
}

/// Which linked originals are not as they were. Each file is looked up at
/// most every other second, and at once when a layer is linked to another.
#[derive(Default)]
pub struct LinkWatch {
    looked: Option<std::time::Instant>,
    states: Vec<(Link, LinkState)>,
}

impl LinkWatch {
    pub fn state(&mut self, doc: &photogon_core::Document, source: u32) -> Option<LinkState> {
        let link = doc.source(source)?.link.as_ref()?;
        let old = |t: std::time::Instant| t.elapsed().as_millis() > 2000;
        if self.looked.is_none_or(old) {
            self.states.clear();
            self.looked = Some(std::time::Instant::now());
        }
        if let Some(known) = self.states.iter().find(|s| s.0 == *link) {
            return Some(known.1);
        }
        let state = link.state();
        self.states.push((link.clone(), state));
        Some(state)
    }
}
