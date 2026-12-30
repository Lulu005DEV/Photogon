//! A panorama laid flat: every picture is drawn on a cylinder, a sphere or a
//! plane round the camera, as a layer of its own.

pub(super) use super::roll_taken::Falloff;
use super::roll_taken::Taken;
use rayon::prelude::*;

use super::model::Map3;
use super::turn::{Cameras, flipped, turned};
use crate::depth::Px;
use crate::doc::{Document, LayerId, MAX_EDGE};
use crate::geom::IRect;
use crate::tile::Pixels;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Surface {
    Plane,
    Cylinder,
    Sphere,
}

/// The most pixels a panorama may have.
const MOST: f64 = 400e6;

/// A place on the flat surface for a direction, both for a focal length of 1.
fn flat(kind: Surface, v: [f64; 3]) -> Option<(f64, f64)> {
    let round = v[0].hypot(v[2]);
    match kind {
        Surface::Plane => (v[2] > 0.05).then(|| (v[0] / v[2], v[1] / v[2])),
        Surface::Cylinder => (round > 0.05).then(|| (v[0].atan2(v[2]), v[1] / round)),
        Surface::Sphere => Some((v[0].atan2(v[2]), v[1].atan2(round))),
    }
}

fn direction(kind: Surface, (x, y): (f64, f64)) -> [f64; 3] {
    match kind {
        Surface::Plane => [x, y, 1.0],
        Surface::Cylinder => [x.sin(), y, x.cos()],
        Surface::Sphere => [x.sin() * y.cos(), y.sin(), x.cos() * y.cos()],
    }
}

fn near(x: f64, middle: f64) -> f64 {
    let turn = std::f64::consts::TAU;
    x - ((x - middle) / turn).round() * turn
}

/// How far the pictures reach to the sides and up and down, in radians.
pub(super) fn reach(cams: &Cameras, sizes: &[(f64, f64)]) -> (f64, f64) {
    let (mut wide, mut tall) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
    for (t, (w, h)) in cams.turns.iter().zip(sizes) {
        let Some(t) = t else {
            continue;
        };
        for p in round(*w, *h) {
            let v = turned(t, cams.ray(p));
            let (x, y) = (v[0].atan2(v[2]), v[1].atan2(v[0].hypot(v[2])));
            wide = (wide.0.min(x), wide.1.max(x));
            tall = (tall.0.min(y), tall.1.max(y));
        }
    }
    (wide.1 - wide.0, tall.1 - tall.0)
}

/// Places along the edge of a picture, from its middle.
fn round(w: f64, h: f64) -> impl Iterator<Item = (f64, f64)> {
    let n = 40;
    (0..=n).flat_map(move |i| {
        let t = f64::from(i) / f64::from(n) - 0.5;
        [
            (t * w, -h / 2.0),
            (t * w, h / 2.0),
            (-w / 2.0, t * h),
            (w / 2.0, t * h),
        ]
    })
}

struct Laid {
    turn: Map3,
    middle: f64,
    /// Left, top, right, bottom on the surface.
    area: [f64; 4],
}

fn laid(cams: &Cameras, kind: Surface, turn: &Map3, (w, h): (f64, f64)) -> Option<Laid> {
    let ahead = turned(turn, [0.0, 0.0, 1.0]);
    let middle = ahead[0].atan2(ahead[2]);
    let mut area = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in round(w, h) {
        let (x, y) = flat(kind, turned(turn, cams.ray(p)))?;
        let x = if kind == Surface::Plane {
            x
        } else {
            near(x, middle)
        };
        area = [
            area[0].min(x),
            area[1].min(y),
            area[2].max(x),
            area[3].max(y),
        ];
    }
    Some(Laid {
        turn: *turn,
        middle,
        area,
    })
}

/// Draws the layers `ids` on the surface and makes the canvas fit. Layers
/// without a turn go away; false when nothing could be laid down.
pub(super) fn roll(
    doc: &mut Document,
    ids: &[LayerId],
    cams: &Cameras,
    kind: Surface,
    falloff: Option<Falloff>,
) -> bool {
    let size = |doc: &Document, id: LayerId| {
        doc.layer(id).map(|l| {
            let b = l.pixel_bounds();
            (f64::from(b.w), f64::from(b.h))
        })
    };
    let mut list = Vec::new();
    for (id, turn) in ids.iter().zip(&cams.turns) {
        let one = turn.as_ref().zip(size(doc, *id));
        let one = one.and_then(|(t, s)| laid(cams, kind, t, s));
        list.push(one.map(|l| (*id, l)));
    }
    let all: Vec<&Laid> = list.iter().flatten().map(|l| &l.1).collect();
    if all.is_empty() {
        return false;
    }
    let fold =
        |k: usize, f: fn(f64, f64) -> f64, from: f64| all.iter().map(|l| l.area[k]).fold(from, f);
    let (left, top) = (fold(0, f64::min, f64::MAX), fold(1, f64::min, f64::MAX));
    let (right, bottom) = (fold(2, f64::max, f64::MIN), fold(3, f64::max, f64::MIN));
    // A pixel of the panorama is one of the pictures', unless it gets too big.
    let mut scale = cams.focal;
    let edge = f64::from(MAX_EDGE);
    scale = scale.min(edge / (right - left)).min(edge / (bottom - top));
    let count = (right - left) * (bottom - top) * scale * scale;
    if count > MOST {
        scale *= (MOST / count).sqrt();
    }
    for (id, at) in ids.iter().zip(&list) {
        let Some((_, l)) = at else {
            doc.remove(*id);
            continue;
        };
        let place = |v: f64| (v * scale).floor() as i32;
        let rect = IRect::from_corners(
            place(l.area[0] - left),
            place(l.area[1] - top),
            place(l.area[2] - left) + 1,
            place(l.area[3] - top) + 1,
        );
        let depth = doc.depth;
        if let Some(layer) = doc.layer_mut(*id) {
            let bounds = layer.pixel_bounds();
            let from = Taken::new(&layer.read_canvas(bounds), bounds.w as usize);
            let back = flipped(&l.turn);
            let mut made = Pixels::new(depth);
            const TALL: i32 = 256;
            for y in (rect.y..rect.bottom()).step_by(TALL as usize) {
                let strip = IRect::new(rect.x, y, rect.w, TALL.min(rect.bottom() - y));
                let one = |i: usize| {
                    let x = f64::from(strip.x + i as i32 % strip.w) + 0.5;
                    let y = f64::from(strip.y + i as i32 / strip.w) + 0.5;
                    let mut at = (x / scale + left, y / scale + top);
                    if kind != Surface::Plane {
                        at.0 = near(at.0, l.middle);
                    }
                    let v = turned(&back, direction(kind, at));
                    let long = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                    let p = cams.place(v.map(|c| c / long));
                    p.map_or([0.0; 4], |p| from.at(p, cams.half, falloff))
                };
                let px: Vec<Px> = (0..strip.area()).into_par_iter().map(one).collect();
                made.write_rect(strip, &px);
            }
            made.prune();
            layer.pixels = made;
            layer.props.offset = (0, 0);
            layer.mask = None;
        }
    }
    let side = |a: f64, b: f64| ((b - a) * scale).ceil().clamp(1.0, edge) as u32;
    (doc.width, doc.height) = (side(left, right), side(top, bottom));
    doc.selection = None;
    true
}
