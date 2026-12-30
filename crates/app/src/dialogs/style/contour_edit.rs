//! The contour editor: the line on a grid with its points to drag, and the
//! contours you keep.

use egui::{
    Button, Color32, DragValue, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, vec2,
};
use photogon_core::doc::{CONTOUR_PRESETS, Contour};

use super::shelf::{Ask, Shelf};
use crate::theme;

const SIDE: f32 = 220.0;
/// How near a click has to be to a point to take it.
const NEAR: f32 = 9.0;

/// A contour drawn into `area`.
pub fn draw(ui: &Ui, area: Rect, value: &Contour, width: f32) {
    let edge = Stroke::new(1.0, theme::border());
    ui.painter()
        .rect(area, 1.0, theme::surround(), edge, StrokeKind::Inside);
    let inner = area.shrink(1.0);
    let ready = value.ready();
    let steps = inner.width() as usize;
    let line = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            inner.left_bottom() + vec2(t * inner.width(), -ready.eval(t) * inner.height())
        })
        .collect();
    let line = Shape::line(line, Stroke::new(width, theme::text()));
    ui.painter().add(line);
}

/// The editor itself. `name` tells one contour of a page from another.
pub fn show(ui: &mut Ui, name: &str, value: &mut Contour) {
    ui.set_width(SIDE);
    let key = ui.scope_id().with(("contour-point", name));
    let mut chosen: usize = ui.data(|d| d.get_temp(key)).unwrap_or(0);
    let grabbed = key.with("grabbed");
    let (area, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name} curve"))
    });
    draw(ui, area, value, 1.6);
    for i in 1..4 {
        let at = i as f32 / 4.0;
        let thin = Stroke::new(1.0, theme::border());
        let (x, y) = (area.left() + at * SIDE, area.top() + at * SIDE);
        ui.painter().vline(x, area.y_range(), thin);
        ui.painter().hline(area.x_range(), y, thin);
    }
    let place = |p: (f32, f32)| area.left_bottom() + vec2(p.0 * SIDE, -p.1 * SIDE);
    let value_at = |at: Pos2| {
        (
            ((at.x - area.left()) / SIDE).clamp(0.0, 1.0),
            ((area.bottom() - at.y) / SIDE).clamp(0.0, 1.0),
        )
    };
    let nearest = |c: &Contour, at: Pos2| {
        let far = |i: &usize| place(c.points[*i]).distance(at);
        let all = 0..c.points.len();
        all.min_by(|a, b| far(a).total_cmp(&far(b)))
            .filter(|i| far(i) < NEAR)
    };
    let at = response.interact_pointer_pos();
    let pressed = response.drag_started() || response.clicked();
    if let Some(at) = at.filter(|_| pressed) {
        // Where the button went down, not where the drag has got to by now.
        let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(at);
        chosen = nearest(value, start).unwrap_or_else(|| {
            let (x, y) = value_at(start);
            let i = value.insert(x);
            value.move_to(i, (x, y));
            i
        });
        ui.data_mut(|d| d.insert_temp(grabbed, true));
    }
    let holds = ui.data(|d| d.get_temp(grabbed)).unwrap_or(false);
    if let Some(at) = at.filter(|_| response.dragged() && holds) {
        value.move_to(chosen, value_at(at));
    }
    if response.drag_stopped() {
        let out = at.is_some_and(|p| !area.expand(24.0).contains(p));
        if out && value.remove(chosen) {
            chosen = chosen.saturating_sub(1);
        }
        ui.data_mut(|d| d.insert_temp(grabbed, false));
    }
    chosen = chosen.min(value.points.len().saturating_sub(1));
    for (i, p) in value.points.iter().enumerate() {
        let fill = if i == chosen {
            theme::accent()
        } else {
            Color32::WHITE
        };
        let edge = Stroke::new(1.0, Color32::BLACK);
        if value.is_smooth(i) {
            ui.painter().circle(place(*p), 4.0, fill, edge);
        } else {
            let square = Rect::from_center_size(place(*p), vec2(7.0, 7.0));
            ui.painter()
                .rect(square, 0.0, fill, edge, StrokeKind::Middle);
        }
    }
    numbers(ui, value, &mut chosen);
    ui.data_mut(|d| d.insert_temp(key, chosen));
    ui.separator();
    shelf(ui, name, value);
}

/// The chosen point in numbers, and whether the line has a corner there.
fn numbers(ui: &mut Ui, value: &mut Contour, chosen: &mut usize) {
    let Some(&(x, y)) = value.points.get(*chosen) else {
        return;
    };
    let field = |ui: &mut Ui, name: &str, v: f32| {
        let text = ui.label(name);
        let mut shown = v * 100.0;
        let drag = DragValue::new(&mut shown).range(0.0..=100.0).suffix("%");
        let changed = ui.add(drag.max_decimals(0)).labelled_by(text.id).changed();
        changed.then_some(shown / 100.0)
    };
    ui.horizontal(|ui| {
        let to = (field(ui, "Input", x), field(ui, "Output", y));
        if to != (None, None) {
            value.move_to(*chosen, (to.0.unwrap_or(x), to.1.unwrap_or(y)));
        }
    });
    ui.horizontal(|ui| {
        let inside = *chosen > 0 && *chosen + 1 < value.points.len();
        let mut corner = !value.is_smooth(*chosen);
        let tick = egui::Checkbox::new(&mut corner, "Corner");
        if ui.add_enabled(inside, tick).changed() {
            value.set_smooth(*chosen, !corner);
        }
        if ui
            .add_enabled(inside, Button::new("Delete Point"))
            .clicked()
        {
            value.remove(*chosen);
            *chosen -= 1;
        }
    });
}

/// The ready contours and yours, as pictures, and what can be done with them.
fn shelf(ui: &mut Ui, name: &str, value: &mut Contour) {
    let mut shelf = Shelf::of(ui.ctx());
    let mut gone = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        let ready = CONTOUR_PRESETS.iter().enumerate();
        let ready = ready.map(|(i, n)| ((*n).to_owned(), Contour::preset(i), false));
        let own = shelf.kept.iter();
        let own = own.map(|(n, c)| (n.clone(), c.clone(), true));
        for (label, c, mine) in ready.chain(own) {
            let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
            draw(ui, rect, &c, 1.0);
            let on = *value == c;
            response.widget_info(|| {
                let label = format!("Contour {label}");
                egui::WidgetInfo::selected(egui::Role::Button, true, on, label)
            });
            if on || response.hovered() {
                let edge = Stroke::new(1.5, theme::accent());
                ui.painter()
                    .rect_stroke(rect, 1.0, edge, StrokeKind::Inside);
            }
            if response.clicked() {
                *value = c;
            }
            if mine {
                response.context_menu(|ui| {
                    if ui.button("Delete Contour").clicked() {
                        gone = Some(label.clone());
                        ui.close();
                    }
                });
            }
            response.on_hover_text(label);
        }
    });
    let mut changed = gone.is_some();
    if let Some(gone) = gone {
        shelf.kept.retain(|c| c.0 != gone);
    }
    let key = ui.scope_id().with(("contour-name", name));
    let mut own: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    ui.horizontal(|ui| {
        let field = TextEdit::singleline(&mut own)
            .hint_text("Contour name")
            .desired_width(120.0);
        ui.add(field);
        let named = !own.trim().is_empty();
        if ui.add_enabled(named, Button::new("New")).clicked() {
            shelf.keep((own.trim().to_owned(), value.clone()));
            own.clear();
            changed = true;
        }
    });
    ui.data_mut(|d| d.insert_temp(key, own));
    ui.horizontal(|ui| {
        if ui.button("Load Contours…").clicked() {
            shelf.ask = Some(Ask::Load);
            changed = true;
        }
        let any = !shelf.kept.is_empty();
        if ui
            .add_enabled(any, Button::new("Save Contours…"))
            .on_hover_text("Writes all of yours to a contour file")
            .clicked()
        {
            shelf.ask = Some(Ask::Save);
            changed = true;
        }
    });
    if changed {
        shelf.put(ui.ctx());
    }
}
