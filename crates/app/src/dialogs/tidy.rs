//! Layer > Tidy Layers (basic): names from what is on each layer, and empty
//! layers to remove, as a list to look through first. It goes by simple
//! rules, not by looking at the picture as a person would.

use egui::{Context, ScrollArea, TextEdit, Ui, vec2};
use photogon_core::doc::Rename;
use photogon_core::{Document, LayerId};

use super::{Outcome, frame_sized};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};

struct Name {
    of: Rename,
    on: bool,
}

pub struct Tidy {
    names: Vec<Name>,
    /// Layers with nothing on them, by name.
    empty: Vec<(LayerId, String, bool)>,
    /// Names that people gave are listed too.
    named: bool,
}

impl Tidy {
    pub fn new(doc: &Document) -> Self {
        let empty = doc.empty_layers();
        let names = doc.better_names().into_iter();
        let names = names.filter(|r| !empty.contains(&r.id));
        let name = |id| doc.layer(id).map(|l| l.props.name.clone());
        Self {
            names: names
                .map(|of| Name {
                    on: of.automatic,
                    of,
                })
                .collect(),
            empty: empty
                .iter()
                .filter_map(|&id| Some((id, name(id)?, true)))
                .collect(),
            named: false,
        }
    }

    fn count(&self) -> (usize, usize) {
        let names = self.names.iter().filter(|n| n.on && self.lists(n));
        (names.count(), self.empty.iter().filter(|e| e.2).count())
    }

    fn lists(&self, n: &Name) -> bool {
        n.of.automatic || self.named
    }

    fn apply(&self, doc: &mut Document) {
        for n in self.names.iter().filter(|n| n.on && self.lists(n)) {
            let name = n.of.to.trim();
            if let Some(layer) = doc.layer_mut(n.of.id)
                && !name.is_empty()
            {
                name.clone_into(&mut layer.props.name);
            }
        }
        for (id, ..) in self.empty.iter().filter(|e| e.2) {
            doc.remove(*id);
        }
    }
}

fn names(ui: &mut Ui, d: &mut Tidy) {
    ui.strong("Rename");
    let named = d.names.iter().filter(|n| !n.of.automatic).count();
    if named > 0 {
        ui.checkbox(
            &mut d.named,
            format!("Also {named} that have names of their own"),
        );
    }
    let all = d.named;
    let mut shown = 0;
    for n in d.names.iter_mut().filter(|n| n.of.automatic || all) {
        shown += 1;
        ui.horizontal(|ui| {
            let from = n.of.from.clone();
            let label = egui::RichText::new(&from);
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(vec2(170.0, 20.0), left, |ui| {
                ui.set_min_width(170.0);
                ui.checkbox(&mut n.on, label);
            });
            icons::mark(ui, Icon::Right, 14.0);
            let field = TextEdit::singleline(&mut n.of.to).desired_width(210.0);
            let r = ui.add_enabled(n.on, field);
            let name = format!("New name of {from}");
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &name));
        });
    }
    if shown == 0 {
        ui.weak("Every layer has a name of its own.");
    }
}

fn empty(ui: &mut Ui, d: &mut Tidy) {
    ui.strong("Remove empty layers");
    for (_, name, on) in &mut d.empty {
        ui.checkbox(on, format!("Remove {name}"));
    }
    if d.empty.is_empty() {
        ui.weak("There are none.");
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut Tidy) -> Outcome {
    let choice = frame_sized(ctx, "Tidy Layers (basic)", "OK", 460.0, |ui| {
        ui.weak("Nothing changes until you press OK. It is one step to undo.");
        ui.add_space(6.0);
        ScrollArea::vertical()
            .max_height(380.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                names(ui, d);
                ui.add_space(8.0);
                empty(ui, d);
            });
    });
    match choice {
        Some(true) => {
            let (renamed, removed) = d.count();
            if let Some(tab) = app.tab_mut().filter(|_| renamed + removed > 0) {
                tab.edit("Tidy Layers", |doc| d.apply(doc));
                tab.chosen.clear();
                app.status = format!("Renamed {renamed} layer(s), removed {removed}.");
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
