//! Quick actions in the Properties panel: the few commands that most often
//! follow from what is selected right now.

use egui::{Button, Ui};
use photogon_core::LayerKind;

use crate::app::PhotogonApp;
use crate::commands::{Command, is_on};

/// What the actions are chosen for, most specific first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    Selection,
    Text,
    Shape,
    Smart,
    Group,
    Adjustment,
    Pixels,
    Document,
}

impl Context {
    pub fn title(self) -> &'static str {
        match self {
            Self::Selection => "Selection",
            Self::Text => "Type layer",
            Self::Shape => "Shape layer",
            Self::Smart => "Smart object",
            Self::Group => "Group",
            Self::Adjustment => "Adjustment or fill layer",
            Self::Pixels => "Pixel layer",
            Self::Document => "Document",
        }
    }

    pub fn actions(self) -> &'static [Command] {
        use Command as C;
        match self {
            Self::Selection => &[
                C::InvertSelection,
                C::Deselect,
                C::Feather,
                C::SelectAndMask,
                C::FillForeground,
                C::LayerViaCopy,
                C::CropToSelection,
            ],
            Self::Text => &[
                C::TextWarp,
                C::TextToShape,
                C::TextToWorkPath,
                C::Rasterize,
                C::CheckSpelling,
            ],
            Self::Shape => &[
                C::LayerStyle,
                C::DefineCustomShape,
                C::Rasterize,
                C::DuplicateLayer,
            ],
            Self::Smart => &[
                C::EditContents,
                C::ConvertToLayers,
                C::Rasterize,
                C::LayerStyle,
            ],
            Self::Group => &[C::UngroupLayers, C::DuplicateLayer, C::MergeSelected],
            Self::Adjustment => &[C::DuplicateLayer, C::MaskRevealAll, C::MaskInvert],
            Self::Pixels => &[
                C::SelectSubject,
                C::RemoveBackground,
                C::DuplicateLayer,
                C::ConvertToSmart,
                C::LayerStyle,
            ],
            Self::Document => &[C::ImageSize, C::CanvasSize, C::TrimImage, C::ZoomFit],
        }
    }
}

/// The name on a quick-action button: some menu names only make sense inside
/// their menu ("Inverse", "Subject").
fn name(command: Command) -> &'static str {
    match command {
        Command::InvertSelection => "Invert Selection",
        Command::SelectSubject => "Select Subject (basic)",
        Command::MaskRevealAll => "Add Mask: Reveal All",
        Command::MaskInvert => "Invert Mask",
        other => other.label(),
    }
}

/// The context for the document and layer that are active now.
pub fn context(app: &PhotogonApp) -> Context {
    let Some(tab) = app.tab() else {
        return Context::Document;
    };
    if photogon_core::select::bounds(&tab.doc).is_some() {
        return Context::Selection;
    }
    match tab.doc.active_layer().map(|l| &l.props.kind) {
        Some(LayerKind::Text(_)) => Context::Text,
        Some(LayerKind::Shape(_)) => Context::Shape,
        Some(LayerKind::Smart(_)) => Context::Smart,
        Some(LayerKind::Group { .. }) => Context::Group,
        Some(LayerKind::Adjustment(_) | LayerKind::Fill(_)) => Context::Adjustment,
        Some(LayerKind::Raster) => Context::Pixels,
        None => Context::Document,
    }
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    if app.tab().is_none() {
        return;
    }
    let context = context(app);
    ui.separator();
    ui.weak(format!("Quick Actions: {}", context.title()));
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        for &command in context.actions() {
            let enabled = command.enabled(app);
            let name = app.plain_name(name(command), crate::models::helps(command));
            let button = Button::new(name);
            if ui.add_enabled(enabled, button).clicked() {
                app.run(&ctx, command);
            }
        }
    });
    if context == Context::Document {
        ui.weak("Rulers and grids");
        ui.horizontal_wrapped(|ui| {
            for command in [Command::ViewRulers, Command::ViewGuides, Command::ViewGrid] {
                let mut on = is_on(command, &app.settings.guides).unwrap_or(false);
                if ui.checkbox(&mut on, command.label()).clicked() {
                    app.run(&ctx, command);
                }
            }
        });
    }
}
