//! The rulers along the top and left of the picture. Dragging out of one
//! pulls a new guide off it; right-click chooses the unit.

use std::f32::consts::FRAC_PI_2;

use egui::epaint::TextShape;
use egui::{Align2, FontId, Id, Rect, Sense, Stroke, Ui, pos2, vec2};
use photogon_core::doc::{Guide, Orientation};

use super::guide_drag::Drag;
use super::ticks::{self, Size};
use super::view::View;
use crate::app::PhotogonApp;
use crate::theme;

/// How thick a ruler is, in points.
pub const SIZE: f32 = 18.0;

/// The picture area, with room left for the rulers when they are shown.
pub fn inner(outer: Rect, on: bool) -> Rect {
    if on {
        Rect::from_min_max(outer.min + vec2(SIZE, SIZE), outer.max)
    } else {
        outer
    }
}

fn strips(outer: Rect, area: Rect) -> (Rect, Rect) {
    let top = Rect::from_min_max(
        pos2(area.left(), outer.top()),
        pos2(area.right(), area.top()),
    );
    let left = Rect::from_min_max(
        pos2(outer.left(), area.top()),
        pos2(area.left(), area.bottom()),
    );
    (top, left)
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui, outer: Rect, view: View) {
    let (top, left) = strips(outer, view.area);
    let unit = app.settings.guides.ruler_unit;
    let dpi = app.tab().map_or(72.0, |t| f64::from(t.doc.info.dpi));
    let per_px = unit.per_pixel(dpi);
    let painter = ui.painter_at(outer);
    // Only the strips and the corner between them, never the picture.
    let corner = Rect::from_min_max(outer.min, view.area.min);
    for part in [top, left, corner] {
        painter.rect_filled(part, 0.0, theme::panel());
    }
    let ink = theme::text_dim();
    let font = FontId::proportional(9.0);
    let pts = view.scale();
    let (first, last) = {
        let a = view.to_doc(view.area.min);
        let b = view.to_doc(view.area.max);
        (a, b)
    };
    let line = Stroke::new(1.0, ink);
    for tick in ticks::ticks(first.x, last.x, per_px, pts) {
        let x = view.to_screen(pos2(tick.px, 0.0)).x;
        if x < top.left() || x > top.right() {
            continue;
        }
        let len = match tick.size {
            Size::Major => SIZE,
            Size::Mid => 9.0,
            Size::Minor => 5.0,
        };
        painter.line_segment([pos2(x, top.bottom() - len), pos2(x, top.bottom())], line);
        if tick.size == Size::Major {
            let text = ticks::label(tick.value, unit);
            painter.text(
                pos2(x + 2.0, top.top() + 1.0),
                Align2::LEFT_TOP,
                text,
                font.clone(),
                ink,
            );
        }
    }
    for tick in ticks::ticks(first.y, last.y, per_px, pts) {
        let y = view.to_screen(pos2(0.0, tick.px)).y;
        if y < left.top() || y > left.bottom() {
            continue;
        }
        let len = match tick.size {
            Size::Major => SIZE,
            Size::Mid => 9.0,
            Size::Minor => 5.0,
        };
        painter.line_segment([pos2(left.right() - len, y), pos2(left.right(), y)], line);
        if tick.size == Size::Major {
            let galley = painter.layout_no_wrap(ticks::label(tick.value, unit), font.clone(), ink);
            let at = pos2(left.left() + 1.0, y + 2.0 + galley.size().x);
            painter.add(TextShape::new(at, galley, ink).with_angle(-FRAC_PI_2));
        }
    }
    // Where the pointer is, on both rulers.
    if let Some(p) = ui
        .input(|i| i.pointer.latest_pos())
        .filter(|p| view.area.contains(*p))
    {
        let mark = Stroke::new(1.0, theme::accent());
        painter.line_segment([pos2(p.x, top.top()), pos2(p.x, top.bottom())], mark);
        painter.line_segment([pos2(left.left(), p.y), pos2(left.right(), p.y)], mark);
    }
    painter.rect_stroke(
        top,
        0.0,
        Stroke::new(1.0, theme::border()),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        left,
        0.0,
        Stroke::new(1.0, theme::border()),
        egui::StrokeKind::Inside,
    );
    interact(app, ui, view, top, Orientation::Horizontal);
    interact(app, ui, view, left, Orientation::Vertical);
}

/// A drag out of a ruler makes a guide along it.
fn interact(app: &mut PhotogonApp, ui: &mut Ui, view: View, strip: Rect, along: Orientation) {
    let id = Id::NULL.with(("photogon-ruler", along as u8));
    let response = ui.interact(strip, id, Sense::click_and_drag());
    response.widget_info(|| {
        let name = match along {
            Orientation::Horizontal => "Horizontal ruler",
            Orientation::Vertical => "Vertical ruler",
        };
        egui::WidgetInfo::labeled(egui::Role::Slider, true, name)
    });
    let unit_menu = |app: &mut PhotogonApp, ui: &mut Ui| {
        for unit in photogon_core::units::Unit::ALL {
            let on = app.settings.guides.ruler_unit == unit;
            if ui.selectable_label(on, unit.label()).clicked() {
                app.settings.guides.ruler_unit = unit;
                ui.close();
            }
        }
    };
    response.context_menu(|ui| unit_menu(app, ui));
    if response.dragged()
        && let Some(p) = ui.input(|i| i.pointer.latest_pos())
    {
        let d = view.to_doc(p);
        let at = match along {
            Orientation::Horizontal => d.y,
            Orientation::Vertical => d.x,
        };
        app.workspace.guide_drag = Some(Drag {
            orientation: along,
            at: at.round(),
            index: None,
        });
    }
    if response.drag_stopped() {
        let drag = app
            .workspace
            .guide_drag
            .take()
            .filter(|d| d.index.is_none());
        let inside = ui
            .input(|i| i.pointer.latest_pos())
            .is_some_and(|p| view.area.contains(p));
        if let (Some(drag), true) = (drag, inside) {
            app.settings.guides.show_guides = true;
            app.settings.guides.extras = true;
            let guide = Guide {
                orientation: drag.orientation,
                at: drag.at,
            };
            if let Some(tab) = app.tab_mut() {
                tab.edit("New Guide", |doc| doc.extras.marks.add_guide(guide));
            }
        }
    }
}
