//! Filter Gallery, Texture: what is made of cells.

use super::kinds::FxKind;
use super::noisefn::value;
use super::paper::{Work, light, mix, step, times};
use super::spec::{Group, Param, Reach, Spec};
use super::util::random;
use super::{Ctx, Values};
use crate::filter::Image;

const fn new(name: &'static str, group: Group, params: &'static [Param], reach: i32) -> Spec {
    Spec::new(name, group, params)
        .reach(Reach::Fixed(reach))
        .basic()
        .gallery()
}

static CRAQUELURE: Spec = new(
    "Craquelure",
    Group::Texture,
    &[
        Param::int("Crack Spacing", 2, 100, 15),
        Param::int("Crack Depth", 0, 10, 6),
        Param::int("Crack Brightness", 0, 10, 9),
    ],
    2,
)
.tip("Painted on plaster that has cracked.");

static TILES: Spec = new(
    "Mosaic Tiles",
    Group::Texture,
    &[
        Param::int("Tile Size", 2, 100, 12),
        Param::int("Grout Width", 1, 15, 3),
        Param::int("Lighten Grout", 0, 10, 9),
    ],
    2,
)
.tip("Uneven small tiles with grout between them.");

static PATCHWORK: Spec = new(
    "Patchwork",
    Group::Texture,
    &[
        Param::int("Square Size", 0, 10, 4),
        Param::int("Relief", 0, 25, 8),
    ],
    30,
)
.tip("Squares of one color each, higher or lower by their lightness.");

static STAINED: Spec = new(
    "Stained Glass",
    Group::Texture,
    &[
        Param::int("Cell Size", 2, 50, 10),
        Param::int("Border Thickness", 1, 20, 4),
        Param::int("Light Intensity", 0, 10, 3),
        Param::red("Border", 0.0),
        Param::green(0.0),
        Param::blue(0.0),
    ],
    160,
)
.palette()
.tip("Cells of one color with a border in the foreground color.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    Some(match kind {
        FxKind::Craquelure => &CRAQUELURE,
        FxKind::MosaicTiles => &TILES,
        FxKind::Patchwork => &PATCHWORK,
        FxKind::StainedGlass => &STAINED,
        _ => return None,
    })
}

/// The two nearest of the uneven points of a grid: how far, and the first.
fn cells(x: f32, y: f32, size: f32, seed: u32) -> (f32, f32, [f32; 2]) {
    let (cx, cy) = ((x / size).floor() as i32, (y / size).floor() as i32);
    let (mut one, mut two, mut at) = (f32::MAX, f32::MAX, [x, y]);
    for gy in cy - 1..=cy + 1 {
        for gx in cx - 1..=cx + 1 {
            let px = (gx as f32 + 0.15 + 0.7 * random(gx, gy, seed)) * size;
            let py = (gy as f32 + 0.15 + 0.7 * random(gx, gy, seed + 1)) * size;
            let d = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
            if d < one {
                (two, one, at) = (one, d, [px, py]);
            } else if d < two {
                two = d;
            }
        }
    }
    (one, two, at)
}

fn craquelure(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let size = v[0] * 1.6 + 2.0;
    w.done(|i| {
        let (x, y) = w.place(i);
        let wobble = |s| (value(x as f32 / 7.0, y as f32 / 7.0, s) - 0.5) * size * 0.3;
        let (px, py) = (x as f32 + wobble(131), y as f32 + wobble(132));
        let gap = |x: f32, y: f32| {
            let (a, b, _) = cells(x, y, size, 133);
            step(0.4, 3.0, b - a)
        };
        let here = gap(px, py);
        let side = gap(px + 1.2, py + 1.2) - gap(px - 1.2, py - 1.2);
        let c = times(w.rgb[i], 0.35 + v[2] * 0.065 + (0.65 - v[2] * 0.065) * here);
        c.map(|p| p + side * v[1] * 0.045)
    })
}

fn tiles(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let size = v[0].max(2.0) * 1.3 + v[1];
    w.done(|i| {
        let (x, y) = w.place(i);
        let wobble = |s| (value(x as f32 / size, y as f32 / size, s) - 0.5) * size * 0.35;
        let a = (x as f32 + wobble(161)).rem_euclid(size);
        let b = (y as f32 + wobble(162)).rem_euclid(size);
        let edge = a.min(size - a).min(b.min(size - b));
        let inside = step(v[1] * 0.5 - 0.7, v[1] * 0.5 + 0.7, edge);
        let lit = if a.min(b) < size * 0.5 && edge < v[1] * 0.5 + 2.0 {
            0.06
        } else {
            0.0
        };
        let grout = w.rgb[i].map(|p| p * 0.45 + v[2] * 0.045);
        mix(grout, w.rgb[i].map(|p| p + lit), inside)
    })
}

fn patchwork(w: &Work, v: &Values) -> Vec<[f32; 4]> {
    let size = (v[0] as i32 + 2) * 2;
    let middle = |x: i32, y: i32| {
        let (dx, dy) = (x.rem_euclid(size), y.rem_euclid(size));
        ((size / 2 - dx) as f32, (size / 2 - dy) as f32)
    };
    let soft = w.soft(size as f32 * 0.3);
    w.done(|i| {
        let (x, y) = w.place(i);
        let (dx, dy) = middle(x, y);
        let c = soft[w.near(i, dx, dy)];
        let (a, b) = (x.rem_euclid(size), y.rem_euclid(size));
        let high = 0.4 + light(c) + 0.3 * random(x.div_euclid(size), y.div_euclid(size), 171);
        let by = v[1] * 0.018 * high;
        if a == 0 || b == 0 {
            c.map(|p| p + by)
        } else if a == size - 1 || b == size - 1 {
            c.map(|p| p - by)
        } else {
            c
        }
    })
}

fn stained(w: &Work, v: &Values, frame: crate::geom::IRect) -> Vec<[f32; 4]> {
    let size = v[0] * 2.2 + 3.0;
    let soft = w.soft(size * 0.3);
    let middle = [
        frame.x as f32 + frame.w as f32 * 0.5,
        frame.y as f32 + frame.h as f32 * 0.5,
    ];
    let far = (frame.w.max(frame.h) as f32 * 0.6).max(1.0);
    w.done(|i| {
        let (x, y) = w.place(i);
        let (one, two, at) = cells(x as f32, y as f32, size, 181);
        let c = soft[w.near(i, at[0] - x as f32, at[1] - y as f32)];
        let d = ((x as f32 - middle[0]).powi(2) + (y as f32 - middle[1]).powi(2)).sqrt() / far;
        let c = c.map(|p| p + (1.0 - d).max(0.0) * v[2] * 0.05);
        let inside = step(v[1] * 0.5 - 0.6, v[1] * 0.5 + 0.6, two - one);
        mix([v[3], v[4], v[5]], c, inside)
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    let w = || Work::new(image);
    Some(match kind {
        FxKind::Craquelure => craquelure(&w(), v),
        FxKind::MosaicTiles => tiles(&w(), v),
        FxKind::Patchwork => patchwork(&w(), v),
        FxKind::StainedGlass => stained(&w(), v, ctx.frame),
        _ => return None,
    })
}
