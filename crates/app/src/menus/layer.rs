//! The Layer menu. The Layers panel's right-click menu is a shorter one
//! (`layer_context.rs`).

use egui::{Button, Color32, Ui, pos2};
use photogon_core::doc::{LABEL_COLORS, LABEL_NAMES};

use super::layer_parts::{clip_name, effects_name, hide_name, mask_menu, new_menu, style_menu};
use super::{item, items, named};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::theme;
use crate::workspace::layout::PanelId;

/// Adjustments in Photoshop's order, in its groups.
const ADJUSTMENTS: [&[Command]; 4] = {
    use Command as C;
    [
        &[C::Light, C::Levels, C::Curves, C::Exposure],
        &[
            C::ColorAndVibrance,
            C::HueSaturation,
            C::ColorBalance,
            C::BlackWhite,
            C::PhotoFilter,
            C::ChannelMixer,
            C::ColorLookup,
        ],
        &[C::ClarityDehaze, C::GrainLayer],
        &[
            C::Invert,
            C::Posterize,
            C::Threshold,
            C::GradientMap,
            C::SelectiveColor,
        ],
    ]
};

pub fn fill_layers(app: &mut PhotogonApp, ui: &mut Ui) {
    for (command, name) in [
        (Command::NewFillSolid, "Solid Color…"),
        (Command::NewFillGradient, "Gradient…"),
        (Command::NewFillPattern, "Pattern…"),
    ] {
        named(app, ui, command, name);
    }
}

pub fn adjustment_layers(app: &mut PhotogonApp, ui: &mut Ui) {
    let enabled = app.tab().is_some() && app.preview.is_none();
    for (i, group) in ADJUSTMENTS.into_iter().enumerate() {
        if i > 0 {
            ui.separator();
        }
        for &command in group {
            let doc = app.tab().map(|t| &t.doc);
            let why = doc.and_then(|d| crate::commands::gate::reason(command, d));
            let button = Button::new(command.label());
            let made = ui.add_enabled(enabled && why.is_none(), button);
            if made.on_disabled_hover_text(why.unwrap_or("")).clicked() {
                app.new_adjustment_layer(command);
                app.open_panel(PanelId::Properties);
                ui.close();
            }
        }
    }
}

/// The colour labels, for every selected layer. The active layer's own has a
/// ring round its patch.
pub(super) fn labels(app: &mut PhotogonApp, ui: &mut Ui) {
    let active = app.tab().and_then(|t| t.doc.active_layer());
    let now = active.map(|l| usize::from(l.props.label));
    for (index, name) in LABEL_NAMES.iter().enumerate() {
        let name = if index == 0 { "No Color" } else { name };
        // Spaces leave room for the patch.
        let response = ui.add(Button::new(format!("        {name}")));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        let at = pos2(response.rect.left() + 14.0, response.rect.center().y);
        let [r, g, b] = LABEL_COLORS[index];
        if index == 0 {
            ui.painter()
                .circle_stroke(at, 4.5, (1.0, theme::text_dim()));
        } else {
            let color = Color32::from_rgb(r, g, b);
            ui.painter().circle_filled(at, 5.0, color);
        }
        if now == Some(index) {
            ui.painter().circle_stroke(at, 7.5, (1.5, theme::text()));
        }
        if response.clicked() {
            set_label(app, index as u8);
            ui.close();
        }
    }
}

fn color_label(app: &mut PhotogonApp, ui: &mut Ui) {
    let has_layer = app.tab().is_some_and(|t| !t.targets().is_empty());
    ui.add_enabled_ui(has_layer, |ui| {
        ui.menu_button("Color Label", |ui| labels(app, ui));
    });
}

pub fn set_label(app: &mut PhotogonApp, label: u8) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let targets = tab.targets();
    tab.edit("Layer Color", |doc| {
        for id in targets {
            if let Some(layer) = doc.layer_mut(id) {
                layer.props.label = label;
            }
        }
    });
}

pub fn layer_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    ui.menu_button("New", |ui| new_menu(app, ui));
    item(app, ui, C::DuplicateLayer);
    ui.menu_button("Delete", |ui| {
        named(app, ui, C::DeleteLayer, "Layer");
        named(app, ui, C::DeleteHidden, "Hidden Layers");
    });
    item(app, ui, C::RenameLayer);
    named(app, ui, C::QuickExportLayer, "Quick Export as PNG…");
    named(app, ui, C::ExportLayers, "Export As…");
    ui.menu_button("Layer Style", |ui| {
        style_menu(app, ui);
        ui.separator();
        items(app, ui, &[C::CopyStyle, C::PasteStyle, C::ClearStyle]);
        ui.separator();
        items(app, ui, &[C::StyleGlobalLight, C::StyleToLayers]);
        named(app, ui, C::StyleHideAll, effects_name(app));
        item(app, ui, C::StyleScale);
    });
    ui.separator();
    ui.menu_button("New Fill Layer", |ui| fill_layers(app, ui));
    ui.menu_button("New Adjustment Layer", |ui| adjustment_layers(app, ui));
    ui.separator();
    ui.menu_button("Layer Mask", |ui| mask_menu(app, ui));
    ui.menu_button("Vector Mask", |ui| {
        let kinds = [C::VectorMaskReveal, C::VectorMaskHide, C::VectorMaskPath];
        items(app, ui, &kinds);
        ui.separator();
        items(
            app,
            ui,
            &[
                C::VectorMaskToggle,
                C::VectorMaskRasterize,
                C::VectorMaskDelete,
            ],
        );
    });
    named(app, ui, C::ToggleClipping, clip_name(app));
    ui.separator();
    ui.menu_button("Smart Objects", |ui| super::smart::smart_objects(app, ui));
    ui.menu_button("Smart Filter", |ui| super::smart_filter(app, ui));
    ui.menu_button("Rasterize", |ui| {
        named(app, ui, C::Rasterize, "Layer");
        named(app, ui, C::RasterizeStyle, "Layer Style");
        named(app, ui, C::RasterizeAll, "All Layers");
    });
    item(app, ui, C::TidyLayers);
    ui.separator();
    items(app, ui, &[C::GroupLayers, C::UngroupLayers]);
    named(app, ui, C::HideLayers, hide_name(app));
    ui.separator();
    ui.menu_button("Arrange", |ui| {
        items(
            app,
            ui,
            &[
                C::BringToFront,
                C::RaiseLayer,
                C::LowerLayer,
                C::SendToBack,
                C::ReverseLayers,
            ],
        );
    });
    ui.menu_button("Combine Shapes", |ui| {
        items(
            app,
            ui,
            &[
                C::ShapeAdd,
                C::ShapeSubtract,
                C::ShapeIntersect,
                C::ShapeExclude,
            ],
        );
        ui.separator();
        item(app, ui, C::DefineCustomShape);
    });
    ui.menu_button("Align", |ui| {
        items(app, ui, &[C::AlignLeft, C::AlignHCenter, C::AlignRight]);
        items(app, ui, &[C::AlignTop, C::AlignVCenter, C::AlignBottom]);
    });
    ui.menu_button("Distribute", |ui| {
        items(app, ui, &[C::DistributeHCenters, C::DistributeVCenters]);
        items(app, ui, &[C::DistributeHSpacing, C::DistributeVSpacing]);
    });
    ui.separator();
    ui.menu_button("Lock", |ui| {
        items(
            app,
            ui,
            &[
                C::LockTransparency,
                C::LockPixels,
                C::LockPosition,
                C::LockAll,
            ],
        );
    });
    items(app, ui, &[C::LinkLayers, C::UnlinkLayers, C::SelectLinked]);
    color_label(app, ui);
    items(
        app,
        ui,
        &[C::SelectAllLayers, C::CopyLayers, C::PasteLayers],
    );
    ui.separator();
    items(app, ui, &[C::MergeDown, C::MergeSelected, C::MergeVisible]);
    items(app, ui, &[C::StampVisible, C::StampSelected, C::Flatten]);
    ui.separator();
    ui.menu_button("Matting", |ui| {
        items(
            app,
            ui,
            &[
                C::Decontaminate,
                C::Defringe,
                C::RemoveBlackMatte,
                C::RemoveWhiteMatte,
            ],
        );
    });
}
