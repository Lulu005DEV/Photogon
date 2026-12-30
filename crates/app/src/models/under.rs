//! The object under the pointer, and the veil that shows it.

use egui::{Color32, ColorImage, Painter, TextureHandle, TextureOptions, pos2};
use photogon_ai::Map;

use super::finder::Of;
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::theme;

/// The object under the pointer.
pub(super) struct Under {
    pub of: Of,
    pub map: Map,
    /// Width and height of the picture.
    pub size: (f32, f32),
    pub veil: Option<TextureHandle>,
}

impl Under {
    pub fn new(of: Of, map: Map, size: (f32, f32)) -> Self {
        Self {
            of,
            map,
            size,
            veil: None,
        }
    }

    pub fn has(&self, at: (f32, f32)) -> bool {
        has(&self.map, self.size, at)
    }

    /// The box around it, in pixels of the picture.
    pub fn bounds(&self) -> Option<[f32; 4]> {
        let a = self.map.area()?;
        let (x, y) = (
            self.size.0 / self.map.w as f32,
            self.size.1 / self.map.h as f32,
        );
        Some([
            a.x as f32 * x,
            a.y as f32 * y,
            (a.x + a.w) as f32 * x,
            (a.y + a.h) as f32 * y,
        ])
    }
}

/// Whether a map of a picture of this `size` holds a point of it.
pub(super) fn has(map: &Map, size: (f32, f32), (x, y): (f32, f32)) -> bool {
    let (w, h) = (map.w, map.h);
    let (u, v) = (x / size.0 * w as f32, y / size.1 * h as f32);
    let inside = u >= 0.0 && v >= 0.0 && u < w as f32 && v < h as f32;
    inside && map.data[v as usize * w + u as usize] > 0.5
}

impl PhotogonApp {
    pub(crate) fn draw_finder(&mut self, painter: &Painter, view: View) {
        let Some(found) = &mut self.models.finder.found else {
            return;
        };
        let (w, h) = found.size;
        let ctx = painter.ctx().clone();
        let veil = found.veil.get_or_insert_with(|| {
            ctx.load_texture("object finder", shade(&found.map), TextureOptions::LINEAR)
        });
        let all = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let corners = [pos2(0.0, 0.0), pos2(w, 0.0), pos2(w, h), pos2(0.0, h)];
        let mut mesh = egui::Mesh::with_texture(veil.id());
        let ends = [
            all.left_top(),
            all.right_top(),
            all.right_bottom(),
            all.left_bottom(),
        ];
        for (at, uv) in corners.into_iter().zip(ends) {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: view.to_screen(at),
                uv,
                color: Color32::WHITE,
            });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        painter.add(mesh);
    }
}

/// A veil over the object with a brighter rim.
fn shade(map: &Map) -> ColorImage {
    let (w, h) = (map.w, map.h);
    let on = |x: usize, y: usize| map.data[y.min(h - 1) * w + x.min(w - 1)];
    let (line, wash) = (theme::mark(), theme::accent_strong());
    let pixels = (0..w * h).map(|i| {
        let (x, y) = (i % w, i / w);
        let v = on(x, y);
        let around = [
            on(x + 1, y),
            on(x.saturating_sub(1), y),
            on(x, y + 1),
            on(x, y.saturating_sub(1)),
        ];
        let rim = v > 0.5 && around.iter().any(|v| *v <= 0.5);
        if rim {
            line
        } else {
            wash.gamma_multiply(v * 0.45)
        }
    });
    ColorImage::new([w, h], pixels.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_under_the_pointer_is_known_in_pixels() {
        let mut data = vec![0.0; 100];
        (3..6).for_each(|y| (2..4).for_each(|x| data[y * 10 + x] = 1.0));
        let under = Under {
            of: (1, 1),
            map: Map { w: 10, h: 10, data },
            size: (200.0, 100.0),
            veil: None,
        };
        assert!(under.has((45.0, 35.0)) && !under.has((85.0, 35.0)));
        assert!(!under.has((-5.0, 35.0)) && !under.has((45.0, 500.0)));
        assert_eq!(under.bounds(), Some([40.0, 30.0, 80.0, 60.0]));
    }
}
