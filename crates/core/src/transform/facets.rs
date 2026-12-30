//! Perspective Warp: planes marked on the picture, which can share corners,
//! and where their corners are moved to. What lies between the planes and
//! beyond them follows the nearest ones.

use super::facets_mesh::{far, holds, quad};
use super::perspective::is_convex;

pub(super) type Spot = [f64; 2];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facets {
    /// Each plane's corners, clockwise from the top left.
    pub faces: Vec<[usize; 4]>,
    /// Where each corner was marked, and where it goes.
    pub from: Vec<Spot>,
    pub to: Vec<Spot>,
}

impl Facets {
    pub fn one(corners: [Spot; 4]) -> Self {
        Self {
            faces: vec![[0, 1, 2, 3]],
            from: corners.to_vec(),
            to: corners.to_vec(),
        }
    }

    pub fn marked(&self, face: usize) -> [Spot; 4] {
        self.faces[face].map(|i| self.from[i])
    }

    pub fn moved(&self, face: usize) -> [Spot; 4] {
        self.faces[face].map(|i| self.to[i])
    }

    /// Whether every plane is a proper four-sided shape.
    pub fn sound(&self) -> bool {
        let fine = |f: usize| is_convex(&quad(self.marked(f))) && is_convex(&quad(self.moved(f)));
        !self.faces.is_empty() && (0..self.faces.len()).all(fine)
    }

    /// Adds a plane. Corners nearer than `reach` to one of another plane
    /// become that one, so that the planes hang together.
    pub fn add(&mut self, corners: [Spot; 4], reach: f64) {
        let first = self.from.len();
        self.from.extend(corners);
        self.faces.push([first, first + 1, first + 2, first + 3]);
        self.join(reach);
        self.to.clone_from(&self.from);
    }

    /// Makes one corner of every two that are nearer than `reach` and belong
    /// to different planes.
    pub fn join(&mut self, reach: f64) {
        for new in (0..self.from.len()).rev() {
            let mine: Vec<usize> = (0..self.faces.len())
                .filter(|f| self.faces[*f].contains(&new))
                .collect();
            let free = |old: &usize| mine.iter().all(|f| !self.faces[*f].contains(old));
            let near = (0..new)
                .filter(free)
                .map(|old| (old, far(self.from[old], self.from[new])))
                .filter(|(_, d)| *d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((old, _)) = near {
                self.replace(new, old);
            }
        }
    }

    /// Every plane that has the corner `gone` has `instead` from now on.
    fn replace(&mut self, gone: usize, instead: usize) {
        self.from.remove(gone);
        self.to.remove(gone.min(self.to.len().saturating_sub(1)));
        for i in self.faces.iter_mut().flatten() {
            if *i == gone {
                *i = instead;
            } else if *i > gone {
                *i -= 1;
            }
        }
        self.to.resize(self.from.len(), [0.0; 2]);
    }

    pub fn remove(&mut self, face: usize) {
        self.faces.remove(face);
        for i in (0..self.from.len()).rev() {
            if self.faces.iter().all(|f| !f.contains(&i)) {
                self.from.remove(i);
                self.to.remove(i);
                for k in self.faces.iter_mut().flatten() {
                    *k -= usize::from(*k > i);
                }
            }
        }
    }

    /// The plane at a place, as marked or as moved.
    pub fn face_at(&self, p: Spot, moved: bool) -> Option<usize> {
        let of = |f: &usize| {
            if moved {
                self.moved(*f)
            } else {
                self.marked(*f)
            }
        };
        (0..self.faces.len()).find(|f| holds(&of(f), p))
    }

    /// The sides of the planes, each one once.
    pub fn sides(&self) -> Vec<[usize; 2]> {
        let mut out: Vec<[usize; 2]> = Vec::new();
        for f in &self.faces {
            for i in 0..4 {
                let (a, b) = (f[i], f[(i + 1) % 4]);
                let side = [a.min(b), a.max(b)];
                if !out.contains(&side) {
                    out.push(side);
                }
            }
        }
        out
    }

    /// Makes sides that are nearly upright upright, or those that are nearly
    /// level level, or both.
    pub fn straighten(&mut self, upright: bool, level: bool) {
        let sides = self.sides();
        for (axis, on) in [(0, upright), (1, level)] {
            let near = |s: &&[usize; 2]| {
                let (a, b) = (self.to[s[0]], self.to[s[1]]);
                let (off, along) = ((a[axis] - b[axis]).abs(), (a[1 - axis] - b[1 - axis]).abs());
                // Within 35 degrees.
                off < along * 0.7
            };
            let some: Vec<[usize; 2]> = sides.iter().filter(near).copied().collect();
            if on {
                self.line_up(&some, axis);
            }
        }
    }

    /// Makes one side upright or level, whichever it is nearer to.
    pub fn straighten_side(&mut self, side: [usize; 2]) {
        let (a, b) = (self.to[side[0]], self.to[side[1]]);
        let axis = usize::from((a[0] - b[0]).abs() > (a[1] - b[1]).abs());
        self.line_up(&[side], axis);
    }

    /// Corners that `sides` tie together get the same place along `axis`.
    fn line_up(&mut self, sides: &[[usize; 2]], axis: usize) {
        let mut group: Vec<usize> = (0..self.to.len()).collect();
        for _ in 0..group.len() {
            for [a, b] in sides {
                let low = group[*a].min(group[*b]);
                (group[*a], group[*b]) = (low, low);
            }
        }
        for g in 0..group.len() {
            let own: Vec<usize> = (0..group.len()).filter(|i| group[*i] == g).collect();
            if own.len() > 1 {
                let mean = own.iter().map(|i| self.to[*i][axis]).sum::<f64>() / own.len() as f64;
                own.iter().for_each(|i| self.to[*i][axis] = mean);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::IRect;

    fn boxed(x: f64, y: f64, w: f64, h: f64) -> [Spot; 4] {
        [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
    }

    fn two() -> Facets {
        let mut f = Facets::one(boxed(100.0, 100.0, 100.0, 200.0));
        f.add(boxed(204.0, 98.0, 90.0, 200.0), 10.0);
        f
    }

    #[test]
    fn planes_that_touch_share_their_corners() {
        let mut f = two();
        assert_eq!((f.faces.len(), f.from.len()), (2, 6));
        assert_eq!(f.faces[1][0], f.faces[0][1]);
        assert_eq!(f.faces[1][3], f.faces[0][2]);
        assert_eq!(f.sides().len(), 7);
        assert_eq!(f.face_at([250.0, 150.0], false), Some(1));
        f.remove(0);
        assert_eq!((f.faces.len(), f.from.len()), (1, 4));
        assert_eq!(f.marked(0)[0], [200.0, 100.0]);
    }

    #[test]
    fn a_shared_corner_moves_both_planes_and_the_fold_stays_whole() {
        let mut f = two();
        // The fold comes nearer: longer at both ends.
        let (a, b) = (f.faces[0][1], f.faces[0][2]);
        f.to[a] = [200.0, 60.0];
        f.to[b] = [200.0, 340.0];
        let Some(mesh) = f.mesh(IRect::new(0, 0, 400, 400)) else {
            panic!("the planes are sound");
        };
        let near = |p: Spot, q: Spot, by: f64| {
            let got = mesh.carry(p);
            assert!(far(got, q) < by, "{p:?} went to {got:?}, not {q:?}");
        };
        near([200.0, 100.0], [200.0, 60.0], 1.0);
        near([200.0, 300.0], [200.0, 340.0], 1.0);
        near([200.0, 200.0], [200.0, 200.0], 1.0);
        near([100.0, 100.0], [100.0, 100.0], 1.0);
        // On both sides of the fold the same places meet.
        let (l, r) = (mesh.carry([199.0, 150.0]), mesh.carry([201.0, 150.0]));
        assert!(far(l, r) < 4.0, "{l:?} {r:?}");
    }

    #[test]
    fn leaning_sides_are_made_upright() {
        let mut f = two();
        for (i, p) in f.to.iter_mut().enumerate() {
            p[0] += f64::from(i as u32 % 3) * 4.0;
        }
        f.straighten(true, true);
        for [a, b] in f.sides() {
            let (a, b) = (f.to[a], f.to[b]);
            assert!((a[0] - b[0]).abs() < 1e-9 || (a[1] - b[1]).abs() < 1e-9);
        }
        assert!(f.sound());
    }

    #[test]
    fn crossed_corners_make_no_mesh() {
        let mut f = two();
        f.to[0] = [500.0, 500.0];
        assert!(f.mesh(IRect::new(0, 0, 400, 400)).is_none());
    }
}
