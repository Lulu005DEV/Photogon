//! Displace with a picture of your own as the map.

use std::path::Path;

use egui::{Context, DragValue, Ui};
use photogon_core::composite::flatten;
use photogon_core::doc::SmartWork;
use photogon_core::filter::window::{Displace, Large, Sheet};
use photogon_core::{LayerId, io};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::files::file_name;

pub struct DisplaceDialog {
    pub how: Displace,
    /// The name of the map, once there is one.
    pub name: Option<String>,
    edits: Option<(LayerId, usize)>,
    note: Option<String>,
}

impl Default for DisplaceDialog {
    fn default() -> Self {
        Self {
            how: Displace {
                across: 10.0,
                down: 10.0,
                stretch: true,
                wrap: false,
                map: Sheet::default(),
            },
            name: None,
            edits: None,
            note: None,
        }
    }
}

/// The first two channels of a picture.
fn map_of(path: &Path) -> Result<Sheet, String> {
    let doc = io::open(path).map_err(|e| e.to_string())?.doc;
    let px = flatten(&doc);
    let bytes = px.iter().flat_map(|p| [p[0], p[1]]).collect();
    Sheet::new(doc.width, doc.height, 2, bytes).ok_or_else(|| "it is empty".to_owned())
}

impl DisplaceDialog {
    /// The settings of a smart filter that is there already.
    pub fn again(how: Displace, layer: LayerId, i: usize) -> Self {
        Self {
            how,
            name: Some("Kept Map".to_owned()),
            edits: Some((layer, i)),
            note: None,
        }
    }

    pub fn load(&mut self, path: &Path) {
        match map_of(path) {
            Ok(map) => {
                self.how.map = map;
                (self.name, self.note) = (Some(file_name(path)), None);
            }
            Err(why) => self.note = Some(format!("{}: {why}", file_name(path))),
        }
    }

    fn body(&mut self, app: &mut PhotogonApp, ui: &mut Ui) {
        let h = &mut self.how;
        for (name, v) in [
            ("Horizontal Scale", &mut h.across),
            ("Vertical Scale", &mut h.down),
        ] {
            ui.horizontal(|ui| {
                let label = ui.label(name);
                let field = DragValue::new(v).range(-999.0..=999.0).max_decimals(0);
                ui.add(field.suffix("%")).labelled_by(label.id);
            });
        }
        ui.add_space(4.0);
        ui.strong("Displacement Map");
        ui.horizontal(|ui| {
            if ui.button("Choose…").clicked()
                && let Some(path) = app.picker.open(None)
            {
                self.load(&path);
            }
            ui.label(self.name.as_deref().unwrap_or("None yet"));
        });
        let h = &mut self.how;
        ui.radio_value(&mut h.stretch, true, "Stretch To Fit");
        ui.radio_value(&mut h.stretch, false, "Tile");
        ui.add_space(4.0);
        ui.strong("Undefined Areas");
        ui.radio_value(&mut h.wrap, true, "Wrap Around");
        ui.radio_value(&mut h.wrap, false, "Repeat Edge Pixels");
        ui.weak(
            "The red of the map moves pixels sideways, its green up and down. Middle gray moves \
             nothing.",
        );
        if let Some(note) = &self.note {
            ui.colored_label(ui.visuals().warn_fg_color, note);
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut DisplaceDialog) -> Outcome {
    match frame(ctx, "Displace", "OK", |ui| d.body(app, ui)) {
        Some(true) if d.name.is_none() => {
            d.note = Some("Choose a picture to be the map first.".to_owned());
            Outcome::Keep
        }
        Some(true) => {
            let work = SmartWork::from(Large::Displace(d.how.clone()));
            if let Some((layer, i)) = d.edits {
                app.edit_job(ctx, "Displace", move |doc| {
                    doc.edit_smart_filters(layer, |list| {
                        if let Some(f) = list.get_mut(i) {
                            f.work = work;
                        }
                    })
                });
            } else {
                app.record_work(&work);
                app.last_filter = Some(("Displace", work.clone()));
                app.edit_job(ctx, "Displace", move |doc| {
                    doc.active.is_some_and(|id| doc.apply_work(id, &work))
                });
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
