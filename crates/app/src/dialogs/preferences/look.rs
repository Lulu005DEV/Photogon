//! The color theme and the highlight.

use egui::{Context, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};

use super::rows::choice;
use crate::app::PhotogonApp;
use crate::theme::{self, Highlight, Shade};

/// The four themes as squares of their own gray.
fn squares(ui: &mut Ui, value: &mut Shade) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Color Theme");
        for (shade, name) in Shade::ALL {
            let (rect, response) = ui.allocate_exact_size(vec2(26.0, 20.0), Sense::click());
            let on = *value == shade;
            let name = format!("{name} theme");
            response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, &name));
            let painter = ui.painter();
            painter.rect_filled(rect, theme::CORNER_SMALL, theme::sample(shade));
            let edge = if on {
                Stroke::new(2.0, theme::accent())
            } else {
                Stroke::new(1.0, theme::edge())
            };
            painter.rect_stroke(rect, theme::CORNER_SMALL, edge, StrokeKind::Outside);
            if response.on_hover_text(name).clicked() && !on {
                *value = shade;
                changed = true;
            }
        }
    });
    changed
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, ui: &mut Ui) {
    let look = &mut app.settings.look;
    let before = look.clone();
    squares(ui, &mut look.theme);
    choice(ui, "Highlight Color", &mut look.highlight, &Highlight::ALL);
    if *look != before {
        look.apply(ctx);
    }
}
