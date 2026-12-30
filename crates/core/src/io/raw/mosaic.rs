//! What a sensor saw, free of any decoder's types: one value for each site.

use crate::develop::times;

use super::matrix::{IDENTITY, Mat3, camera_to_srgb, daylight_balance, mul};
use crate::develop::FROM_SRGB;

pub struct Mosaic {
    pub width: usize,
    pub height: usize,
    /// 1 for a sensor with a color filter array, 3 for data that is already
    /// red, green and blue for every pixel.
    pub samples: usize,
    /// 0 is black and 1 the most a site can hold, before white balance.
    pub data: Vec<f32>,
    /// Color of each site, repeating: 0 red, 1 green, 2 blue.
    pub pattern: Vec<u8>,
    pub pattern_width: usize,
    pub pattern_height: usize,
    /// Red, green and blue multipliers; any scale. Missing or unusable values
    /// (not a number, or not above zero) mean a balance for daylight is used.
    pub balance: [f32; 3],
    pub xyz_to_cam: Mat3,
}

/// How the sensor's colors become the working ones.
pub struct Look {
    /// The least of them is 1, so that a full site is never below white.
    pub balance: [f32; 3],
    pub to_work: Mat3,
    /// Temperature and tint of the light the camera balanced for.
    pub shot: [f32; 2],
    pub notes: Vec<String>,
}

impl Mosaic {
    pub fn color(&self, x: usize, y: usize) -> usize {
        let at = (y % self.pattern_height) * self.pattern_width + x % self.pattern_width;
        usize::from(self.pattern[at]).min(2)
    }

    /// Red and green alternate, and green and blue: what nearly all have.
    pub fn is_bayer(&self) -> bool {
        self.samples == 1
            && (0..4).all(|i| {
                let green = |x: usize, y: usize| self.color(x, y) == 1;
                let (x, y) = (i % 2, i / 2);
                green(x, y) != green(x + 1, y)
                    && green(x, y) == green(x + 1, y + 1)
                    && self.color(x, y) == self.color(x + 2, y)
                    && self.color(x, y) == self.color(x, y + 2)
                    && (green(x, y) || self.color(x, y) != self.color(x + 1, y + 1))
            })
    }

    pub fn look(&self) -> Look {
        let mut notes = Vec::new();
        let matrix = camera_to_srgb(&self.xyz_to_cam);
        if matrix.is_none() {
            notes.push("The file has no usable color matrix; colors are the camera's own.".into());
        }
        let mut balance = self.balance;
        if !balance.iter().all(|b| b.is_finite() && *b > 0.0) {
            balance = [1.0; 3];
            if let Some(daylight) = daylight_balance(&self.xyz_to_cam) {
                notes.push(
                    "The file has no white balance; one for daylight was worked out from its \
                     color matrix."
                        .into(),
                );
                balance = daylight;
            }
        }
        let least = balance.iter().copied().fold(f32::MAX, f32::min);
        let balance = balance.map(|b| b / least);
        Look {
            balance,
            to_work: mul(&FROM_SRGB, &matrix.unwrap_or(IDENTITY)),
            shot: self.light(balance),
            notes,
        }
    }

    /// The light that these multipliers make white.
    fn light(&self, balance: [f32; 3]) -> [f32; 2] {
        let seen = balance.map(|b| 1.0 / b);
        let day = [6504.0, 0.0];
        let Some(back) = super::matrix::invert(&self.xyz_to_cam) else {
            return day;
        };
        let xyz = times(&back, seen);
        let sum: f32 = xyz.iter().sum();
        if xyz.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return day;
        }
        crate::develop::white::name([xyz[0] / sum, xyz[1] / sum])
    }
}
