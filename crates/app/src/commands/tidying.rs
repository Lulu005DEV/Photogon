//! Styles made into layers or pixels, layers that are of no use, purging, and
//! the adjustment layers as a color table.

use egui::Context;
use photogon_core::adjust::lookup_out::has_adjustments;
use photogon_core::doc::LayerEffects;
use photogon_core::{Document, LayerKind};

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, TidyingDialog};
use crate::files::FileRequest;

fn styled(doc: &Document) -> impl Iterator<Item = &LayerEffects> {
    let all = doc.layers().map(|l| &l.props.effects);
    all.filter(|e| !e.is_empty())
}

/// Whether a layer shows its effects, so that they can all be hidden.
pub fn effects_shown(app: &PhotogonApp) -> bool {
    let shown = |t: &crate::session::Tab| styled(&t.doc).any(|e| !e.hidden);
    app.tab().is_none_or(shown)
}

pub(super) fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    if command == C::PurgeClipboard {
        return app.clipboard.is_some() || app.layer_clip.is_some();
    }
    let Some(tab) = app.tab() else {
        return false;
    };
    let layer = tab.doc.active_layer();
    let mut targets = tab.targets().into_iter().filter_map(|id| tab.doc.layer(id));
    match command {
        C::StyleGlobalLight | C::PurgeHistories | C::PurgeAll => true,
        C::StyleHideAll | C::FlattenStyles => styled(&tab.doc).next().is_some(),
        C::StyleToLayers => layer.is_some_and(|l| l.props.effects.any_enabled()),
        C::StyleScale => targets.any(|l| !l.props.effects.is_empty()),
        C::RasterizeStyle => targets.any(|l| {
            let has_pixels = !matches!(
                l.props.kind,
                LayerKind::Group { .. } | LayerKind::Adjustment(_)
            );
            has_pixels && l.props.effects.any_enabled()
        }),
        C::DeleteHidden => tab.doc.layers().any(|l| !l.props.visible),
        C::Decontaminate => layer.is_some_and(|l| {
            let free = !l.is_background() && !l.props.locks.pixels;
            matches!(l.props.kind, LayerKind::Raster) && free
        }),
        C::ExportLookup => has_adjustments(&tab.doc),
        _ => true,
    }
}

impl PhotogonApp {
    pub(super) fn run_tidying(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        let label = command.label();
        let Some(tab) = self.tab_mut() else {
            if command == C::PurgeClipboard {
                self.purge_clipboard();
            }
            return;
        };
        let targets = tab.targets();
        let light = tab.doc.extras.light;
        let dialog = match command {
            C::StyleGlobalLight => TidyingDialog::Light {
                angle: light.angle,
                altitude: light.altitude,
            },
            C::StyleScale => TidyingDialog::Scale { percent: 100.0 },
            C::Decontaminate => TidyingDialog::Decontaminate { percent: 100.0 },
            C::PurgeHistories => TidyingDialog::Purge { all: false },
            C::PurgeAll => TidyingDialog::Purge { all: true },
            C::PurgeClipboard => return self.purge_clipboard(),
            C::ExportLookup => return self.requests.push(FileRequest::SaveLookup),
            C::StyleHideAll => {
                let hide = styled(&tab.doc).any(|e| !e.hidden);
                let step = if hide {
                    "Hide All Effects"
                } else {
                    "Show All Effects"
                };
                tab.edit(step, |doc| {
                    let ids: Vec<_> = doc.layers().map(|l| l.id).collect();
                    for id in ids {
                        if let Some(l) = doc.layer_mut(id)
                            && !l.props.effects.is_empty()
                        {
                            l.props.effects.hidden = hide;
                        }
                    }
                });
                return;
            }
            _ => {
                self.edit_job(ctx, label, move |doc| {
                    let done = match command {
                        C::StyleToLayers => {
                            let id = doc.active;
                            id.map_or(0, |id| doc.style_to_layers(id))
                        }
                        C::RasterizeStyle => {
                            let each = targets.into_iter();
                            each.filter(|&id| doc.rasterize_style(id)).count()
                        }
                        C::RasterizeAll => doc.rasterize_all(),
                        C::DeleteHidden => doc.remove_hidden(),
                        C::DeleteEmpty => doc.remove_empty(),
                        C::FlattenStyles => doc.flatten_styles(),
                        C::FlattenMasks => doc.flatten_masks(),
                        _ => 0,
                    };
                    done > 0
                });
                return;
            }
        };
        self.dialog = Some(Dialog::Tidying(dialog));
    }

    /// Empties Photogon's own clipboard, which holds pixels at full depth and
    /// layers. The system's is left alone.
    pub(crate) fn purge_clipboard(&mut self) {
        (self.clipboard, self.layer_clip) = (None, None);
        self.status = "Clipboard purged.".into();
    }
}
