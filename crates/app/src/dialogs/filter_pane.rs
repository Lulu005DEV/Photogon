//! The small preview in a filter's dialog: a piece of the layer at 100%,
//! closer or further, with the filter on it. Holding the button down shows
//! it without the filter.

use egui::emath::GuiRounding;
use egui::{
    Color32, ColorImage, CursorIcon, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2, pos2,
    vec2,
};
use photogon_core::{Document, IRect, LayerId};

use crate::canvas::on_screen::Colors;
use crate::icons::{self, Icon};

/// The side of the square, in points.
const SIDE: f32 = 250.0;
const ZOOMS: [f32; 10] = [0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0];
/// The most pixels along a side that one picture reads.
const MOST: i32 = 2400;

/// What the picture was made from.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    /// Counts the previews that arrived; `None` for the picture before.
    result: Option<u64>,
    zoom: f32,
    center: (i32, i32),
}

pub struct FilterPane {
    pub zoom: f32,
    /// The middle of the view, in document pixels.
    pub center: Option<(f32, f32)>,
    /// How big it is, in points.
    pub size: Vec2,
    /// Shows the whole layer from the start.
    pub fit: bool,
    made: Option<(Key, TextureHandle, Rect)>,
}

impl Default for FilterPane {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            center: None,
            size: Vec2::splat(SIDE),
            fit: false,
            made: None,
        }
    }
}

/// The documents before and after, and which part of them is filtered.
pub struct Subject<'a> {
    pub before: &'a Document,
    pub after: &'a Document,
    /// How many results have arrived.
    pub count: u64,
    pub layer: LayerId,
    pub on_mask: bool,
    /// How the canvas shows it.
    pub colors: Colors,
}

/// The layer's own pixels, or its mask as grays, over white.
fn read(doc: &Document, s: &Subject, area: IRect) -> Option<ColorImage> {
    let layer = doc.layer(s.layer)?;
    let size = [area.w as usize, area.h as usize];
    let pixels: Vec<Color32> = if s.on_mask {
        let mask = layer.mask.as_ref()?;
        (0..area.area() as i32)
            .map(|i| Color32::from_gray(mask.get(area.x + i % area.w, area.y + i / area.w)))
            .collect()
    } else {
        // Empty parts show the checkerboard.
        let over = |(i, p): (usize, &[f32; 4])| {
            let (x, y) = (area.x + i as i32 % area.w, area.y + i as i32 / area.w);
            let under = if ((x >> 3) + (y >> 3)) & 1 == 0 {
                1.0
            } else {
                0.8
            };
            let c = |k: usize| {
                ((p[k] * p[3] + under * (1.0 - p[3])).clamp(0.0, 1.0) * 255.0 + 0.5) as u8
            };
            Color32::from_rgb(c(0), c(1), c(2))
        };
        let mut px = doc.layer_shown(layer, area);
        s.colors.apply(&mut px);
        px.iter().enumerate().map(over).collect()
    };
    Some(ColorImage::new(size, pixels))
}

impl FilterPane {
    /// Puts a point of the picture in the middle, as a click on the canvas
    /// does.
    pub fn aim(&mut self, x: f32, y: f32) {
        self.center = Some((x, y));
    }

    /// The part of the picture it shows.
    pub fn seen(&self) -> Option<IRect> {
        let at = self.made.as_ref()?.2;
        Some(IRect::from_corners(
            at.min.x as i32,
            at.min.y as i32,
            at.max.x as i32,
            at.max.y as i32,
        ))
    }

    /// Nothing was drawn yet.
    pub fn is_new(&self) -> bool {
        self.made.is_none()
    }

    pub fn show(&mut self, ui: &mut Ui, s: &Subject) {
        let (rect, response) = ui.allocate_exact_size(self.size, Sense::drag());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Image, true, "Preview of the filter")
        });
        let whole = (s.before.width as f32, s.before.height as f32);
        if std::mem::take(&mut self.fit) {
            let room = self.size * ui.ctx().pixels_per_point();
            let most = (room.x / whole.0).min(room.y / whole.1);
            let mut fits = ZOOMS.iter().copied().filter(|z| *z <= most.min(1.0));
            self.zoom = fits.next_back().unwrap_or(ZOOMS[0]);
        }
        let scale = self.zoom / ui.ctx().pixels_per_point();
        let mut center = self.center.unwrap_or((whole.0 / 2.0, whole.1 / 2.0));
        if response.dragged() {
            let by = response.drag_delta() / scale;
            center = (center.0 - by.x, center.1 - by.y);
        }
        let half = self.size / scale / 2.0;
        let hold = |c: f32, half: f32, side: f32| {
            let edge = half.min(side / 2.0);
            c.clamp(edge, side - edge)
        };
        center = (
            hold(center.0, half.x, whole.0),
            hold(center.1, half.y, whole.1),
        );
        self.center = Some(center);
        if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        let without = response.is_pointer_button_down_on();
        let key = Key {
            result: (!without).then_some(s.count),
            zoom: self.zoom,
            center: (center.0 as i32, center.1 as i32),
        };
        if self.made.as_ref().is_none_or(|m| m.0 != key) {
            self.renew(ui, s, key, half);
        }
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, crate::theme::surround());
        if let Some((_, texture, at)) = &self.made {
            let corner = rect.center() + vec2(at.min.x - center.0, at.min.y - center.1) * scale;
            let corner = corner.round_to_pixels(ui.ctx().pixels_per_point());
            let area = Rect::from_min_size(corner, at.size() * scale);
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(texture.id(), area, uv, Color32::WHITE);
        }
        self.buttons(ui);
    }

    fn renew(&mut self, ui: &Ui, s: &Subject, key: Key, half: Vec2) {
        let reach = |v: f32| (v.ceil() as i32 + 1).min(MOST);
        let (across, down) = (reach(half.x), reach(half.y));
        let (x, y) = key.center;
        let area = IRect::from_corners(x - across, y - down, x + across, y + down);
        let area = area.intersect(s.before.canvas());
        let doc = if key.result.is_some() {
            s.after
        } else {
            s.before
        };
        if area.is_empty() {
            return;
        }
        let Some(image) = read(doc, s, area) else {
            return;
        };
        let options = if key.zoom > 1.0 {
            TextureOptions::NEAREST
        } else {
            TextureOptions::LINEAR
        };
        let texture = ui.ctx().load_texture("filter-pane", image, options);
        let at = Rect::from_min_size(
            pos2(area.x as f32, area.y as f32),
            vec2(area.w as f32, area.h as f32),
        );
        self.made = Some((key, texture, at));
    }

    fn buttons(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add_space(self.size.x / 2.0 - 56.0);
            let at = ZOOMS.iter().position(|&z| z == self.zoom).unwrap_or(4);
            if icons::button(ui, Icon::Minus, "Preview smaller", false, 22.0).clicked() {
                self.zoom = ZOOMS[at.saturating_sub(1)];
            }
            ui.add_sized(
                [52.0, 20.0],
                egui::Label::new(format!("{}%", self.zoom * 100.0)),
            );
            if icons::button(ui, Icon::Plus, "Preview larger", false, 22.0).clicked() {
                self.zoom = ZOOMS[(at + 1).min(ZOOMS.len() - 1)];
            }
        });
    }
}
