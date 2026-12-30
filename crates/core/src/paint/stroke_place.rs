//! Where a stroke puts its dabs: scatter, mirrors and the second tip.

use std::f32::consts::{PI, TAU};

use super::dab::Dab;
use super::parts::Symmetry;
use super::pen::Pen;
use super::stroke::Stroke;
use crate::color::unit_to_u8;
use crate::geom::IRect;

/// Where a copy of a dab goes: its middle, its angle, and whether the tip is
/// seen in a mirror.
type Copy = ((f32, f32), f32, bool);

/// A dab's position and angle, copied by the symmetry setting.
fn mirrored(sym: Symmetry, centre: (f32, f32), p: (f32, f32), angle: f32) -> Vec<Copy> {
    let (cx, cy) = centre;
    let across = |(p, a, m): Copy| ((2.0 * cx - p.0, p.1), PI - a, !m);
    let down = |(p, a, m): Copy| ((p.0, 2.0 * cy - p.1), -a, !m);
    let own = (p, angle, false);
    match sym {
        Symmetry::Off => vec![own],
        Symmetry::Vertical => vec![own, across(own)],
        Symmetry::Horizontal => vec![own, down(own)],
        Symmetry::Both => vec![own, across(own), down(own), down(across(own))],
        Symmetry::Radial(n) => {
            let n = n.clamp(2, 32);
            (0..n)
                .map(|k| {
                    let turn = TAU * f32::from(k) / f32::from(n);
                    let (s, c) = turn.sin_cos();
                    let (dx, dy) = (p.0 - cx, p.1 - cy);
                    let at = (cx + dx * c - dy * s, cy + dx * s + dy * c);
                    (at, angle + turn, false)
                })
                .collect()
        }
    }
}

impl Stroke {
    fn centre(&self, canvas: IRect) -> (f32, f32) {
        self.brush.symmetry_centre.unwrap_or((
            canvas.x as f32 + canvas.w as f32 / 2.0,
            canvas.y as f32 + canvas.h as f32 / 2.0,
        ))
    }

    /// The dabs for one step of the path at `p`: scatter, then mirrors.
    pub(super) fn place(
        &mut self,
        canvas: IRect,
        p: (f32, f32),
        direction: f32,
        pen: Pen,
    ) -> IRect {
        let mut dirty = IRect::EMPTY;
        let pen = self.brush.pose.held(pen);
        let s = self.brush.scatter;
        let mut count = f32::from(s.count.clamp(1, 16));
        count *= self.dabber.drive(&pen, s.count_control, 0.0);
        if s.count_jitter > 0.0 {
            count *= 1.0 - s.count_jitter * self.dabber.random().unit();
        }
        let count = (count.round() as u8).max(1);
        let stray = s.amount * self.dabber.drive(&pen, s.control, 0.0);
        let (sin, cos) = direction.sin_cos();
        for _ in 0..count {
            let mut dab = self.dabber.next(p, direction, pen, self.colours);
            dab.direction = self.trail.heading;
            let reach = stray * dab.size;
            if reach > 0.0 {
                let across = self.dabber.random().signed() * reach;
                let along = if s.both_axes {
                    self.dabber.random().signed() * reach
                } else {
                    0.0
                };
                dab.x += along * cos - across * sin;
                dab.y += along * sin + across * cos;
            }
            self.daub(&mut dab);
            let (x, y) = self.brush.snap(dab.size, (dab.x, dab.y));
            let centre = self.centre(canvas);
            for ((x, y), angle, mirror) in mirrored(self.brush.symmetry, centre, (x, y), dab.angle)
            {
                let flip = (dab.flip.0, dab.flip.1 != mirror);
                let copy = Dab {
                    x,
                    y,
                    angle,
                    flip,
                    ..dab
                };
                dirty = dirty.union(self.paint_dab(canvas, &copy));
            }
        }
        dirty
    }

    /// Gives the dab the colour of the picture it is to paint after, taken
    /// not quite where the dab is.
    fn daub(&mut self, dab: &mut Dab) {
        if self.daubs.is_none() {
            return;
        }
        let off = |rng: &mut super::rng::Rng| rng.signed() * dab.size * 0.5;
        let (dx, dy) = (off(self.dabber.random()), off(self.dabber.random()));
        let spot = ((dab.x + dx).floor() as i32, (dab.y + dy).floor() as i32);
        let seen = self
            .daubs
            .as_ref()
            .and_then(|d| d.look(IRect::new(spot.0, spot.1, 1, 1)).first().copied());
        let [r, g, b, a] = seen.unwrap_or_default().map(unit_to_u8);
        dab.colour = Some([r, g, b]);
        dab.flow *= f32::from(a) / 255.0;
    }

    /// Lays the second tip of a dual brush along the path from `from` to `to`.
    pub(super) fn dual_along(&mut self, canvas: IRect, from: (f32, f32), to: (f32, f32)) -> IRect {
        if !self.brush.dual.enabled {
            return IRect::EMPTY;
        }
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = dx.hypot(dy);
        let spec = self.brush.dual;
        let step = (spec.size * spec.spacing).max(0.5);
        let mut along = step - self.dual_carry;
        let mut dirty = IRect::EMPTY;
        while along <= length && length > 0.0 {
            let t = along / length;
            let at = (from.0 + dx * t, from.1 + dy * t);
            for _ in 0..spec.count.clamp(1, 16) {
                let r = spec.scatter * spec.size;
                let (jx, jy) = if spec.both_axes {
                    (
                        self.dabber.random().signed() * r,
                        self.dabber.random().signed() * r,
                    )
                } else {
                    let off = self.dabber.random().signed() * r / length;
                    (-dy * off, dx * off)
                };
                let flip = spec.flip && self.dabber.random().unit() < 0.5;
                let at = (at.0 + jx, at.1 + jy);
                dirty = dirty.union(self.paint_second(canvas, at, flip));
            }
            along += step;
        }
        self.dual_carry = length - (along - step);
        dirty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrors_land_across_the_centre() {
        let both = mirrored(Symmetry::Both, (50.0, 50.0), (40.0, 30.0), 0.0);
        let spots: Vec<_> = both.iter().map(|(p, _, _)| *p).collect();
        assert_eq!(
            spots,
            vec![(40.0, 30.0), (60.0, 30.0), (40.0, 70.0), (60.0, 70.0)]
        );
    }

    #[test]
    fn radial_copies_are_spread_evenly() {
        let four = mirrored(Symmetry::Radial(4), (0.0, 0.0), (10.0, 0.0), 0.0);
        assert_eq!(four.len(), 4);
        assert!((four[1].0.0).abs() < 1e-3 && (four[1].0.1 - 10.0).abs() < 1e-3);
        assert!((four[2].0.0 + 10.0).abs() < 1e-3);
    }
}
