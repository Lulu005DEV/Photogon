//! One small dialog that asks for a name, for everything a panel can save.

use egui::{Context, TextEdit};
use photogon_core::fill::library::NamedRamp;
use photogon_core::paint::preset::BrushPreset;

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::tools::gradient;

/// What the name is for.
#[derive(Clone, Debug, PartialEq)]
pub enum NameFor {
    Swatch,
    Gradient,
    Style,
    /// The current brush, kept in the folder typed below the name.
    Brush,
    RenameBrush(String),
    /// The folder a saved brush moves to.
    BrushFolder(String),
    Comp,
    RenameComp(u32),
    RenameAction(usize),
    /// The current path, kept as a custom shape.
    Shape,
}

pub struct NameDialog {
    pub what: NameFor,
    pub name: String,
    pub folder: String,
}

impl NameDialog {
    pub fn new(what: NameFor, name: &str) -> Self {
        Self {
            what,
            name: name.to_owned(),
            folder: String::new(),
        }
    }
}

fn title(what: &NameFor) -> &'static str {
    match what {
        NameFor::Swatch => "New Swatch",
        NameFor::Gradient => "New Gradient",
        NameFor::Style => "New Style",
        NameFor::Brush => "New Brush",
        NameFor::RenameBrush(_) => "Rename Brush",
        NameFor::BrushFolder(_) => "New Folder",
        NameFor::Comp => "New Layer Comp",
        NameFor::RenameComp(_) => "Rename Layer Comp",
        NameFor::RenameAction(_) => "Rename Action",
        NameFor::Shape => "Shape Name",
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut NameDialog) -> Outcome {
    let taken = app.name_taken(&d.what, d.name.trim());
    let choice = frame(ctx, title(&d.what), "OK", |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Name");
            let field = ui
                .add(TextEdit::singleline(&mut d.name).desired_width(220.0))
                .labelled_by(label.id);
            if d.what != NameFor::Brush || ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
        });
        if d.what == NameFor::Brush {
            ui.horizontal(|ui| {
                let label = ui.label("Folder");
                let hint = crate::brushes::LOOSE;
                ui.add(
                    TextEdit::singleline(&mut d.folder)
                        .desired_width(212.0)
                        .hint_text(hint),
                )
                .labelled_by(label.id);
            });
        }
        if taken {
            ui.weak("One with this name exists and will be replaced.");
        }
    });
    match choice {
        Some(true) if !d.name.trim().is_empty() => {
            app.keep_named(d);
            Outcome::Close
        }
        Some(true) | None => Outcome::Keep,
        Some(false) => Outcome::Close,
    }
}

impl PhotogonApp {
    pub fn ask_name(&mut self, what: NameFor, name: &str) {
        self.dialog = Some(super::Dialog::Name(NameDialog::new(what, name)));
    }

    fn name_taken(&self, what: &NameFor, name: &str) -> bool {
        match what {
            NameFor::Gradient => self.gradients.is_saved(name),
            NameFor::Style => self.settings.style_presets.iter().any(|p| p.name == name),
            NameFor::Brush => self.brushes.contains(name),
            NameFor::Shape => self.shapes.find(name).is_some(),
            NameFor::RenameBrush(old) => old != name && self.brushes.contains(name),
            _ => false,
        }
    }

    fn keep_named(&mut self, d: &NameDialog) {
        let name = d.name.trim().to_owned();
        let note = match &d.what {
            NameFor::Swatch => self.swatches.add(self.foreground, &name),
            NameFor::Gradient => self.gradients.add(NamedRamp {
                name,
                ramp: gradient::current(self).ramp,
            }),
            NameFor::Style => {
                let effects = self
                    .tab()
                    .and_then(|t| t.doc.active_layer())
                    .map(|l| l.props.effects.clone())
                    .unwrap_or_default();
                self.keep_style(name, effects)
            }
            NameFor::Brush => self.keep_brush(name, d.folder.trim()),
            NameFor::RenameBrush(old) => {
                let found = self.brushes.presets.iter().find(|p| p.name == *old);
                found.cloned().and_then(|p| {
                    self.brushes.remove(old);
                    self.brushes.add(BrushPreset { name, ..p })
                })
            }
            NameFor::BrushFolder(brush) => self.brushes.move_to(brush, &name),
            NameFor::Comp => {
                crate::panels::comps::add(self, &name);
                None
            }
            NameFor::RenameComp(id) => {
                if let Some(tab) = self.tab_mut() {
                    tab.edit("Rename Layer Comp", |doc| doc.rename_comp(*id, &name));
                }
                None
            }
            NameFor::Shape => {
                self.keep_custom_shape(&name);
                None
            }
            NameFor::RenameAction(i) => {
                if let Some(action) = self.settings.actions.get_mut(*i) {
                    action.name = name;
                }
                None
            }
        };
        if let Some(note) = note {
            self.status = note;
        }
    }

    /// Saves the current brush, with its pictures.
    pub fn keep_brush(&mut self, name: String, folder: &str) -> Option<String> {
        let images = self.tools.images.clone();
        let settings = self.tools.brush_mut().map(|b| *b)?;
        self.brushes.chosen = Some(name.clone());
        self.brushes.reveal = true;
        self.brushes.add(BrushPreset {
            name,
            folder: folder.to_owned(),
            settings,
            images,
            mixing: self.tools.mixing(),
        })
    }
}
