//! The small dialogs of the Paths panel: naming a path, making a selection
//! from one, a path from a selection, and stroking.

use egui::{ComboBox, Context, DragValue, TextEdit, Ui};
use photogon_core::doc::PenPath;
use photogon_core::select::SelectOp;

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::tools::path_actions::{self, StrokeWith};

pub enum PathDialog {
    /// Names path `index`; the Work Path becomes a saved one.
    Save {
        index: usize,
        name: String,
    },
    Selection {
        path: PenPath,
        feather: f32,
        anti_alias: bool,
        op: SelectOp,
    },
    /// Make Work Path.
    Work {
        tolerance: f32,
    },
    Stroke {
        with: StrokeWith,
        pressure: bool,
    },
    /// Which saved path layout programs cut the picture out by.
    Clipping {
        names: Vec<(usize, String)>,
        chosen: Option<usize>,
        flatness: f32,
    },
}

/// The picker of the clipping path.
fn clipping(
    ui: &mut Ui,
    names: &[(usize, String)],
    chosen: &mut Option<usize>,
    flatness: &mut f32,
) {
    ui.horizontal(|ui| {
        let label = ui.label("Path");
        let name = |i: usize| names.iter().find(|n| n.0 == i).map(|n| n.1.as_str());
        ComboBox::from_id_salt("clipping-path")
            .width(180.0)
            .selected_text(chosen.and_then(name).unwrap_or("None"))
            .show_ui(ui, |ui| {
                ui.selectable_value(chosen, None, "None");
                for (i, name) in names {
                    ui.selectable_value(chosen, Some(*i), name);
                }
            })
            .response
            .labelled_by(label.id);
    });
    ui.horizontal(|ui| {
        let label = ui.label("Flatness");
        let drag = DragValue::new(flatness).range(0.0..=100.0).speed(0.05);
        ui.add_enabled(chosen.is_some(), drag.suffix(" device pixels"))
            .labelled_by(label.id)
            .on_hover_text(
                "How far the curves may be off when printed. 0 leaves it to the printer",
            );
    });
    ui.weak("Layout programs show only what lies inside. PSD, PSB, TIFF and JPEG files keep it.");
}

impl PathDialog {
    fn title(&self) -> &'static str {
        match self {
            Self::Save { .. } => "Save Path",
            Self::Selection { .. } => "Make Selection",
            Self::Work { .. } => "Make Work Path",
            Self::Stroke { .. } => "Stroke Path",
            Self::Clipping { .. } => "Clipping Path",
        }
    }

    fn body(&mut self, ui: &mut Ui, selected: bool) {
        match self {
            Self::Save { name, .. } => {
                ui.horizontal(|ui| {
                    let label = ui.label("Name");
                    ui.add(TextEdit::singleline(name).desired_width(220.0))
                        .labelled_by(label.id)
                        .request_focus();
                });
            }
            Self::Selection {
                feather,
                anti_alias,
                op,
                ..
            } => {
                ui.horizontal(|ui| {
                    let label = ui.label("Feather Radius");
                    let drag = DragValue::new(feather).range(0.0..=1000.0).suffix(" px");
                    ui.add(drag).labelled_by(label.id);
                });
                ui.checkbox(anti_alias, "Anti-aliased");
                ui.add_space(4.0);
                for (value, name) in [
                    (SelectOp::Replace, "New Selection"),
                    (SelectOp::Add, "Add to Selection"),
                    (SelectOp::Subtract, "Subtract from Selection"),
                    (SelectOp::Intersect, "Intersect with Selection"),
                ] {
                    ui.add_enabled_ui(selected || value == SelectOp::Replace, |ui| {
                        ui.radio_value(op, value, name);
                    });
                }
            }
            Self::Clipping {
                names,
                chosen,
                flatness,
            } => clipping(ui, names, chosen, flatness),
            Self::Work { tolerance } => {
                ui.horizontal(|ui| {
                    let label = ui.label("Tolerance");
                    let drag = DragValue::new(tolerance).range(0.5..=10.0).suffix(" px");
                    ui.add(drag.speed(0.05)).labelled_by(label.id);
                });
                ui.weak("How far the path may stray from the edge of the selection.");
            }
            Self::Stroke { with, pressure } => {
                ui.horizontal(|ui| {
                    let label = ui.label("Tool");
                    ComboBox::from_id_salt("stroke-with")
                        .selected_text(with.label())
                        .show_ui(ui, |ui| {
                            for w in StrokeWith::ALL {
                                ui.selectable_value(with, w, w.label());
                            }
                        })
                        .response
                        .labelled_by(label.id);
                });
                ui.add_enabled_ui(*with != StrokeWith::Line, |ui| {
                    ui.checkbox(pressure, "Simulate Pressure")
                        .on_hover_text("Thin at both ends, for brushes that follow pressure");
                });
            }
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut PathDialog) -> Outcome {
    let selected = app.tab().is_some_and(|t| t.doc.selection.is_some());
    let width = &mut app.tools.options.path_width;
    let choice = frame(ctx, d.title(), "OK", |ui| {
        d.body(ui, selected);
        if let PathDialog::Stroke {
            with: StrokeWith::Line,
            ..
        } = d
        {
            ui.horizontal(|ui| {
                let label = ui.label("Width");
                let drag = DragValue::new(width).range(0.5..=500.0).suffix(" px");
                ui.add(drag).labelled_by(label.id);
            });
        }
    });
    match choice {
        None => return Outcome::Keep,
        Some(false) => return Outcome::Close,
        Some(true) => {}
    }
    match d {
        PathDialog::Save { index, name } => path_actions::save(app, *index, name),
        PathDialog::Selection {
            path,
            feather,
            anti_alias,
            op,
        } => path_actions::select(app, path, *op, *feather, *anti_alias),
        PathDialog::Clipping {
            chosen, flatness, ..
        } => path_actions::set_clipping(app, *chosen, *flatness),
        PathDialog::Work { tolerance } => path_actions::from_selection(app, *tolerance),
        PathDialog::Stroke { with, pressure } => path_actions::stroke(app, *with, *pressure),
    }
    Outcome::Close
}
