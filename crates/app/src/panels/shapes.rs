//! The Shapes panel: custom shapes in folders. Drag one onto the picture to
//! make a shape layer, or click one to draw it with the Shape tool.

use egui::{
    CollapsingHeader, Color32, ColorImage, CursorIcon, Id, Image, LayerId as UiLayer, Order, Rect,
    Sense, TextureHandle, TextureOptions, Ui, vec2,
};
use photogon_core::composite::flatten;
use photogon_core::doc::{LayerKind, ShapeKind, ShapeSpec};
use photogon_core::vector::custom::CustomShape;
use photogon_core::vector::render_shape_in;
use photogon_core::{Document, Layer, Pixels};

use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::icons::{self, Icon};
use crate::theme;
use crate::tools::{Tool, shape_stamp};

const CELL: f32 = 44.0;
const PIXELS: u32 = 72;

/// The pictures drawn so far, with the shape each was drawn from.
#[derive(Default)]
pub struct ShapesPanel {
    pictures: Vec<(CustomShape, TextureHandle)>,
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let all: Vec<CustomShape> = app.shapes.all().cloned().collect();
    let (starters, own): (Vec<_>, Vec<_>) = all
        .into_iter()
        .partition(|s| app.shapes.is_starter(&s.name));
    for (folder, list) in [("Starter Shapes", starters), ("My Shapes", own)] {
        if list.is_empty() {
            continue;
        }
        CollapsingHeader::new(folder)
            .default_open(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                ui.horizontal_wrapped(|ui| list.iter().for_each(|s| cell(app, ui, s)));
            });
    }
    ui.separator();
    footer(app, ui);
    ui.weak("Drag a shape onto the picture.");
}

fn cell(app: &mut PhotogonApp, ui: &mut Ui, shape: &CustomShape) {
    let texture = picture(app, ui, shape);
    let (rect, response) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::click_and_drag());
    let name = format!("Shape {}", shape.name);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let o = &app.tools.options.shape;
    let on = app.tools.current == Tool::CustomShape && o.custom == shape.name;
    let fill = match (on, response.hovered()) {
        (true, _) => theme::accent_deep(),
        (false, true) => theme::hover(),
        _ => Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    Image::new((texture.id(), vec2(36.0, 36.0))).paint_at(ui, rect.shrink(4.0));
    let response = response.on_hover_text(&shape.name);
    if response.clicked() {
        app.tools.select(Tool::CustomShape);
        app.tools.options.shape.custom = shape.name.clone();
    }
    let Some(at) = ui.ctx().pointer_latest_pos() else {
        return;
    };
    if response.dragged() {
        // The shape follows the pointer until it is let go.
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        let layer = UiLayer::new(Order::Tooltip, Id::unique("shape-ghost"));
        let ghost = Rect::from_center_size(at, vec2(48.0, 48.0));
        ui.ctx().layer_painter(layer).image(
            texture.id(),
            ghost,
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::from_white_alpha(170),
        );
    }
    // Not on a panel or window that lies over the picture.
    let top = ui.ctx().layer_id_at(at);
    let bare = top.is_none_or(|l| l.order == Order::Background);
    let over_picture = bare && app.workspace.geometry.canvas.contains(at);
    if response.drag_stopped()
        && over_picture
        && let Some(view) = app.tab().map(|t| t.view)
    {
        let spot = view.to_doc(at);
        shape_stamp::stamp(app, &shape.name, (spot.x, spot.y));
    }
}

pub fn picture(app: &mut PhotogonApp, ui: &Ui, shape: &CustomShape) -> TextureHandle {
    let kept = &mut app.workspace.shapes.pictures;
    if let Some((_, texture)) = kept.iter().find(|(s, _)| s == shape) {
        return texture.clone();
    }
    let room = PIXELS as f32 - 6.0;
    let (w, h) = if shape.aspect >= 1.0 {
        (room, room / shape.aspect)
    } else {
        (room * shape.aspect, room)
    };
    let corner = |size: f32| f64::from((PIXELS as f32 - size) / 2.0);
    let spec = ShapeSpec {
        kind: ShapeKind::Custom {
            commands: shape.commands.clone(),
        },
        fill: Some([217, 219, 225, 255]),
        width: w,
        height: h,
        transform: [1.0, 0.0, 0.0, 1.0, corner(w), corner(h)],
        ..ShapeSpec::default()
    };
    let mut doc = Document::new(PIXELS, PIXELS, None);
    let pixels = Pixels::from_u8(render_shape_in(&spec, &[]), doc.depth);
    let kind = LayerKind::Shape(Box::new(spec));
    let mut layer = Layer::new(doc.allocate_id(), "Shape", kind);
    layer.pixels = pixels;
    doc.insert_top(layer);
    let size = [PIXELS as usize; 2];
    let image = ColorImage::from_rgba_unmultiplied(size, &flatten(&doc).concat());
    let texture = ui
        .ctx()
        .load_texture("shape", image, TextureOptions::LINEAR);
    kept.retain(|(s, _)| s.name != shape.name);
    kept.push((shape.clone(), texture.clone()));
    texture
}

/// The shape chosen for the Shape tool, if it is one of yours.
pub fn mine(app: &PhotogonApp) -> Option<String> {
    let name = &app.tools.options.shape.custom;
    let own = app.shapes.find(name).is_some() && !app.shapes.is_starter(name);
    own.then(|| name.clone())
}

pub fn delete(app: &mut PhotogonApp, name: &str) {
    app.shapes.remove(name);
    if let Some(first) = app.shapes.all().next() {
        app.tools.options.shape.custom = first.name.clone();
    }
    app.status = app
        .shapes
        .write()
        .unwrap_or_else(|| format!("Shape {name} deleted."));
}

fn footer(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        let define = Command::DefineCustomShape;
        ui.add_enabled_ui(define.enabled(app), |ui| {
            if icons::button(ui, Icon::Plus, define.label(), false, 24.0).clicked() {
                app.run(&ctx, define);
            }
        });
        let own = mine(app);
        ui.add_enabled_ui(own.is_some(), |ui| {
            if icons::button(ui, Icon::Trash, "Delete Shape", false, 24.0).clicked()
                && let Some(name) = own
            {
                delete(app, &name);
            }
        });
    });
}
