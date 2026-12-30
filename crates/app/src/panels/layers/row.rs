//! One line of the layer list. The whole line can be clicked and dragged; the
//! eye, the thumbnails, the name and the marks lie on top of it.

use egui::{Align, Layout, Rect, Response, Sense, Ui, UiBuilder, pos2, vec2};
use photogon_core::LayerId;
use photogon_core::doc::{LABEL_COLORS, Row};

use super::info::{Info, info};
use super::{cells, clicks, drag, eyes, marks};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::theme;

/// The width of the column of eyes.
pub(super) const EYES: f32 = 28.0;
/// How far a layer in a group moves in.
pub(super) const INDENT: f32 = 14.0;

/// Where a row was drawn.
pub(super) struct Place {
    pub row: Row,
    pub rect: Rect,
}

/// Draws a row. None when the layer is gone.
pub(super) fn show(
    app: &mut PhotogonApp,
    ui: &mut Ui,
    row: Row,
    rows: &[Row],
    picked: &[LayerId],
) -> Option<Place> {
    let info = info(app, ui, row)?;
    let height = (app.settings.panels.thumbs.points().1 + 8.0).max(24.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let place = Place { row, rect };
    if !ui.is_rect_visible(rect) {
        return Some(place);
    }
    let selected = picked.contains(&row.id);
    let body = Rect::from_min_max(pos2(rect.left() + EYES, rect.top()), rect.max);
    let back = ui.interact(
        body,
        ui.scope_id().with(("row", row.id.0)),
        Sense::click_and_drag(),
    );
    let label = format!("Row of {}", info.name);
    back.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &label));
    paint_back(ui, rect, body, info.label, selected, back.hovered());
    eyes::eye(app, ui, rect, row.id, &info);

    let mut inner = ui.new_child(
        UiBuilder::new()
            .id_salt(("row-parts", row.id.0))
            .max_rect(body.shrink2(vec2(4.0, 0.0)))
            .layout(Layout::right_to_left(Align::Center)),
    );
    inner.spacing_mut().item_spacing.x = 3.0;
    let mut all = back.clone();
    if let Some(r) = marks::show(app, &mut inner, row, &info) {
        all |= r;
    }
    let room = inner.available_rect_before_wrap();
    let mut left = ui.new_child(
        UiBuilder::new()
            .id_salt(("row-left", row.id.0))
            .max_rect(room)
            .layout(Layout::left_to_right(Align::Center)),
    );
    left.spacing_mut().item_spacing.x = 4.0;
    lead(app, &mut left, row, &info);
    if let Some(cells) = cells::show(app, &mut left, row, rows, &info, selected) {
        all |= cells;
    }
    let renaming = app.layer_panel.renaming.as_ref();
    if renaming.is_some_and(|r| r.0 == row.id) {
        drag::rename_field(app, &mut left, rows);
    } else {
        let name = name(&mut left, &info, selected);
        clicks::name(app, &name, row, &info);
        clicks::plain(app, ui, &name, row, rows);
        drag::start(app, &name, row.id, picked);
        all |= name;
    }
    clicks::plain(app, ui, &back, row, rows);
    clicks::blank(app, ui, &back, row, &info);
    drag::start(app, &back, row.id, picked);
    clicks::context_menu(app, &all, row, rows, picked);
    Some(place)
}

fn paint_back(ui: &Ui, rect: Rect, body: Rect, label: u8, selected: bool, hovered: bool) {
    let painter = ui.painter();
    if selected {
        painter.rect_filled(body, 0.0, theme::accent_deep().gamma_multiply(0.75));
    } else if hovered {
        painter.rect_filled(body, 0.0, theme::raised());
    }
    if let Some(&[r, g, b]) = LABEL_COLORS.get(usize::from(label)).filter(|_| label != 0) {
        let eyes = Rect::from_min_max(rect.min, pos2(body.left(), rect.bottom()));
        let color = egui::Color32::from_rgb(r, g, b).gamma_multiply(0.6);
        painter.rect_filled(eyes, 0.0, color);
    }
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    painter.hline(rect.x_range(), rect.bottom(), line);
    painter.vline(body.left(), rect.y_range(), line);
}

/// The indentation, the clipping arrow and the group arrow.
fn lead(app: &mut PhotogonApp, ui: &mut Ui, row: Row, info: &Info) {
    ui.add_space(row.depth as f32 * INDENT);
    if info.clipped {
        let (rect, _) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::hover());
        icons::paint(
            ui.painter(),
            rect.shrink(1.0),
            Icon::Clip,
            theme::text_dim(),
        );
    }
    let Some(open) = info.expanded else {
        return;
    };
    let arrow = if open { Icon::Down } else { Icon::Right };
    let tip = format!("Toggle {}", info.name);
    if icons::button(ui, arrow, &tip, false, 18.0).clicked() {
        let every = ui.input(|i| i.modifiers.alt);
        if let Some(tab) = app.tab_mut() {
            // Folding a group is view state, not an undo step.
            tab.doc.fold(row.id, !open, every);
        }
    }
}

/// The name, cut short when there is no room.
fn name(ui: &mut Ui, info: &Info, selected: bool) -> Response {
    let mut text = egui::RichText::new(&info.name);
    if info.background {
        text = text.italics();
    }
    let color = if selected {
        theme::text_strong()
    } else {
        theme::text()
    };
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        ui.available_width().max(8.0),
        egui::TextStyle::Body,
    );
    let size = vec2(galley.size().x.max(12.0), galley.size().y + 6.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let at = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    if info.base {
        let y = at.y + galley.size().y - 0.5;
        let across = egui::Rangef::new(at.x, at.x + galley.size().x);
        ui.painter().hline(across, y, egui::Stroke::new(1.0, color));
    }
    ui.painter()
        .galley_with_override_text_color(at, galley, color);
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &info.name));
    response.on_hover_text(info.size_tip())
}
