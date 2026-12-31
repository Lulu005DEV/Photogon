//! The Spot Healing Brush's three ways of mending a spot without a source.

use serde::{Deserialize, Serialize};

use super::rng::Rng;
use super::{CloneSource, Inpaint, Onto, heal_onto, inpaint_onto};
use crate::composite::render;
use crate::depth::{Depth, Px};
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::tile::{Pixels, Plane};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpotType {
    /// Continue the textures and edges around the spot.
    #[default]
    ContentAware,
    /// Smooth tones with the grain of the surroundings.
    CreateTexture,
    /// Copy the nearby area whose rim fits best.
    ProximityMatch,
}

impl SpotType {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::ContentAware, "Content-Aware"),
        (Self::CreateTexture, "Create Texture"),
        (Self::ProximityMatch, "Proximity Match"),
    ];
}

/// Mends what `coverage` (canvas space) covers. Returns false if nothing
/// could change.
pub fn spot_heal(
    doc: &mut Document,
    id: LayerId,
    coverage: &Plane<u8>,
    kind: SpotType,
    onto: Onto,
) -> bool {
    if !doc.is_rgb() {
        return doc.in_rgb(id, onto.seen, |doc, seen| {
            spot_heal(doc, id, coverage, kind, onto.seeing(seen))
        });
    }
    let source = match kind {
        SpotType::ContentAware => None,
        SpotType::CreateTexture => grain_source(doc, id, coverage, &onto),
        SpotType::ProximityMatch => near_source(doc, id, coverage, &onto),
    };
    match source {
        Some(source) => heal_onto(doc, id, coverage, &source, onto, false),
        // Also where there is too little around the spot to work from.
        None => {
            let how = Inpaint::spot(coverage.content_bounds());
            inpaint_onto(doc, id, coverage, &how, onto)
        }
    }
}

fn read(doc: &Document, id: LayerId, onto: &Onto, rect: IRect) -> Option<Vec<Px>> {
    match onto.seen {
        Some(view) => Some(render(view, rect)),
        None => Some(doc.layer(id)?.read_canvas(rect)),
    }
}

/// The place close by whose rim is most like the rim of the spot.
fn near_source(
    doc: &Document,
    id: LayerId,
    coverage: &Plane<u8>,
    onto: &Onto,
) -> Option<CloneSource> {
    let canvas = doc.canvas();
    let spot = coverage.content_bounds().intersect(canvas);
    let rim = spot.inflate(4).intersect(canvas);
    let reach = (rim.w.max(rim.h) * 3).clamp(24, 400);
    let win = rim.inflate(reach).intersect(canvas);
    let seen = read(doc, id, onto, win)?;
    let covered = coverage.read_rect(win);
    let at = |x: i32, y: i32| ((y - win.y) * win.w + x - win.x) as usize;
    // Large spots compare every few pixels only.
    let every = (rim.area() / 2000).max(1);
    let cells: Vec<(i32, i32, bool)> = (0..rim.area())
        .step_by(every)
        .map(|i| (rim.x + i as i32 % rim.w, rim.y + i as i32 / rim.w))
        .map(|(x, y)| (x, y, covered[at(x, y)] == 0))
        .collect();
    let mut best: Option<(f32, (i32, i32))> = None;
    for ring in 1..=6 {
        let far = rim.w.max(rim.h) as f32 * (0.75 + 0.45 * ring as f32);
        for turn in 0..24 {
            let angle = turn as f32 / 24.0 * std::f32::consts::TAU;
            let by = (
                (far * angle.cos()).round() as i32,
                (far * angle.sin()).round() as i32,
            );
            let moved = rim.translate(by.0, by.1);
            if moved.intersect(win) != moved {
                continue;
            }
            let Some(cost) = unlikeness(&seen, &covered, &cells, by, at) else {
                continue;
            };
            // Of two equal places the nearer one wins.
            let cost = cost * (1.0 + 0.05 * ring as f32);
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, by));
            }
        }
    }
    let (_, by) = best?;
    match onto.seen {
        Some(view) => Some(CloneSource::image(view, by)),
        None => CloneSource::layer(doc, id, by),
    }
}

/// How far the rim is from what lies `by` pixels away. `None` if the copy
/// would take pixels from the spot itself or from empty space.
fn unlikeness(
    seen: &[Px],
    covered: &[u8],
    cells: &[(i32, i32, bool)],
    by: (i32, i32),
    at: impl Fn(i32, i32) -> usize,
) -> Option<f32> {
    let (mut sum, mut n) = (0.0, 0.0f32);
    for &(x, y, rim) in cells {
        let there = at(x + by.0, y + by.1);
        if covered[there] > 0 || seen[there][3] <= 0.0 {
            return None;
        }
        if rim {
            let (p, q) = (seen[at(x, y)], seen[there]);
            sum += (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>();
            n += 1.0;
        }
    }
    (n > 0.0).then(|| sum / n)
}

/// Middle grey with the grain of the spot's surroundings in it, laid in
/// small blocks taken at random. Healing it gives smooth tones with grain.
fn grain_source(
    doc: &Document,
    id: LayerId,
    coverage: &Plane<u8>,
    onto: &Onto,
) -> Option<CloneSource> {
    const BLOCK: i32 = 6;
    let canvas = doc.canvas();
    let spot = coverage.content_bounds().inflate(1).intersect(canvas);
    let win = spot.inflate(BLOCK * 5).intersect(canvas);
    let seen = read(doc, id, onto, win)?;
    let covered = coverage.read_rect(win);
    let at = |x: i32, y: i32| (y * win.w + x) as usize;
    let known = |x: i32, y: i32| covered[at(x, y)] == 0 && seen[at(x, y)][3] > 0.0;
    // Blocks, with the two pixels around them their average needs, that lie
    // wholly outside the spot.
    let mut blocks = Vec::new();
    for y in (2..win.h - BLOCK - 2).step_by(3) {
        for x in (2..win.w - BLOCK - 2).step_by(3) {
            let whole = (-2..BLOCK + 2).all(|j| (-2..BLOCK + 2).all(|i| known(x + i, y + j)));
            if whole {
                blocks.push((x, y));
            }
        }
    }
    if blocks.is_empty() {
        return None;
    }
    let grain = |x: i32, y: i32, k: usize| {
        let mut sum = 0.0;
        for j in -2..=2 {
            for i in -2..=2 {
                sum += seen[at(x + i, y + j)][k];
            }
        }
        seen[at(x, y)][k] - sum / 25.0
    };
    let mut rng = Rng::new(29);
    let mut out = vec![[0.5, 0.5, 0.5, 1.0]; spot.area()];
    for by in (0..spot.h).step_by(BLOCK as usize) {
        for bx in (0..spot.w).step_by(BLOCK as usize) {
            let pick = (rng.unit() * blocks.len() as f32) as usize;
            let (fx, fy) = blocks[pick.min(blocks.len() - 1)];
            for y in by..(by + BLOCK).min(spot.h) {
                for x in bx..(bx + BLOCK).min(spot.w) {
                    let cell = &mut out[(y * spot.w + x) as usize];
                    for (k, v) in cell.iter_mut().take(3).enumerate() {
                        *v += grain(fx + x - bx, fy + y - by, k);
                    }
                }
            }
        }
    }
    // Along the rim the grey stays plain: the tones are matched there.
    for (i, cell) in out.iter_mut().enumerate() {
        let (x, y) = (spot.x + i as i32 % spot.w, spot.y + i as i32 / spot.w);
        if coverage.get(x, y) == 0 {
            *cell = [0.5, 0.5, 0.5, 1.0];
        }
    }
    let deep = Pixels::from_rect(Depth::Float, spot, &out);
    Some(CloneSource::pixels(doc, deep))
}
