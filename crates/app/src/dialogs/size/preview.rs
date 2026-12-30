//! Image Size's preview: part of the result at 100%, or closer or further.

use egui::emath::GuiRounding;
use egui::{
    Color32, ColorImage, CursorIcon, Rect, Sense, TextureHandle, TextureOptions, Ui, pos2, vec2,
};
use photogon_core::composite::{flatten, render_look};
use photogon_core::transform::{Method, scale_image};
use photogon_core::{Document, IRect};

use crate::app::PhotogonApp;
use crate::canvas::on_screen::Colors;
use crate::icons::{self, Icon};

/// The side of the square, in points.
pub(super) const SIDE: f32 = 300.0;
/// Source pixels around the piece on show, for the kernels to look at.
const MARGIN: i32 = 12;
/// The most source pixels along a side that one preview reads.
const MOST: i32 = 3000;
const ZOOMS: [f32; 7] = [0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 8.0];

/// What the texture was made from.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    size: (u32, u32),
    method: Option<Method>,
    zoom: f32,
    center: (f32, f32),
}

pub(super) struct Preview {
    zoom: f32,
    /// The middle of the view, as a share of the picture.
    center: (f32, f32),
    made: Option<(Key, TextureHandle, Rect)>,
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            center: (0.5, 0.5),
            made: None,
        }
    }
}

/// The part of the result around the center, resampled from the part of the
/// picture it comes from. Returns it with its place in the result.
fn piece((doc, colors): (&Document, &Colors), key: Key, room: f32) -> Option<(ColorImage, Rect)> {
    let (w, h) = (key.size.0 as f32, key.size.1 as f32);
    let (sx, sy) = (w / doc.width as f32, h / doc.height as f32);
    let half = room / key.zoom / 2.0;
    let (cx, cy) = (key.center.0 * w, key.center.1 * h);
    let least = |v: f32| v.floor() as i32;
    let from = IRect::from_corners(
        least((cx - half) / sx) - MARGIN,
        least((cy - half) / sy) - MARGIN,
        least((cx + half) / sx) + MARGIN,
        least((cy + half) / sy) + MARGIN,
    )
    .intersect(doc.canvas());
    let from = IRect::new(from.x, from.y, from.w.min(MOST), from.h.min(MOST));
    if from.is_empty() {
        return None;
    }
    let mut part = Document::new(from.w as u32, from.h as u32, None);
    let pixels = render_look(doc, from);
    let layer = part.active_layer_mut()?;
    layer.write_canvas(IRect::new(0, 0, from.w, from.h), &pixels);
    let to = |v: i32, s: f32| ((v as f32 * s).round() as u32).max(1);
    if let Some(method) = key.method {
        // The piece holds no text, so no fonts are needed.
        let mut fonts = photogon_core::text::FontLibrary::empty();
        let size = (to(from.w, sx), to(from.h, sy));
        scale_image(&mut part, size, method, false, &mut fonts);
    }
    let mut flat = flatten(&part);
    colors.bytes(&mut flat);
    let bytes: Vec<u8> = flat.into_iter().flatten().collect();
    let image =
        ColorImage::from_rgba_unmultiplied([part.width as usize, part.height as usize], &bytes);
    let at = Rect::from_min_size(
        pos2(from.x as f32 * sx, from.y as f32 * sy),
        vec2(part.width as f32, part.height as f32),
    );
    Some((image, at))
}

impl Preview {
    /// `method` is `None` while the pixels stay as they are.
    pub(super) fn show(
        &mut self,
        app: &PhotogonApp,
        ui: &mut Ui,
        size: (u32, u32),
        method: Option<Method>,
    ) {
        let (rect, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::drag());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Image, true, "Preview of the new size")
        });
        let ppp = ui.ctx().pixels_per_point();
        let scale = self.zoom / ppp;
        let whole = vec2(size.0 as f32, size.1 as f32);
        if response.dragged() {
            let by = response.drag_delta() / scale;
            self.center.0 -= by.x / whole.x.max(1.0);
            self.center.1 -= by.y / whole.y.max(1.0);
        }
        // The view stays on the picture.
        let hold = |c: f32, side: f32| {
            let half = (SIDE / scale / 2.0 / side.max(1.0)).min(0.5);
            c.clamp(half, 1.0 - half)
        };
        self.center = (hold(self.center.0, whole.x), hold(self.center.1, whole.y));
        if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        let key = Key {
            size,
            method,
            zoom: self.zoom,
            center: self.center,
        };
        self.renew(app, ui, key, ppp);
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, crate::theme::surround());
        if let Some((key, texture, at)) = &self.made {
            // While a new one is on its way the last one keeps its place.
            let now = vec2(key.size.0 as f32, key.size.1 as f32);
            let middle = vec2(self.center.0 * now.x, self.center.1 * now.y);
            let place = |p: egui::Pos2| rect.center() + (p.to_vec2() - middle) * scale;
            let corner = place(at.min).round_to_pixels(ui.ctx().pixels_per_point());
            let area = Rect::from_min_size(corner, at.size() * scale);
            painter.rect_filled(area, 0.0, Color32::WHITE);
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(texture.id(), area, uv, Color32::WHITE);
        }
        self.buttons(ui);
    }

    fn renew(&mut self, app: &PhotogonApp, ui: &Ui, key: Key, ppp: f32) {
        if self.made.as_ref().is_some_and(|m| m.0 == key) {
            return;
        }
        let Some(tab) = app.tab() else {
            return;
        };
        if let Some((image, at)) = piece((&tab.doc, &tab.colors()), key, SIDE * ppp) {
            let options = if key.zoom > 1.0 {
                TextureOptions::NEAREST
            } else {
                TextureOptions::LINEAR
            };
            let texture = ui.ctx().load_texture("size-preview", image, options);
            self.made = Some((key, texture, at));
        }
    }

    fn buttons(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let at = ZOOMS.iter().position(|&z| z == self.zoom).unwrap_or(2);
            if icons::button(ui, Icon::Minus, "Preview smaller", false, 22.0).clicked() {
                self.zoom = ZOOMS[at.saturating_sub(1)];
            }
            ui.label(format!("{}%", self.zoom * 100.0));
            if icons::button(ui, Icon::Plus, "Preview larger", false, 22.0).clicked() {
                self.zoom = ZOOMS[(at + 1).min(ZOOMS.len() - 1)];
            }
            ui.weak("Drag to move");
        });
    }
}
