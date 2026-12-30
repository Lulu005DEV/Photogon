//! The five gradient types as buttons, each with a little gradient of its
//! kind for a picture.

use egui::{
    Color32, ColorImage, Id, Image, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions,
    Ui, vec2,
};
use photogon_core::paint::gradient::GradientShape;

use crate::theme;

const SIDE: usize = 36;

/// Dark to light, as the type lays it out in a square.
fn picture(shape: GradientShape) -> ColorImage {
    let side = SIDE as f32;
    let mid = side / 2.0;
    let (a, b) = match shape {
        GradientShape::Linear => ((0.0, mid), (side, mid)),
        GradientShape::Reflected => ((mid, mid), (mid, 0.0)),
        _ => ((mid, mid), (side, mid)),
    };
    let bytes: Vec<u8> = (0..SIDE * SIDE)
        .flat_map(|i| {
            let p = ((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5);
            let v = 25.0 + 220.0 * shape.position(a, b, p);
            [v as u8, v as u8, v as u8, 255]
        })
        .collect();
    ColorImage::from_rgba_unmultiplied([SIDE, SIDE], &bytes)
}

fn texture(ui: &Ui, shape: GradientShape, name: &str) -> TextureHandle {
    let key = Id::unique("gradient-type").with(name);
    if let Some(t) = ui.data(|d| d.get_temp::<TextureHandle>(key)) {
        return t;
    }
    let t = ui
        .ctx()
        .load_texture("gradient-type", picture(shape), TextureOptions::LINEAR);
    ui.data_mut(|d| d.insert_temp(key, t.clone()));
    t
}

/// The five buttons; the chosen type has a bright edge.
pub fn buttons(ui: &mut Ui, chosen: &mut GradientShape) {
    ui.spacing_mut().item_spacing.x = 3.0;
    for (shape, name) in GradientShape::ALL {
        let on = *chosen == shape;
        let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
        let enabled = ui.is_enabled();
        let label = format!("{name} Gradient");
        response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, &label));
        let square = Rect::from_center_size(rect.center(), vec2(18.0, 18.0));
        let t = texture(ui, shape, name);
        Image::new((t.id(), square.size())).paint_at(ui, square);
        let edge = match (on, response.hovered()) {
            (true, _) => Stroke::new(2.0, theme::accent()),
            (false, true) => Stroke::new(1.0, Color32::WHITE),
            _ => Stroke::new(1.0, theme::border()),
        };
        ui.painter()
            .rect_stroke(square, 2.0, edge, StrokeKind::Outside);
        if response.on_hover_text(label).clicked() {
            *chosen = shape;
        }
    }
}
