//! Laying the tiles of the cache on the screen.

use egui::{Color32, Painter, Rect, pos2, vec2};
use photogon_core::TILE;

use super::cache::Cache;
use super::view::View;

impl Cache {
    pub fn draw(&self, painter: &Painter, view: View) {
        for (coord, tile) in &self.tiles {
            let (texture, size) = (&tile.texture, tile.size);
            let min = pos2((coord.x * TILE) as f32, (coord.y * TILE) as f32);
            // The last pixel of a reduced tile may be only part of one.
            let [w, h] = texture.resolution();
            let step = f32::from(1u8 << tile.level);
            let end = pos2(size.x / (w as f32 * step), size.y / (h as f32 * step));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), end);
            if !view.is_plain() {
                let corners = [
                    min,
                    min + vec2(size.x, 0.0),
                    min + size,
                    min + vec2(0.0, size.y),
                ]
                .map(|p| view.to_screen(p));
                if super::turned::visible(painter, &corners) {
                    let corners_uv = [
                        uv.left_top(),
                        uv.right_top(),
                        uv.right_bottom(),
                        uv.left_bottom(),
                    ];
                    super::turned::textured(painter, texture.id(), corners, corners_uv);
                }
                continue;
            }
            let rect = Rect::from_min_max(view.to_screen(min), view.to_screen(min + size));
            if rect.intersects(painter.clip_rect()) {
                painter.image(texture.id(), rect, uv, Color32::WHITE);
            }
        }
    }
}
