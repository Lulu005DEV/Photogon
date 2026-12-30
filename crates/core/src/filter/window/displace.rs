//! Displace with a picture as the map: its first channel moves pixels
//! sideways, its second up and down.

use serde::{Deserialize, Serialize};

use super::Sheet;
use crate::filter::Image;
use crate::filter::fx::util::{bilinear, map};
use crate::geom::IRect;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Displace {
    /// Percent; at 100 white and black move pixels by 128.
    pub across: f32,
    pub down: f32,
    /// The map is stretched over the picture; otherwise it is repeated.
    pub stretch: bool,
    /// What comes in at the edges is from the other side; otherwise the edge
    /// pixels go on.
    pub wrap: bool,
    pub map: Sheet,
}

impl Displace {
    fn shift(&self, x: f32, y: f32, frame: IRect) -> (f32, f32) {
        let (w, h) = (self.map.width as f32, self.map.height as f32);
        let (x, y) = (x - frame.x as f32, y - frame.y as f32);
        let read = |k: usize| {
            let k = k.min(self.map.depth as usize - 1);
            let v = if self.stretch {
                let (fw, fh) = (frame.w.max(1) as f32, frame.h.max(1) as f32);
                self.map.between(x / fw * w, y / fh * h, k)
            } else {
                let (i, j) = (x.floor().rem_euclid(w), y.floor().rem_euclid(h));
                self.map.at(i as i32, j as i32, k)
            };
            // The middle gray, 128, moves nothing.
            (v * 255.0 - 128.0) / 100.0
        };
        (read(0) * self.across, read(1) * self.down)
    }

    pub(super) fn reach(&self) -> i32 {
        (self.across.abs().max(self.down.abs()) * 1.28).ceil() as i32 + 2
    }

    pub(super) fn run(&self, image: &Image, frame: IRect) -> Vec<[f32; 4]> {
        if !self.map.is_sound() {
            return image.data.clone();
        }
        let (ox, oy) = (image.rect.x as f32, image.rect.y as f32);
        map(image, |x, y| {
            let (px, py) = (ox + x as f32 + 0.5, oy + y as f32 + 0.5);
            let (dx, dy) = self.shift(px, py, frame);
            if dx.abs() < 1e-3 && dy.abs() < 1e-3 {
                return image.at(x, y);
            }
            let (mut sx, mut sy) = (px + dx, py + dy);
            let (fx, fy) = (frame.x as f32, frame.y as f32);
            let (fw, fh) = (frame.w as f32, frame.h as f32);
            if self.wrap {
                sx = fx + (sx - fx).rem_euclid(fw);
                sy = fy + (sy - fy).rem_euclid(fh);
            } else {
                sx = sx.clamp(fx + 0.5, fx + fw - 0.5);
                sy = sy.clamp(fy + 0.5, fy + fh - 0.5);
            }
            bilinear(image, sx - ox - 0.5, sy - oy - 0.5)
        })
    }
}
