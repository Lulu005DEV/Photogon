//! The New Layer dialog (Ctrl+Shift+N): name, colour label, blend mode, opacity.
//! The same dialog turns the Background into an ordinary layer and makes
//! groups.

use crate::widgets::Slider;
use egui::{ComboBox, Context, TextEdit};
use photogon_core::Layer;
use photogon_core::blend::BlendMode;
use photogon_core::doc::LABEL_NAMES;

use super::{Outcome, frame};
use crate::app::PhotogonApp;

/// What OK makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Makes {
    #[default]
    Layer,
    Group,
    /// A group of the picked layers.
    GroupOfLayers,
}

pub struct NewLayer {
    pub name: String,
    pub label: u8,
    pub blend: BlendMode,
    pub percent: f32,
    /// Layer from Background: OK converts the Background instead.
    pub from_background: bool,
    pub makes: Makes,
    /// Clip the new layer to the one below it.
    pub clip: bool,
}

impl NewLayer {
    /// Starts with the name a plain new layer would get.
    pub fn for_app(app: &PhotogonApp) -> Self {
        let name = app
            .tab()
            .map_or_else(|| "Layer".to_owned(), |t| t.doc.unique_name("Layer"));
        Self {
            name,
            label: 0,
            blend: BlendMode::Normal,
            percent: 100.0,
            from_background: false,
            makes: Makes::Layer,
            clip: false,
        }
    }

    pub fn group(app: &PhotogonApp, makes: Makes) -> Self {
        let tab = app.tab();
        Self {
            name: tab.map_or_else(|| "Group".to_owned(), |t| t.doc.unique_name("Group")),
            blend: BlendMode::PassThrough,
            makes,
            ..Self::for_app(app)
        }
    }

    /// Layer from Background, or a double-click on the Background.
    pub fn for_background() -> Self {
        Self {
            name: "Layer 0".into(),
            label: 0,
            blend: BlendMode::Normal,
            percent: 100.0,
            from_background: true,
            makes: Makes::Layer,
            clip: false,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut NewLayer) -> Outcome {
    let title = match dialog.makes {
        Makes::Layer => "New Layer",
        Makes::Group => "New Group",
        Makes::GroupOfLayers => "New Group from Layers",
    };
    let group = dialog.makes != Makes::Layer;
    let choice = frame(ctx, title, "OK", |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Name");
            let edit = TextEdit::singleline(&mut dialog.name).desired_width(200.0);
            ui.add(edit).labelled_by(label.id);
        });
        if !group && !dialog.from_background {
            ui.checkbox(&mut dialog.clip, "Clip to the Layer Below");
        }
        ui.horizontal(|ui| {
            ui.label("Color");
            let current = LABEL_NAMES[usize::from(dialog.label).min(7)];
            ComboBox::from_id_salt("new-layer-label")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for (i, name) in LABEL_NAMES.iter().enumerate() {
                        ui.selectable_value(&mut dialog.label, i as u8, *name);
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label("Mode");
            ComboBox::from_id_salt("new-layer-blend")
                .selected_text(dialog.blend.label())
                .show_ui(ui, |ui| {
                    crate::widgets::blend_modes(ui, &mut dialog.blend, group);
                });
        });
        ui.horizontal(|ui| {
            let label = ui.label("Opacity");
            let slider = Slider::new(&mut dialog.percent, 0.0..=100.0)
                .suffix("%")
                .fixed_decimals(0);
            ui.add(slider).labelled_by(label.id);
        });
    });
    match choice {
        Some(true) => {
            create(app, dialog);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

/// Adds the layer above the active one, as one undo step.
fn create(app: &mut PhotogonApp, dialog: &NewLayer) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let typed = dialog.name.trim().to_owned();
    if dialog.from_background {
        let name = if typed.is_empty() {
            "Layer 0".into()
        } else {
            typed
        };
        tab.edit("Layer from Background", |doc| {
            if let Some(layer) = doc
                .layer_from_background(&name)
                .and_then(|id| doc.layer_mut(id))
            {
                layer.props.blend = dialog.blend;
                layer.props.opacity = dialog.percent / 100.0;
                layer.props.label = dialog.label;
            }
        });
        return;
    }
    if dialog.makes != Makes::Layer {
        let targets = tab.targets();
        let label = match dialog.makes {
            Makes::Group => "New Group",
            _ => "Group Layers",
        };
        tab.edit(label, |doc| {
            let id = match dialog.makes {
                Makes::Group => Some(doc.new_group()),
                _ => doc.group_layers(&targets),
            };
            if let Some(layer) = id.and_then(|id| doc.layer_mut(id)) {
                if !typed.is_empty() {
                    layer.props.name = typed;
                }
                layer.props.blend = dialog.blend;
                layer.props.opacity = dialog.percent / 100.0;
                layer.props.label = dialog.label;
            }
        });
        return;
    }
    tab.edit("New Layer", |doc| {
        // A typed name is used as it is; only the default is numbered.
        let name = if typed.is_empty() {
            doc.unique_name("Layer")
        } else {
            typed
        };
        let mut layer = Layer::raster(doc.allocate_id(), name);
        layer.props.blend = dialog.blend;
        layer.props.opacity = dialog.percent / 100.0;
        layer.props.label = dialog.label;
        let id = doc.insert_above_active(layer);
        if dialog.clip {
            doc.toggle_clip(id);
        }
    });
}
