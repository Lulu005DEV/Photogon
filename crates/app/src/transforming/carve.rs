//! Content-Aware Scale: the box of Free Transform, with which the picture is
//! carved instead of stretched.

use egui::{ComboBox, DragValue, Ui};
use photogon_core::IRect;
use photogon_core::transform::Carving;

use super::{Mode, Only, Session, refresh};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};

/// Starts it on the active layer, or on what is selected of it.
pub fn begin(app: &mut PhotogonApp) {
    super::begin_with(app, Mode::Free, false);
    if let Some(s) = &mut app.transform {
        s.carve = Some(Carving::default());
        s.only = Only::Scale;
    }
}

impl Session {
    /// The box as whole pixels; a side pulled through the other one counts
    /// as pulled the other way.
    pub(super) fn target(&self) -> IRect {
        let half = self.size() / 2.0 * self.params.scale.abs();
        let (a, b) = (self.params.center - half, self.params.center + half);
        let (x, y) = (a.x.round() as i32, a.y.round() as i32);
        IRect::new(
            x,
            y,
            (b.x.round() as i32 - x).max(2),
            (b.y.round() as i32 - y).max(2),
        )
    }
}

/// Amount, Protect and the button for skin.
pub(super) fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let channels: Vec<_> = app
        .tab()
        .map(|t| t.doc.channels().iter())
        .into_iter()
        .flatten()
        .map(|c| (c.id, c.name.clone()))
        .collect();
    let Some(how) = app.transform.as_mut().and_then(|s| s.carve.as_mut()) else {
        return;
    };
    let before = *how;
    ui.separator();
    let label = ui.label("Amount:");
    let mut percent = how.amount * 100.0;
    let field = DragValue::new(&mut percent).range(0.0..=100.0);
    ui.add(field.max_decimals(0).suffix("%"))
        .labelled_by(label.id)
        .on_hover_text("How much of the change spares what matters; the rest is plain scaling");
    how.amount = percent / 100.0;
    let label = ui.label("Protect:");
    let shown = channels.iter().find(|c| Some(c.0) == how.protect);
    ComboBox::from_id_salt("carve-protect")
        .selected_text(shown.map_or("None", |c| c.1.as_str()))
        .width(90.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut how.protect, None, "None");
            for (id, name) in &channels {
                ui.selectable_value(&mut how.protect, Some(*id), name);
            }
        })
        .response
        .labelled_by(label.id)
        .on_hover_text("The white parts of this channel keep their shape");
    if icons::button(ui, Icon::Person, "Protect skin tones", how.skin, 26.0).clicked() {
        how.skin = !how.skin;
    }
    if *how != before {
        refresh(app, &ctx);
    }
}
