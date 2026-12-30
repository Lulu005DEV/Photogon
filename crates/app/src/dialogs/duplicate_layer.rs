//! Duplicate Layer: the name of the copy, and which document it goes to.

use egui::{ComboBox, Context, TextEdit};
use photogon_core::{Document, LayerId};

use super::{Outcome, frame};
use crate::app::PhotogonApp;

/// Where the copy goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum To {
    Tab(u64),
    New,
}

pub struct DuplicateDialog {
    layers: Vec<LayerId>,
    from: u64,
    was: String,
    name: String,
    to: To,
    /// The name of a new document.
    title: String,
}

impl DuplicateDialog {
    /// For the layers picked in the current document.
    pub fn new(app: &PhotogonApp) -> Option<Self> {
        let tab = app.tab()?;
        let layers = tab.targets();
        let was = tab.doc.layer(*layers.first()?)?.props.name.clone();
        Some(Self {
            name: format!("{was} copy"),
            title: format!("{was} copy"),
            was,
            layers,
            from: tab.id,
            to: To::Tab(tab.id),
        })
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut DuplicateDialog) -> Outcome {
    let title = if d.layers.len() > 1 {
        "Duplicate Layers"
    } else {
        "Duplicate Layer"
    };
    let tabs: Vec<(u64, String)> = app.tabs.iter().map(|t| (t.id, t.name.clone())).collect();
    let choice = frame(ctx, title, "OK", |ui| {
        ui.weak(match d.layers.len() {
            1 => format!("Duplicate “{}”", d.was),
            n => format!("Duplicate {n} layers"),
        });
        if d.layers.len() == 1 {
            ui.horizontal(|ui| {
                let label = ui.label("As");
                let edit = TextEdit::singleline(&mut d.name).desired_width(220.0);
                ui.add(edit).labelled_by(label.id);
            });
        }
        ui.horizontal(|ui| {
            let label = ui.label("Document");
            let shown = match d.to {
                To::New => "New",
                To::Tab(id) => tabs.iter().find(|t| t.0 == id).map_or("", |t| &t.1),
            };
            ComboBox::from_id_salt("duplicate-to")
                .width(200.0)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (id, name) in &tabs {
                        ui.selectable_value(&mut d.to, To::Tab(*id), name);
                    }
                    ui.selectable_value(&mut d.to, To::New, "New");
                })
                .response
                .labelled_by(label.id);
        });
        if d.to == To::New {
            ui.horizontal(|ui| {
                let label = ui.label("Name");
                let edit = TextEdit::singleline(&mut d.title).desired_width(220.0);
                ui.add(edit).labelled_by(label.id);
            });
        }
    });
    match choice {
        Some(true) => {
            create(app, d);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn create(app: &mut PhotogonApp, d: &DuplicateDialog) {
    let name = d.name.trim();
    let name = (d.layers.len() == 1 && !name.is_empty()).then(|| name.to_owned());
    let rename = |doc: &mut Document, made: &[LayerId]| {
        if let (Some(name), Some(&id)) = (&name, made.first())
            && let Some(layer) = doc.layer_mut(id)
        {
            layer.props.name.clone_from(name);
        }
    };
    let Some(from) = app.tabs.iter_mut().find(|t| t.id == d.from) else {
        return;
    };
    if d.to == To::Tab(d.from) {
        let made = from.edit("Duplicate Layer", |doc| {
            let copies = d.layers.iter().filter_map(|&id| doc.duplicate(id));
            let made: Vec<LayerId> = copies.collect();
            rename(doc, &made);
            made
        });
        from.doc.active = made.last().copied().or(from.doc.active);
        from.chosen = made;
        return;
    }
    let Some(clip) = from.doc.copy_layers(&d.layers) else {
        return;
    };
    match d.to {
        To::Tab(id) => {
            let Some(at) = app.tabs.iter().position(|t| t.id == id) else {
                return;
            };
            let tab = &mut app.tabs[at];
            tab.chosen = tab.edit("Duplicate Layer", |doc| {
                let made = doc.paste_layers(&clip);
                rename(doc, &made);
                made
            });
            app.status = format!("Copied to “{}”.", app.tabs[at].name);
        }
        To::New => {
            let mut doc = Document::empty(from.doc.width, from.doc.height);
            doc.info = from.doc.info.clone();
            doc.depth = from.doc.depth;
            let made = doc.paste_layers(&clip);
            rename(&mut doc, &made);
            app.new_untitled(doc);
            if let Some(tab) = app.tab_mut()
                && !d.title.trim().is_empty()
            {
                tab.name = d.title.trim().to_owned();
            }
        }
    }
}
