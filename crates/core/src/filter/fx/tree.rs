//! Tree: a branching tree drawn into the picture, with leaf clusters at the
//! tips of the branches.

use super::kinds::FxKind;
use super::spec::{Group, Param, Spec};
use super::util::{bounded, map, random};
use super::{Ctx, Values};
use crate::filter::Image;

static TREE: Spec = Spec::new(
    "Tree",
    Group::Render,
    &[
        Param::float("Tree height (% of picture)", 10.0, 100.0, 70.0),
        Param::float("Base X (%)", 0.0, 100.0, 50.0),
        Param::float("Base Y (%)", 0.0, 100.0, 95.0),
        Param::int("Branch levels", 3, 10, 8),
        Param::float("Spread (degrees)", 10.0, 70.0, 30.0),
        Param::float("Leaf size (px)", 2.0, 60.0, 10.0),
        Param::red("Trunk color", 0.35),
        Param::green(0.22),
        Param::blue(0.10),
        Param::red("Leaf color", 0.20),
        Param::green(0.50),
        Param::blue(0.15),
        Param::seed("Seed"),
    ],
)
.fills()
.basic()
.tip("One generic tree, grown from the seed: no species list, no seasons, no light direction. Change the seed for another shape.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    (kind == FxKind::Tree).then_some(&TREE)
}

type Pt = (f32, f32);

/// Everything to draw: branches as (from, to, width at each end), and leaf
/// blobs as (centre, radius, shade).
#[derive(Default)]
struct Plan {
    branches: Vec<(Pt, Pt, f32, f32)>,
    leaves: Vec<(Pt, f32, f32)>,
}

/// One branch about to be grown.
#[derive(Clone, Copy)]
struct Bough {
    from: Pt,
    angle: f32,
    len: f32,
    width: f32,
}

struct Growth {
    levels: u32,
    spread: f32,
    leaf: f32,
    seed: u32,
}

impl Growth {
    fn grow(&self, plan: &mut Plan, bough: Bough, level: u32, id: i32) {
        let Bough {
            from,
            angle,
            len,
            width,
        } = bough;
        let r = |s: u32| random(id, 3, self.seed.wrapping_add(s));
        let to = (from.0 + angle.sin() * len, from.1 - angle.cos() * len);
        let narrow = width * 0.7;
        plan.branches.push((from, to, width, narrow));
        if level <= 1 && plan.branches.len() < 30_000 {
            let blobs = if level == 0 { 3 } else { 1 };
            for k in 0..blobs {
                let s = 10 + k;
                let at = (
                    to.0 + (r(s) - 0.5) * self.leaf,
                    to.1 + (r(s + 5) - 0.5) * self.leaf,
                );
                plan.leaves.push((
                    at,
                    self.leaf * (0.6 + 0.4 * r(s + 9)),
                    0.7 + 0.5 * r(s + 13),
                ));
            }
        }
        if level == 0 {
            return;
        }
        let count = if r(1) > 0.7 { 3 } else { 2 };
        for k in 0..count {
            let wobble = r(20 + k as u32);
            let turn = (k as f32 - (count - 1) as f32 / 2.0) * self.spread * (0.9 + 0.4 * wobble)
                + (wobble - 0.5) * 0.3;
            let shorter = len * (0.7 + 0.15 * r(30 + k as u32));
            let child = id.wrapping_mul(4).wrapping_add(k + 1);
            let next = Bough {
                from: to,
                angle: angle + turn,
                len: shorter,
                width: narrow,
            };
            self.grow(plan, next, level - 1, child);
        }
    }
}

/// A buffer of cover (0 to 1) and the shade of whatever covers it.
struct Layer {
    cover: Vec<f32>,
    shade: Vec<f32>,
}

impl Layer {
    fn stamp(&mut self, image: &Image, at: Pt, radius: f32, shade: f32) {
        let (ox, oy) = (image.rect.x as f32, image.rect.y as f32);
        let (w, h) = (image.width as isize, image.height as isize);
        let range = |c: f32, o: f32, max: isize| {
            (
                ((c - radius - o).floor() as isize).max(0),
                ((c + radius - o).ceil() as isize).min(max - 1),
            )
        };
        let ((x0, x1), (y0, y1)) = (range(at.0, ox, w), range(at.1, oy, h));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = (x as f32 + ox + 0.5 - at.0).hypot(y as f32 + oy + 0.5 - at.1);
                let cover = (radius - d + 0.5).clamp(0.0, 1.0);
                let i = (y * w + x) as usize;
                if cover > self.cover[i] {
                    self.cover[i] = cover;
                    self.shade[i] = shade;
                }
            }
        }
    }
}

fn tree(image: &Image, ctx: &Ctx, v: &Values) -> Vec<[f32; 4]> {
    let f = ctx.frame;
    let growth = Growth {
        levels: v[3] as u32,
        spread: v[4].to_radians(),
        leaf: v[5],
        seed: v[12] as u32,
    };
    let base = (
        f.x as f32 + v[1] / 100.0 * f.w as f32,
        f.y as f32 + v[2] / 100.0 * f.h as f32,
    );
    let trunk = f.h as f32 * v[0] / 100.0 / 3.2;
    let mut plan = Plan::default();
    let first = Bough {
        from: base,
        angle: 0.0,
        len: trunk,
        width: (trunk * 0.14).max(2.0),
    };
    growth.grow(&mut plan, first, growth.levels, 1);
    let blank = || Layer {
        cover: vec![0.0; image.data.len()],
        shade: vec![1.0; image.data.len()],
    };
    let (mut wood, mut leaves) = (blank(), blank());
    for &(from, to, w0, w1) in &plan.branches {
        let steps = ((to.0 - from.0).hypot(to.1 - from.1) * 2.0).ceil().max(1.0) as u32;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let at = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            wood.stamp(image, at, ((w0 + (w1 - w0) * t) / 2.0).max(0.6), 1.0);
        }
    }
    for &(at, radius, shade) in &plan.leaves {
        leaves.stamp(image, at, radius, shade);
    }
    let width = image.width as isize;
    map(image, |x, y| {
        let i = (y * width + x) as usize;
        let mut p = image.at(x, y);
        for (layer, colour) in [(&wood, [v[6], v[7], v[8]]), (&leaves, [v[9], v[10], v[11]])] {
            let (cover, shade) = (layer.cover[i], layer.shade[i]);
            if cover > 0.0 {
                let keep = 1.0 - cover;
                let rgb = colour.map(|c| c * shade * cover);
                p = [
                    rgb[0] + p[0] * keep,
                    rgb[1] + p[1] * keep,
                    rgb[2] + p[2] * keep,
                    cover + p[3] * keep,
                ];
            }
        }
        bounded(p)
    })
}

pub(super) fn run(kind: FxKind, image: &Image, ctx: &Ctx, v: &Values) -> Option<Vec<[f32; 4]>> {
    (kind == FxKind::Tree).then(|| tree(image, ctx, v))
}
