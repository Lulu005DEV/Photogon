//! While something is transformed the task bar holds OK and Cancel, and lies
//! under the box. It is there even if the bar is switched off otherwise.

use egui::{Area, Button, Frame, Id, Order, Rect, RichText, Ui, Vec2, vec2};

use super::place;
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::theme;
use crate::transforming;

/// OK stands out, since that is what one looks for.
fn ok(ui: &mut Ui) -> bool {
    let words = RichText::new("OK").color(theme::on_accent()).strong();
    let button = Button::new(words)
        .fill(theme::accent_strong())
        .min_size(vec2(52.0, 26.0));
    ui.add(button)
        .on_hover_text("Keep the transform (Enter)")
        .clicked()
}

fn choice(app: &mut PhotogonApp, ui: &mut Ui) {
    let picture = app.transform.as_ref().is_some_and(|s| !s.outline);
    // Gray, so that only OK has the color.
    let before = ui.visuals().selection.bg_fill;
    ui.visuals_mut().selection.bg_fill = theme::hover();
    for (on, name, tip) in [
        (
            true,
            "Picture",
            "The pixels inside the selection change, too",
        ),
        (
            false,
            "Outline only",
            "The selection changes, the picture stays as it is",
        ),
    ] {
        let entry = Button::selectable(picture == on, name).min_size(vec2(0.0, 26.0));
        if ui.add(entry).on_hover_text(tip).clicked() && picture != on {
            let ctx = ui.ctx().clone();
            transforming::take_picture(app, &ctx, on);
        }
    }
    ui.visuals_mut().selection.bg_fill = before;
    ui.separator();
}

pub(super) fn show(app: &mut PhotogonApp, ui: &Ui, view: View, area: Rect) {
    if app.tools.pressed || app.dialog.is_some() {
        return;
    }
    let Some(rect) = transforming::on_screen(app, view) else {
        return;
    };
    let ctx = ui.ctx().clone();
    let size_id = Id::NULL.with("finish-bar-size");
    let size: Vec2 = ctx
        .data(|d| d.get_temp(size_id))
        .unwrap_or(vec2(150.0, 40.0));
    // Clear of the handles and of the place where the box is turned.
    let at = place(rect.expand(16.0), size, area);
    let shown = Area::new(Id::NULL.with("finish-bar"))
        .order(Order::Middle)
        .fixed_pos(at)
        .constrain(false)
        .show(&ctx, |ui| {
            let frame = Frame::popup(ui.style()).inner_margin(vec2(5.0, 5.0));
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    if transforming::has_choice(app) {
                        choice(app, ui);
                    }
                    let ctx = ui.ctx().clone();
                    if ok(ui) {
                        transforming::apply(app, &ctx);
                    }
                    let no = Button::new("Cancel").min_size(vec2(60.0, 26.0));
                    let tip = "Leave everything as it was (Esc)";
                    if ui.add(no).on_hover_text(tip).clicked() {
                        transforming::cancel(app);
                    }
                });
            });
        });
    let now = shown.response.rect.size();
    if (now - size).length() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(size_id, now));
        ctx.request_repaint();
    }
}
