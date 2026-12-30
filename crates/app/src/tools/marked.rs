//! What the Remove tool and the Spot Healing Brush are to take away. The
//! painted mark stays while they work, and strokes of Remove can be gathered
//! until Enter.

use egui::{Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions, pos2};
use photogon_core::tile::tiles_in;
use photogon_core::{IRect, LayerId, Plane};

use super::Tool;
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// The veil is never larger than this many pixels a side.
const SIDE: i32 = 1024;

pub struct Marked {
    tab: u64,
    pub layer: LayerId,
    /// How much of each pixel of the canvas is to go.
    pub cover: Plane<u8>,
    /// It is being taken away now.
    pub working: bool,
    veil: Option<(IRect, TextureHandle)>,
}

impl Marked {
    pub fn new(tab: u64, layer: LayerId, cover: Plane<u8>) -> Self {
        Self {
            tab,
            layer,
            cover,
            working: false,
            veil: None,
        }
    }

    /// Adds another stroke, or takes its part away again.
    pub fn join(&mut self, stroke: &Plane<u8>, add: bool) {
        self.veil = None;
        for coord in stroke.coords() {
            let Some(new) = stroke.tile(coord) else {
                continue;
            };
            let new = new.to_vec();
            for (old, new) in self.cover.tile_mut(coord).iter_mut().zip(new) {
                *old = if add {
                    (*old).max(new)
                } else {
                    (*old).min(255 - new)
                };
            }
        }
    }

    fn bounds(&self) -> IRect {
        let tiles = self.cover.coords().map(|c| c.rect());
        tiles.reduce(|a, b| a.union(b)).unwrap_or(IRect::EMPTY)
    }

    fn shade(&self, rect: IRect) -> ColorImage {
        let step = (rect.w.max(rect.h) + SIDE - 1) / SIDE;
        let step = step.max(1);
        let (w, h) = ((rect.w / step).max(1), (rect.h / step).max(1));
        let mut out = vec![Color32::TRANSPARENT; (w * h) as usize];
        for coord in tiles_in(rect) {
            let (Some(tile), part) = (self.cover.tile(coord), coord.rect()) else {
                continue;
            };
            for (i, v) in tile.iter().enumerate().filter(|(_, v)| **v > 0) {
                let (dx, dy) = (i as i32 % part.w, i as i32 / part.w);
                let (x, y) = ((part.x + dx - rect.x) / step, (part.y + dy - rect.y) / step);
                if x < w && y < h {
                    let a = (u16::from(*v) * 150 / 255) as u8;
                    out[(y * w + x) as usize] = Color32::from_rgba_unmultiplied(255, 40, 90, a);
                }
            }
        }
        ColorImage::new([w as usize, h as usize], out)
    }
}

/// Shows the mark. It goes once the work is done or given up.
pub fn draw(app: &mut PhotogonApp, painter: &Painter, view: View) {
    let (busy, here) = (app.jobs.is_busy(), app.tab().map(|t| t.id));
    let marked = &mut app.tools.marked;
    if marked.as_ref().is_some_and(|m| m.working && !busy) {
        *marked = None;
    }
    let Some(m) = marked.as_mut().filter(|m| Some(m.tab) == here) else {
        return;
    };
    if m.veil.is_none() {
        let rect = m.bounds();
        if rect.is_empty() {
            return;
        }
        let image = m.shade(rect);
        let texture = painter
            .ctx()
            .load_texture("marked", image, TextureOptions::LINEAR);
        m.veil = Some((rect, texture));
    }
    if let Some((r, texture)) = &m.veil {
        let at = |x: i32, y: i32| view.to_screen(pos2(x as f32, y as f32));
        let area = Rect::from_two_pos(at(r.x, r.y), at(r.right(), r.bottom()));
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(texture.id(), area, all, Color32::WHITE);
    }
}

/// Whether strokes wait for Enter.
pub fn waits(app: &PhotogonApp) -> bool {
    let marked = app.tools.marked.as_ref();
    app.tools.current == Tool::Remove && marked.is_some_and(|m| !m.working)
}

/// Takes away what was marked, or with `false` forgets it.
pub fn settle(app: &mut PhotogonApp, ctx: &Context, yes: bool) {
    if !waits(app) {
        return;
    }
    if yes {
        super::spot::take_away(app, ctx);
    } else {
        app.tools.marked = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strokes_are_gathered_and_can_be_taken_back() {
        let mut one = Plane::new(0u8);
        one.set(5, 5, 200);
        let mut two = Plane::new(0u8);
        two.set(300, 5, 255);
        let mut m = Marked::new(1, LayerId(1), one);
        m.join(&two, true);
        assert_eq!((m.cover.get(5, 5), m.cover.get(300, 5)), (200, 255));
        m.join(&two, false);
        assert_eq!((m.cover.get(5, 5), m.cover.get(300, 5)), (200, 0));
    }
}
