//! The right-click menu of the Layers panel: what is done most to a layer.

use egui::Ui;
use photogon_core::LayerKind;

use super::layer::labels;
use super::layer_parts::clip_name;
use super::{item, items, named};
use crate::app::PhotogonApp;
use crate::commands::Command as C;

pub fn layer_context(app: &mut PhotogonApp, ui: &mut Ui) {
    super::tall(ui, |ui| entries(app, ui));
}

fn entries(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tab() else {
        return;
    };
    let Some(layer) = tab.doc.active_layer() else {
        return;
    };
    let many = tab.targets().len() > 1;
    let (masked, off) = (layer.mask.is_some(), layer.props.mask_disabled);
    let framed = layer.frame().is_some();
    let smart = matches!(layer.props.kind, LayerKind::Smart(_));
    let raster = matches!(layer.props.kind, LayerKind::Raster);
    item(app, ui, C::BlendingOptions);
    ui.separator();
    items(app, ui, &[C::DuplicateLayer, C::DeleteLayer]);
    ui.separator();
    named(app, ui, C::QuickExportLayer, "Quick Export as PNG…");
    named(app, ui, C::ExportLayers, "Export As…");
    ui.separator();
    if smart {
        super::smart::context(app, ui);
    }
    item(app, ui, C::GroupFromLayers);
    item(app, ui, C::ConvertToSmart);
    if C::ConvertToFrame.enabled(app) {
        item(app, ui, C::ConvertToFrame);
    } else if !framed {
        item(app, ui, C::FrameFromLayers);
    }
    if framed {
        items(app, ui, &[C::RemoveFrame, C::EmptyFrame]);
    }
    if !raster && C::Rasterize.enabled(app) {
        item(app, ui, C::Rasterize);
    }
    ui.separator();
    if masked {
        let name = if off {
            "Enable Layer Mask"
        } else {
            "Disable Layer Mask"
        };
        named(app, ui, C::MaskToggle, name);
        named(app, ui, C::MaskApply, "Apply Layer Mask");
        named(app, ui, C::MaskDelete, "Delete Layer Mask");
        ui.separator();
    }
    named(app, ui, C::ToggleClipping, clip_name(app));
    ui.separator();
    if C::UnlinkLayers.enabled(app) {
        items(app, ui, &[C::UnlinkLayers, C::SelectLinked]);
    } else {
        items(app, ui, &[C::LinkLayers, C::SelectLinked]);
    }
    ui.separator();
    items(app, ui, &[C::CopyStyle, C::PasteStyle, C::ClearStyle]);
    ui.separator();
    if many {
        named(app, ui, C::MergeSelected, "Merge Layers");
    } else {
        item(app, ui, C::MergeDown);
    }
    items(app, ui, &[C::MergeVisible, C::Flatten]);
    ui.separator();
    labels(app, ui);
}
