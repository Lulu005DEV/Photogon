//! Fit Image: as large as fits in a box, keeping the proportions.

use std::collections::BTreeMap;

use egui::{Context, DragValue};
use photogon_core::automate::{Run, Step};
use photogon_core::doc::MAX_EDGE;

use crate::app::PhotogonApp;
use crate::dialogs::{Outcome, frame};

pub struct FitDialog {
    pub width: u32,
    pub height: u32,
    pub never_larger: bool,
}

impl FitDialog {
    pub fn for_app(app: &PhotogonApp) -> Self {
        let (width, height) = app
            .tab()
            .map_or((1024, 1024), |t| (t.doc.width, t.doc.height));
        Self {
            width,
            height,
            never_larger: false,
        }
    }
}

pub(in crate::dialogs) fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut FitDialog) -> Outcome {
    let choice = frame(ctx, "Fit Image", "OK", |ui| {
        ui.strong("Constrain Within");
        egui::Grid::new("fit").show(ui, |ui| {
            for (name, value) in [("Width", &mut d.width), ("Height", &mut d.height)] {
                let label = ui.label(name);
                ui.add(DragValue::new(value).range(1..=MAX_EDGE).suffix(" px"))
                    .labelled_by(label.id);
                ui.end_row();
            }
        });
        ui.checkbox(&mut d.never_larger, "Don't Enlarge");
    });
    if choice == Some(true) {
        let step = Step::Fit {
            width: d.width,
            height: d.height,
            enlarge: !d.never_larger,
        };
        app.record(step.clone());
        let fonts = app.fonts.clone();
        app.edit_job_try(ctx, "Fit Image", move |doc| {
            let vars = BTreeMap::new();
            step.run(
                doc,
                &Run {
                    fonts: &fonts.shared(),
                    vars: &vars,
                    cancel: None,
                },
            )
        });
        if let Some(tab) = app.tab_mut() {
            tab.view.fit_pending = true;
        }
    }
    choice.map_or(Outcome::Keep, |_| Outcome::Close)
}
