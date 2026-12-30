//! Groups, masks, clipping and layer styles.

use photogon_core::doc::{MaskStart, add_mask, apply_mask, invert_mask, remove_mask};
use photogon_core::select;
use photogon_core::{Layer, LayerKind};

use super::Command;
use crate::app::PhotogonApp;

fn mask_start(command: Command) -> Option<MaskStart> {
    use Command as C;
    Some(match command {
        C::MaskRevealAll => MaskStart::RevealAll,
        C::MaskHideAll => MaskStart::HideAll,
        C::MaskRevealSelection => MaskStart::RevealSelection,
        C::MaskHideSelection => MaskStart::HideSelection,
        _ => return None,
    })
}

/// Layer styles apply to everything with pixels of its own, and to groups.
pub fn can_style(layer: &Layer) -> bool {
    !matches!(layer.props.kind, LayerKind::Adjustment(_))
}

pub(super) fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let Some(tab) = app.tab() else {
        return false;
    };
    if matches!(
        command,
        C::NewGroup | C::NewFillSolid | C::NewFillGradient | C::NewFillPattern | C::NewArtboard
    ) {
        return true;
    }
    let Some(layer) = tab.doc.active_layer() else {
        return false;
    };
    let masked = layer.mask.is_some();
    match command {
        C::GroupLayers => true,
        C::UngroupLayers => layer.is_group(),
        C::ToggleClipping => layer.props.clipped || tab.doc.below(layer.id).is_some(),
        C::MaskRevealAll | C::MaskHideAll => !masked,
        C::MaskRevealSelection | C::MaskHideSelection => !masked && tab.doc.selection.is_some(),
        C::MaskInvert | C::MaskDelete | C::MaskToggle => masked,
        C::ArtboardFromLayers => layer.props.artboard.is_none(),
        C::ConvertToSmart => {
            let fill = matches!(layer.props.kind, LayerKind::Fill(_));
            let has = matches!(
                layer.props.kind,
                LayerKind::Raster | LayerKind::Text(_) | LayerKind::Shape(_)
            );
            let many = tab.targets().len() > 1 || layer.is_group();
            (many || fill || has && !layer.pixel_bounds().is_empty()) && !layer.props.locks.pixels
        }
        C::MaskApply => {
            masked && matches!(layer.props.kind, LayerKind::Raster) && !layer.props.locks.pixels
        }
        C::LayerStyle
        | C::BlendingOptions
        | C::CopyStyle
        | C::PasteStyle
        | C::ClearStyle
        | C::DefinePattern => super::styles::enabled(command, app, layer),
        _ => can_style(layer),
    }
}

impl PhotogonApp {
    pub(super) fn run_composite_command(&mut self, ctx: &egui::Context, command: Command) {
        use Command as C;
        if matches!(
            command,
            C::LayerStyle
                | C::BlendingOptions
                | style_commands!()
                | C::CopyStyle
                | C::PasteStyle
                | C::ClearStyle
                | C::DefinePattern
        ) {
            return self.run_style_command(command);
        }
        if matches!(
            command,
            C::NewFillSolid | C::NewFillGradient | C::NewFillPattern
        ) {
            return self.new_fill_layer(ctx, command);
        }
        if matches!(command, C::NewArtboard | C::ArtboardFromLayers) {
            return self.run_artboard_command(command);
        }
        if command == C::NewGroup {
            if let Some(tab) = self.tab_mut() {
                tab.edit("New Group", |doc| doc.new_group());
            }
            return;
        }
        if command == C::ConvertToSmart {
            if let Some(tab) = self.tab_mut() {
                let ids = tab.targets();
                tab.edit("Convert to Smart Object", |doc| {
                    doc.convert_all_to_smart(&ids).is_some()
                });
            }
            return;
        }
        // History entries should say what happened.
        let label = match command {
            C::ToggleClipping => "Clipping Mask",
            other => other.label(),
        };
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let Some(id) = tab.doc.active else {
            return;
        };
        if let Some(start) = mask_start(command) {
            tab.edit("Add Layer Mask", |doc| {
                if add_mask(doc, id, start) {
                    // The selection has become the mask.
                    select::deselect(doc);
                }
            });
            tab.paint_mask(id);
            return;
        }
        let chosen = tab.targets();
        tab.edit(label, |doc| match command {
            C::GroupLayers => {
                doc.group_layers(&chosen);
            }
            C::UngroupLayers => {
                doc.ungroup(id);
            }
            C::ToggleClipping => {
                // Every picked layer follows the active one.
                let on = !doc.layer(id).is_some_and(|l| l.props.clipped);
                for &id in &chosen {
                    if doc.layer(id).is_some_and(|l| l.props.clipped) != on {
                        doc.toggle_clip(id);
                    }
                }
            }
            C::MaskInvert => {
                invert_mask(doc, id);
            }
            C::MaskApply => {
                apply_mask(doc, id);
            }
            C::MaskDelete => {
                remove_mask(doc, id);
            }
            _ => {
                if let Some(layer) = doc.layer_mut(id) {
                    layer.props.mask_disabled = !layer.props.mask_disabled;
                }
            }
        });
    }
}
