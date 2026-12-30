//! A finished picture in a dialog, to look at closely: it fits the pane
//! until it is zoomed, and a drag moves it.

use egui::emath::GuiRounding;
use egui::{
    Color32, ColorImage, CursorIcon, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2, pos2,
    vec2,
};
use photogon_core::io::Rendered;

use crate::icons::{self, Icon};

const ZOOMS: [f32; 10] = [0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 8.0, 16.0];
/// The most pixels along a side that are sent to the screen at once.
const MOST: usize = 2048;

/// Which piece of which picture is on screen: its number, where it starts and
/// every how many pixels.
type Key = (u64, usize, usize, usize, usize, usize);

#[derive(Default)]
pub struct PicturePane {
    /// `None` fits the picture into the pane.
    zoom: Option<f32>,
    /// The middle of the view, as a share of the picture.
    center: Option<(f32, f32)>,
    made: Option<(Key, TextureHandle)>,
}

impl PicturePane {
    /// Draws the picture; `number` changes whenever the picture does.
    pub fn show(&mut self, ui: &mut Ui, size: Vec2, picture: Option<(&Rendered, u64)>, name: &str) {
        let (rect, response) = ui.allocate_exact_size(size, Sense::drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name));
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, crate::theme::surround());
        let Some((picture, number)) = picture else {
            let ring = Rect::from_center_size(rect.center(), Vec2::splat(28.0));
            crate::widgets::busy_in(ui, ring);
            self.buttons(ui, 1.0);
            return;
        };
        let ppp = ui.ctx().pixels_per_point();
        let whole = vec2(picture.width as f32, picture.height as f32) / ppp;
        let fit = (size.x / whole.x).min(size.y / whole.y).min(1.0);
        let zoom = self.zoom.unwrap_or(fit);
        let shown = whole * zoom;
        let mut center = self.center.unwrap_or((0.5, 0.5));
        if response.dragged() {
            let by = response.drag_delta();
            center = (center.0 - by.x / shown.x, center.1 - by.y / shown.y);
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        let hold = |c: f32, view: f32, side: f32| {
            let half = (view / side / 2.0).min(0.5);
            c.clamp(half, 1.0 - half)
        };
        center = (
            hold(center.0, size.x, shown.x),
            hold(center.1, size.y, shown.y),
        );
        self.center = Some(center);
        let left_top = rect.center() - vec2(center.0 * shown.x, center.1 * shown.y);
        let left_top = left_top.round_to_pixels(ui.ctx().pixels_per_point());
        let place = Rect::from_min_size(left_top, shown);
        self.checker(&painter, place.intersect(rect));
        self.piece(ui, &painter, picture, number, place, rect);
        self.buttons(ui, zoom);
    }

    fn checker(&self, painter: &egui::Painter, area: Rect) {
        let side = 8.0;
        painter.rect_filled(area, 0.0, Color32::from_gray(255));
        for y in 0..(area.height() / side).ceil() as i32 {
            for x in (y % 2..(area.width() / side).ceil() as i32).step_by(2) {
                let at = area.min + vec2(x as f32, y as f32) * side;
                let square = Rect::from_min_size(at, vec2(side, side)).intersect(area);
                painter.rect_filled(square, 0.0, Color32::from_gray(205));
            }
        }
    }

    /// Sends the part in view to the screen, thinned out if it is big.
    fn piece(
        &mut self,
        ui: &Ui,
        painter: &egui::Painter,
        picture: &Rendered,
        number: u64,
        place: Rect,
        view: Rect,
    ) {
        let (w, h) = (picture.width as usize, picture.height as usize);
        let seen = place.intersect(view);
        let share = |v: f32, from: f32, side: f32| ((v - from) / side).clamp(0.0, 1.0);
        let x0 = (share(seen.left(), place.left(), place.width()) * w as f32) as usize;
        let y0 = (share(seen.top(), place.top(), place.height()) * h as f32) as usize;
        let x1 = (share(seen.right(), place.left(), place.width()) * w as f32).ceil() as usize;
        let y1 = (share(seen.bottom(), place.top(), place.height()) * h as f32).ceil() as usize;
        let (cw, ch) = (x1.min(w) - x0.min(w), y1.min(h) - y0.min(h));
        if cw == 0 || ch == 0 {
            return;
        }
        // As sharp as the screen shows it, and no sharper.
        let dense = w as f32 / (place.width() * ui.ctx().pixels_per_point()).max(1.0);
        let step = (dense.floor() as usize)
            .max(cw.max(ch).div_ceil(MOST))
            .max(1);
        let key = (number, x0, y0, cw, ch, step);
        if self.made.as_ref().is_none_or(|m| m.0 != key) {
            let (tw, th) = (cw.div_ceil(step), ch.div_ceil(step));
            let mut pixels = Vec::with_capacity(tw * th);
            for y in 0..th {
                for x in 0..tw {
                    let at = (y0 + y * step) * w + x0 + x * step;
                    let [r, g, b, a] = picture.pixels.get(at).copied().unwrap_or([0; 4]);
                    pixels.push(Color32::from_rgba_unmultiplied(r, g, b, a));
                }
            }
            let options = if dense < 0.9 {
                TextureOptions::NEAREST
            } else {
                TextureOptions::LINEAR
            };
            let image = ColorImage::new([tw, th], pixels);
            let texture = ui.ctx().load_texture("picture-pane", image, options);
            self.made = Some((key, texture));
        }
        if let Some((_, texture)) = &self.made {
            let scale = vec2(place.width() / w as f32, place.height() / h as f32);
            let covered = |n: usize| (n.div_ceil(step) * step) as f32;
            let area = Rect::from_min_size(
                place.min + vec2(x0 as f32, y0 as f32) * scale,
                vec2(covered(cw), covered(ch)) * scale,
            );
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(texture.id(), area, uv, Color32::WHITE);
        }
    }

    fn buttons(&mut self, ui: &mut Ui, zoom: f32) {
        ui.horizontal(|ui| {
            if icons::button(ui, Icon::Minus, "Zoom out", false, 22.0).clicked() {
                let next = ZOOMS.iter().rev().find(|&&z| z < zoom - 1e-3);
                self.zoom = Some(*next.unwrap_or(&ZOOMS[0]));
            }
            ui.label(format!("{:.0}%", zoom * 100.0));
            if icons::button(ui, Icon::Plus, "Zoom in", false, 22.0).clicked() {
                let next = ZOOMS.iter().find(|&&z| z > zoom + 1e-3);
                self.zoom = Some(*next.unwrap_or(&ZOOMS[ZOOMS.len() - 1]));
            }
            if ui.small_button("Fit").clicked() {
                self.zoom = None;
            }
            if ui.small_button("100%").clicked() {
                self.zoom = Some(1.0);
            }
        });
    }
}
