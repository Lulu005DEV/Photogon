//! The frame of the Crop tool on the turned picture.

use egui::{Rect, Vec2, vec2};
use photogon_core::develop::settings::Crop;
use photogon_core::develop::{Develop, Warp};

pub(super) const WHOLE: Crop = Crop {
    edges: [0.0, 0.0, 1.0, 1.0],
    angle: 0.0,
};

/// The edges of a frame that holds all of the picture when it is turned.
pub fn around(size: (usize, usize), angle: f32) -> [f32; 4] {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let (sin, cos) = angle.to_radians().sin_cos();
    let bw = (w * cos.abs() + h * sin.abs()) / w / 2.0;
    let bh = (w * sin.abs() + h * cos.abs()) / h / 2.0;
    [0.5 - bw, 0.5 - bh, 0.5 + bw, 0.5 + bh]
}

fn turned(v: Vec2, angle: f32) -> Vec2 {
    let (sin, cos) = angle.to_radians().sin_cos();
    vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
}

/// The frame on the turned picture, which is `size` large when level.
pub(super) struct Board {
    size: Vec2,
    middle: Vec2,
    angle: f32,
    warp: Warp,
}

impl Board {
    pub(super) fn new(d: &Develop, size: (usize, usize), angle: f32) -> Self {
        let edges = around(size, angle);
        let s = vec2(size.0 as f32, size.1 as f32);
        let whole = Develop {
            crop: Some(Crop { edges, angle }),
            ..d.clone()
        };
        let warp = Warp::new(&whole, size);
        Self {
            size: s,
            middle: vec2(warp.to.0, warp.to.1) / 2.0,
            angle,
            warp,
        }
    }

    pub(super) fn rect(&self, c: Crop) -> Rect {
        let [l, t, r, b] = c.edges;
        let off = vec2((l + r) / 2.0 - 0.5, (t + b) / 2.0 - 0.5) * self.size;
        let at = self.middle + turned(off, -self.angle);
        Rect::from_center_size(at.to_pos2(), vec2(r - l, b - t) * self.size)
    }

    pub(super) fn crop(&self, r: Rect) -> Crop {
        let c =
            turned(r.center().to_vec2() - self.middle, self.angle) / self.size + Vec2::splat(0.5);
        let half = r.size() / self.size / 2.0;
        Crop {
            edges: [c.x - half.x, c.y - half.y, c.x + half.x, c.y + half.y],
            angle: self.angle,
        }
    }

    /// No empty corner is in the frame.
    pub(super) fn holds(&self, r: Rect) -> bool {
        (0..=8).all(|i| {
            let t = i as f32 / 8.0;
            let (x, y) = (r.min.x + t * r.width(), r.min.y + t * r.height());
            [(x, r.min.y), (x, r.max.y), (r.min.x, y), (r.max.x, y)]
                .iter()
                .all(|&(x, y)| {
                    let (u, v) = self.warp.source(x, y);
                    u > -1.0 && v > -1.0 && u < self.size.x + 1.0 && v < self.size.y + 1.0
                })
        })
    }

    /// As far from `old` towards `new` as the picture reaches.
    pub(super) fn limit(&self, old: Rect, new: Rect) -> Rect {
        if self.holds(new) || !self.holds(old) {
            return new;
        }
        let between = |t: f32| Rect {
            min: old.min + (new.min - old.min) * t,
            max: old.max + (new.max - old.max) * t,
        };
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..14 {
            let t = (low + high) / 2.0;
            if self.holds(between(t)) {
                low = t;
            } else {
                high = t;
            }
        }
        between(low)
    }

    /// The largest frame like `r` about the same middle.
    pub(super) fn shrunk(&self, r: Rect) -> Rect {
        let small = Rect::from_center_size(r.center(), r.size() * 0.02);
        self.limit(small, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_on_a_turned_picture_goes_there_and_back() {
        let d = Develop::default();
        let b = Board::new(&d, (600, 400), 12.0);
        let c = Crop {
            edges: [0.3, 0.25, 0.7, 0.6],
            angle: 12.0,
        };
        let back = b.crop(b.rect(c));
        for (a, b) in back.edges.iter().zip(c.edges) {
            assert!((a - b).abs() < 1e-4, "{back:?}");
        }
        assert!(b.holds(b.rect(c)));
        let all = b.rect(Crop {
            angle: 12.0,
            ..WHOLE
        });
        assert!(!b.holds(all), "the corners of a turned frame are empty");
        let fits = b.shrunk(all);
        assert!(b.holds(fits) && fits.width() > 300.0, "{fits:?}");
    }
}
