//! The source picker shared by Apply Image and Calculations.

use egui::{ComboBox, Ui};
use photogon_core::blend::BlendMode;
use photogon_core::calc::{Component, Operand, Source};
use photogon_core::doc::Document;

/// An operand plus the sources that existed when the dialog opened.
#[derive(Clone)]
pub struct Picker {
    pub operand: Operand,
    /// The parts of a picture in this mode.
    parts: Vec<(Component, &'static str)>,
    sources: Vec<(Source, String)>,
}

impl Picker {
    pub fn new(doc: &Document, source: Source) -> Self {
        let mut sources = vec![(Source::Merged, "Merged".to_owned())];
        let mut layers: Vec<_> = doc.layers().collect();
        layers.sort_by_key(|l| l.id.0);
        for l in layers {
            sources.push((Source::Layer(l.id), format!("Layer: {}", l.props.name)));
        }
        for c in doc.channels() {
            sources.push((Source::Channel(c.id), format!("Channel: {}", c.name)));
        }
        Self {
            operand: Operand::new(source, Component::Whole),
            parts: Component::list(&doc.info.mode),
            sources,
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, label: &str) {
        let o = &mut self.operand;
        let name = |s: Source| {
            self.sources
                .iter()
                .find(|c| c.0 == s)
                .map_or("(gone)", |c| c.1.as_str())
        };
        ui.horizontal(|ui| {
            ComboBox::from_id_salt((label, "source"))
                .selected_text(name(o.source))
                .show_ui(ui, |ui| {
                    for (s, n) in &self.sources {
                        ui.selectable_value(&mut o.source, *s, n);
                    }
                });
            // A channel has one component only.
            ui.add_enabled_ui(!matches!(o.source, Source::Channel(_)), |ui| {
                ComboBox::from_id_salt((label, "component"))
                    .selected_text(
                        self.parts
                            .iter()
                            .find(|p| p.0 == o.component)
                            .map_or("", |p| p.1),
                    )
                    .show_ui(ui, |ui| {
                        for (c, name) in &self.parts {
                            ui.selectable_value(&mut o.component, *c, *name);
                        }
                    });
            });
            ui.checkbox(&mut o.invert, "Invert");
        });
    }
}

pub fn blend_combo(ui: &mut Ui, id: &str, mode: &mut BlendMode) {
    ComboBox::from_id_salt(id)
        .selected_text(mode.label())
        .show_ui(ui, |ui| {
            crate::widgets::blend_modes(ui, mode, false);
        });
}
