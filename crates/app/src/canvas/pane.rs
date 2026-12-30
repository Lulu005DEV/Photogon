//! A picture shown in a pane or a window of its own, apart from the front
//! tab. It can be zoomed and panned (wheel, middle button, or dragging) but
//! not drawn on; clicking it is how a pane asks to become the one you work in.

use egui::{Align2, Color32, FontId, Id, Rect, Role, Sense, Ui, WidgetInfo, vec2};
use photogon_core::Document;

use super::cache::Cache;
use super::checker::Checker;
use super::picture;
use super::view::View;
use crate::settings::view::ViewPrefs;
use crate::{theme, tools::Tool};

/// Draws the picture in `rect` and returns true when it was clicked.
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    view: &mut View,
    cache: &Cache,
    doc: &Document,
    (checker, prefs): (&Checker, &ViewPrefs),
    (id, name): (Id, &str),
) -> bool {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let label = format!("{name} view");
    response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, &label));
    view.area = rect;
    view.pixels_per_point = ui.ctx().pixels_per_point();
    if view.fit_pending {
        view.fit(doc.width, doc.height);
    }
    let size = (doc.width, doc.height);
    let how = (prefs, false, false);
    super::navigate::apply(ui, &response, view, Tool::Hand, size, how, false);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme::surround());
    let boards = picture::boards(doc);
    picture::paint(&painter, *view, checker, cache, (size, &boards));
    // A small tag, so two panes can be told apart.
    let galley = painter.layout_no_wrap(
        format!("{name}  {:.0}%", view.zoom * 100.0),
        FontId::proportional(12.0),
        Color32::WHITE,
    );
    let tag = Align2::LEFT_TOP.anchor_size(rect.min + vec2(8.0, 8.0), galley.size());
    let tag = tag.expand2(vec2(6.0, 3.0));
    painter.rect_filled(tag, 3.0, Color32::from_black_alpha(170));
    painter.galley(tag.min + vec2(6.0, 3.0), galley, Color32::WHITE);
    response.clicked()
}
