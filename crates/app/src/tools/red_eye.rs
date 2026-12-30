//! Red Eye: click on a red eye and the red is replaced by a dark pupil.

use egui::{Context, DragValue, Ui};
use photogon_core::paint::{can_paint, red_eye};

use super::{Phase, Pointer};
use crate::app::PhotogonApp;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct RedEyeOptions {
    /// Half the side of the square searched around the click, in pixels.
    pub pupil: i32,
    /// How much darker than neutral the pupil becomes, 0 to 1.
    pub darken: f32,
}

impl Default for RedEyeOptions {
    fn default() -> Self {
        Self {
            pupil: 24,
            darken: 0.5,
        }
    }
}

pub fn pointer(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    if p.phase != Phase::Press {
        return;
    }
    let options = app.tools.options.red_eye;
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let id = tab.doc.active.filter(|&id| can_paint(&tab.doc, id));
    let Some(id) = id.filter(|_| tab.mask_target().is_none() && !tab.proof.aids.quick_mask) else {
        app.notice("Red Eye needs a visible pixel layer, not a mask.");
        return;
    };
    let centre = (p.x.floor() as i32, p.y.floor() as i32);
    app.edit_job_missing(ctx, "Red Eye", "no red found there.", move |doc| {
        red_eye(doc, id, centre, options.pupil, options.darken).then(Vec::new)
    });
}

pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let options = &mut app.tools.options.red_eye;
    let label = ui.label("Pupil size");
    let size = DragValue::new(&mut options.pupil)
        .range(2..=400)
        .suffix(" px");
    ui.add(size).labelled_by(label.id);
    let label = ui.label("Darken");
    let mut percent = options.darken * 100.0;
    let darken = DragValue::new(&mut percent)
        .range(0.0..=100.0)
        .suffix("%")
        .max_decimals(0);
    if ui.add(darken).labelled_by(label.id).changed() {
        options.darken = percent / 100.0;
    }
    crate::widgets::hint(ui, "Click an eye. Finds red by color only.");
}
