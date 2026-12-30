//! The channels of a Multichannel picture, which are its layers: rows for the
//! Channels panel, and the commands that work on one of them.

use egui::{Color32, Ui, vec2};
use photogon_core::adjust::{self, Adjustment};
use photogon_core::doc::SheetInk;
use photogon_core::mode::ColorMode;
use photogon_core::tile::Pixels;
use photogon_core::{Document, LayerId};

use crate::commands::Command;
use crate::icons::{self, Icon};
use crate::session::Tab;

/// What the Layers panel says instead of a list.
pub const NOTE: &str =
    "A Multichannel picture has channels instead of layers. They are in the Channels panel.";

pub fn has(doc: &Document) -> bool {
    doc.info.mode == ColorMode::Multichannel
}

impl Tab {
    /// The channel of a Multichannel picture that is picked: its layer.
    pub fn chosen_sheet(&self) -> Option<LayerId> {
        if !has(&self.doc) || self.chosen_channel().is_some() {
            return None;
        }
        self.doc.active.filter(|id| self.doc.layer(*id).is_some())
    }

    fn pick_sheet(&mut self, id: LayerId) {
        self.channel = None;
        self.doc.active = Some(id);
        self.chosen = vec![id];
    }

    /// Shows one channel by itself, counted from the first.
    pub fn show_sheet(&mut self, index: Option<usize>) {
        let all = self.doc.root().to_vec();
        let only = index.and_then(|i| all.get(i).copied());
        if index.is_some() && only.is_none() {
            return;
        }
        self.edit("Channel Visibility", |doc| {
            for id in all {
                if let Some(l) = doc.layer_mut(id) {
                    l.props.visible = only.is_none_or(|o| o == id);
                }
            }
        });
        if let Some(id) = only {
            self.pick_sheet(id);
        }
    }

    /// Duplicate, Delete and Invert for the picked channel.
    pub fn run_on_sheet(&mut self, command: Command, id: LayerId) {
        match command {
            Command::ChannelDuplicate => {
                let made = self.edit("Duplicate Channel", |doc| doc.duplicate(id));
                if let Some(id) = made {
                    self.pick_sheet(id);
                }
            }
            Command::ChannelDelete if self.doc.root().len() > 1 => {
                self.edit("Delete Channel", |doc| doc.remove(id));
                if let Some(id) = self.doc.active.or(self.doc.root().first().copied()) {
                    self.pick_sheet(id);
                }
            }
            Command::ChannelInvert => {
                self.edit("Invert Channel", |doc| {
                    adjust::apply_to_layer(doc, id, &Adjustment::Invert)
                });
            }
            _ => {}
        }
    }

    /// A new, empty channel of its own ink.
    pub fn new_sheet(&mut self, name: Option<String>, ink: SheetInk) {
        let count = self.doc.root().len();
        let name = name.unwrap_or_else(|| format!("Spot Color {}", count + 1));
        let id = self.edit("New Spot Channel", |doc| {
            let mut pixels = Pixels::new(doc.store());
            let canvas = doc.canvas();
            pixels.write_rect(canvas, &vec![[1.0; 4]; canvas.area()]);
            doc.add_sheet(&name, ink, pixels)
        });
        self.pick_sheet(id);
    }
}

/// One row for each channel.
pub fn rows(tab: &mut Tab, ui: &mut Ui) {
    for id in tab.doc.root().to_vec() {
        row(tab, ui, id);
    }
}

fn row(tab: &mut Tab, ui: &mut Ui, id: LayerId) {
    let Some(layer) = tab.doc.layer(id) else {
        return;
    };
    let (name, visible) = (layer.props.name.clone(), layer.props.visible);
    let ink = layer.props.ink.unwrap_or_default().color;
    ui.horizontal(|ui| {
        let (icon, tip) = if visible {
            (Icon::Eye, format!("Hide {name}"))
        } else {
            (Icon::EyeOff, format!("Show {name}"))
        };
        if icons::button(ui, icon, &tip, false, 22.0).clicked() {
            tab.edit("Channel Visibility", |doc| {
                if let Some(l) = doc.layer_mut(id) {
                    l.props.visible = !visible;
                }
            });
        }
        let (rect, _) = ui.allocate_exact_size(vec2(10.0, 14.0), egui::Sense::hover());
        let swatch = Color32::from_rgb(ink[0], ink[1], ink[2]);
        ui.painter().rect_filled(rect, 2.0, swatch);
        let on = tab.chosen_sheet() == Some(id);
        let tip = "Painting, filters and adjustments change this channel";
        if ui.selectable_label(on, name).on_hover_text(tip).clicked() {
            tab.pick_sheet(id);
        }
    });
}
