//! The options bar of the shape tools.

use egui::{Button, ComboBox, DragValue, Ui};
use photogon_core::vector::live;

use super::Tool;
use super::shape_looks::{self, layer_spec};
use super::shape_menus::{arranging, arrowheads, operations, sizing};
use super::shape_options::DrawMode;
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::panels::vector::update_shape;

pub(super) fn mode(ui: &mut Ui, mode: &mut DrawMode, all: &[DrawMode]) {
    ComboBox::from_id_salt("shape-mode")
        .selected_text(mode.label())
        .width(64.0)
        .show_ui(ui, |ui| {
            for &m in all {
                ui.selectable_value(mode, m, m.label());
            }
        })
        .response
        .on_hover_text("What drawing makes: a shape layer, a path or pixels");
}

/// Width and height of the active shape.
fn size(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some((id, mut spec)) = layer_spec(app) else {
        return;
    };
    let Some(now) = live::numbers(&spec) else {
        return;
    };
    let key = egui::Id::NULL.with("shape-size-link");
    let mut link: bool = ui.data(|d| d.get_temp(key)).unwrap_or(false);
    let mut next = now;
    let field = |ui: &mut Ui, name: &str, v: &mut f64| {
        let label = ui.label(name);
        let drag = DragValue::new(v)
            .range(1.0..=100_000.0)
            .clamp_existing_to_range(false)
            .max_decimals(1)
            .suffix(" px");
        ui.add(drag).labelled_by(label.id).changed()
    };
    if field(ui, "W:", &mut next.w) && link {
        next.h = now.h * next.w / now.w.max(1e-6);
    }
    let tip = "Link width and height";
    if icons::button(ui, Icon::Link, tip, link, 22.0).clicked() {
        link = !link;
        ui.data_mut(|d| d.insert_temp(key, link));
    }
    if field(ui, "H:", &mut next.h) && link {
        next.w = now.w * next.h / now.h.max(1e-6);
    }
    if next != now {
        live::set_numbers(&mut spec, next);
        update_shape(app, id, spec);
    }
    ui.separator();
}

/// What only this tool has.
fn own(app: &mut PhotogonApp, ui: &mut Ui) {
    let tool = app.tools.current;
    if tool == Tool::CustomShape {
        return super::shape_custom::picker(app, ui);
    }
    let o = &mut app.tools.options.shape;
    if tool == Tool::Line {
        return arrowheads(ui, &mut o.arrows);
    }
    if tool == Tool::Polygon {
        ui.add(DragValue::new(&mut o.sides).range(3..=100).prefix("Sides "))
            .on_hover_text("Number of sides, or points of a star");
        let mut percent = o.star_ratio * 100.0;
        let drag = DragValue::new(&mut percent).range(5.0..=100.0).suffix(" %");
        if ui
            .add(drag.prefix("Star Ratio "))
            .on_hover_text("100 % is a polygon; less draws a star's points in")
            .changed()
        {
            o.star_ratio = percent / 100.0;
        }
        if o.star_ratio < 0.995 {
            ui.checkbox(&mut o.star_smooth, "Smooth Star Indents");
        }
    }
    if tool != Tool::Ellipse {
        let drag = DragValue::new(&mut o.radius).range(0.0..=5000.0);
        ui.add(drag.prefix("Radius ").suffix(" px"))
            .on_hover_text("Corner radius of new shapes");
    }
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let all = [DrawMode::Shape, DrawMode::Path, DrawMode::Pixels];
    mode(ui, &mut app.tools.options.shape.mode, &all);
    let now = app.tools.options.shape.mode;
    ui.separator();
    if now != DrawMode::Path {
        shape_looks::show(app, ui, app.tools.current == Tool::Line);
        ui.separator();
    }
    match now {
        DrawMode::Pixels => {
            let o = &mut app.tools.options.shape;
            super::bar::blend_mode(ui, &mut o.blend);
            super::bar::percent(ui, "Opacity", &mut o.opacity);
            ui.checkbox(&mut o.anti_alias, "Anti-alias");
        }
        DrawMode::Shape => {
            size(app, ui);
            operations(app, ui, now);
            arranging(app, ui);
        }
        DrawMode::Path => pen_actions(app, ui),
    }
    ui.separator();
    sizing(ui, &mut app.tools.options.shape);
    own(app, ui);
    if now != DrawMode::Pixels {
        ui.checkbox(&mut app.tools.options.shape.align_edges, "Align Edges")
            .on_hover_text("Puts new shapes on whole pixels");
    }
}

/// Path mode: what the current path can become, and how parts meet.
pub(super) fn pen_actions(app: &mut PhotogonApp, ui: &mut Ui) {
    use super::pen_view::{Action, run};
    let path = app
        .tab()
        .and_then(|t| app.tools.pen.current(t))
        .filter(|p| !p.is_empty());
    ui.label("Make:");
    for (action, name) in [
        (Action::Select, "Selection…"),
        (Action::Mask, "Mask"),
        (Action::Shape, "Shape"),
    ] {
        let tip = match action {
            Action::Select => "Make a selection from the path",
            Action::Mask => "Make a vector mask on the active layer from the path",
            _ => "Make a shape layer from the path",
        };
        let button = ui.add_enabled(path.is_some(), Button::new(name));
        if button.on_hover_text(tip).clicked()
            && let Some(path) = path.clone()
        {
            run(app, action, path);
        }
    }
    operations(app, ui, DrawMode::Path);
}
