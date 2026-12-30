//! GPU textures for the composited canvas, one per tile.

use std::collections::HashMap;
use std::time::Instant;

use egui::{Context, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode, vec2};
use photogon_core::cms::ViewSettings;
use photogon_core::{Document, IRect, TileCoord};

use super::renderer::Rendered;

/// Sharp pixels when zoomed in, smooth when zoomed out.
const SHARP: TextureOptions = TextureOptions {
    magnification: TextureFilter::Nearest,
    minification: TextureFilter::Linear,
    wrap_mode: TextureWrapMode::ClampToEdge,
    mipmap_mode: None,
};
/// Reduced tiles are only ever enlarged until better ones arrive.
const SOFT: TextureOptions = TextureOptions {
    magnification: TextureFilter::Linear,
    ..SHARP
};

/// How much tiles out of view are reduced: to an eighth of their sides.
pub(super) const ELSEWHERE: u8 = 3;
/// Sharp tiles kept when they are no longer in view.
const KEPT: usize = 200;

/// Which part of the picture is on screen, and how much it may be reduced:
/// 0 not at all, 1 to half its sides, 2 to a quarter.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub seen: IRect,
    pub level: u8,
}

pub(super) struct Tile {
    pub(super) texture: TextureHandle,
    pub(super) level: u8,
    /// Its size on the picture.
    pub(super) size: egui::Vec2,
}

#[derive(Default)]
pub struct Cache {
    pub(super) tiles: HashMap<TileCoord, Tile>,
    /// Tiles whose picture has changed since they were drawn, and where.
    pub(super) stale: HashMap<TileCoord, IRect>,
    /// Tiles drawn from a small copy of the picture, and where. They are drawn
    /// properly once nothing changes any more.
    pub(super) rough: HashMap<TileCoord, IRect>,
    /// When the picture changed last, but for its first drawing.
    pub(super) changed: Option<Instant>,
    pub(super) submitted: Option<Document>,
    /// The view settings and profile the textures were drawn with.
    pub(super) drawn_with: Option<(ViewSettings, Option<std::sync::Arc<Vec<u8>>>)>,
    pub(super) in_flight: bool,
    /// How often something asked for in view has arrived.
    pub(super) arrived: u64,
    /// Some of what is asked for is in view.
    pub(super) in_view: bool,
}

impl Cache {
    /// What is seen came from a small copy and is about to be drawn properly.
    pub fn is_rough(&self) -> bool {
        !self.rough.is_empty()
    }

    /// What is seen is not yet the picture as it is.
    pub fn is_behind(&self) -> bool {
        self.in_flight && self.in_view
    }

    /// Lets sharp tiles go that have been out of view for long. They come
    /// back reduced.
    pub(super) fn trim(&mut self, near: IRect) {
        let away = |c: &TileCoord| c.rect().intersect(near).is_empty();
        let sharp = |t: &Tile| t.level < ELSEWHERE;
        let mut idle: Vec<TileCoord> = self
            .tiles
            .iter()
            .filter(|(c, t)| away(c) && sharp(t))
            .map(|(c, _)| *c)
            .collect();
        if idle.len() <= KEPT {
            return;
        }
        let middle = (near.x + near.w / 2, near.y + near.h / 2);
        let apart = |c: &TileCoord| {
            let r = c.rect();
            (r.x - middle.0).abs().max((r.y - middle.1).abs())
        };
        idle.sort_by_key(|c| std::cmp::Reverse(apart(c)));
        for c in &idle[..idle.len() - KEPT] {
            self.tiles.remove(c);
        }
    }

    /// Asks for all tiles anew. The old ones stay until then.
    pub fn forget(&mut self) {
        self.submitted = None;
    }

    pub fn accept(&mut self, ctx: &Context, done: Rendered) {
        let level = done.level;
        let options = if level == 0 { SHARP } else { SOFT };
        for drawn in done.tiles.into_iter() {
            if done.quick {
                let known = self.rough.entry(drawn.coord).or_insert(IRect::EMPTY);
                *known = known.union(drawn.rect);
            }
            let (coord, rect, image) = (drawn.coord, drawn.rect, drawn.image);
            let size = vec2(rect.w as f32, rect.h as f32);
            let known = self.tiles.get_mut(&coord).filter(|t| t.level == level);
            match known {
                Some(tile) if !drawn.whole => {
                    let corner = coord.rect();
                    let at = [rect.x - corner.x, rect.y - corner.y];
                    let at = at.map(|v| (v >> level) as usize);
                    tile.texture.set_partial(at, image, options);
                }
                // The rest of it has gone meanwhile.
                None if !drawn.whole => {
                    self.stale.insert(coord, coord.rect());
                }
                Some(tile) => {
                    tile.texture.set(image, options);
                    tile.size = size;
                }
                None => {
                    let name = format!("tile {} {}", coord.x, coord.y);
                    let texture = ctx.load_texture(name, image, options);
                    let tile = Tile {
                        texture,
                        level,
                        size,
                    };
                    self.tiles.insert(coord, tile);
                }
            }
        }
        self.in_flight = false;
        self.arrived += u64::from(self.in_view);
        // Give the next move of a slider time to come first.
        if done.quick && self.changed.is_some() {
            self.changed = Some(Instant::now());
        }
    }

    pub fn arrived(&self) -> u64 {
        self.arrived
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    /// How many pixels the tiles hold in all.
    pub fn pixels(&self) -> usize {
        let of = |t: &Tile| t.texture.resolution().iter().product::<usize>();
        self.tiles.values().map(of).sum()
    }
}
