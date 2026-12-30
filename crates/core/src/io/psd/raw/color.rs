//! From the numbers of a file's channels to the ones Photogon keeps.

use super::{CMYK, INDEXED, LAB, MULTICHANNEL, Raw};
use rayon::prelude::*;

use crate::cms::{Intent, Profile, Transform};
use crate::depth::Px;
use crate::tile::InkPx;

/// The one that names the see-through entry of a colour table.
const CLEAR_INDEX: u16 = 1047;

/// Turns the values of a pixel's channels into red, green and blue.
pub enum Reading {
    /// They are red, green and blue.
    Same,
    /// One value for all three.
    Gray,
    /// Numbers of entries in a colour table, one of which may be see-through.
    Table(Vec<[f32; 3]>, Option<usize>),
    /// Four inks as they are, 1 being none.
    Own,
    /// Lightness, a and b as they are, from numbers with so many bits.
    OwnLab(u16),
    /// Four inks, through the shipped press profile, for patterns.
    Press(Box<Transform>),
    /// The same without a usable profile: a plain formula.
    Inks,
    Lab,
}

impl Reading {
    pub fn of(raw: &Raw) -> Self {
        let mut out = match raw.mode {
            CMYK => Self::Own,
            LAB => Self::OwnLab(raw.bits),
            // Its channels are read one by one.
            MULTICHANNEL => Self::Gray,
            mode => Self::for_mode(mode, raw.table),
        };
        if let Self::Table(_, clear) = &mut out {
            *clear = raw.resource(CLEAR_INDEX).and_then(|d| {
                let index = i16::from_be_bytes([*d.first()?, *d.get(1)?]);
                usize::try_from(index).ok()
            });
        }
        out
    }

    /// The same where there is no file to ask, as for a pattern. `table` holds
    /// all the reds, then the greens, then the blues.
    pub fn for_mode(mode: u16, table: &[u8]) -> Self {
        match mode {
            super::RGB => Self::Same,
            INDEXED if table.len() >= 768 => {
                let count = table.len() / 3;
                let at = |i: usize, k: usize| f32::from(table[k * count + i]) / 255.0;
                let colors = (0..count).map(|i| [at(i, 0), at(i, 1), at(i, 2)]);
                Self::Table(colors.collect(), None)
            }
            CMYK | MULTICHANNEL => press(),
            LAB => Self::Lab,
            _ => Self::Gray,
        }
    }

    /// The pixels of some rows with all the numbers the picture keeps. Alpha is
    /// 1 where `clear` has nothing to say.
    pub fn whole(&self, planes: &[Vec<f32>], clear: Option<&[f32]>, count: usize) -> Vec<InkPx> {
        let alpha = |i: usize| clear.map_or(1.0, |a| a[i].clamp(0.0, 1.0));
        // A channel the file does not have holds no ink.
        let get = |c: usize, i: usize| planes.get(c).map_or(1.0, |p| p[i]);
        match self {
            Self::Own => (0..count)
                .into_par_iter()
                .map(|i| [get(0, i), get(1, i), get(2, i), alpha(i), get(3, i)])
                .collect(),
            Self::OwnLab(bits) => {
                // With 16 bits a and b have their zero at half of the range,
                // with 8 at 128 of 255.
                let part = if *bits == 16 { 256.0 / 255.0 } else { 1.0 };
                (0..count)
                    .into_par_iter()
                    .map(|i| {
                        let [a, b] = [1, 2].map(|c| (get(c, i) * part).min(1.0));
                        [get(0, i), a, b, alpha(i), 1.0]
                    })
                    .collect()
            }
            _ => {
                let mut px: Vec<Px> = (0..count).map(|i| [0.0, 0.0, 0.0, alpha(i)]).collect();
                self.colors(planes, &mut px);
                px.iter().map(|p| [p[0], p[1], p[2], p[3], 1.0]).collect()
            }
        }
    }

    /// Fills in the colours of `out`, leaving its alpha alone, except where a
    /// colour table has a see-through entry. `planes` hold a value per pixel
    /// for each channel.
    pub fn colors(&self, planes: &[Vec<f32>], out: &mut [Px]) {
        let get = |c: usize, i: usize| planes.get(c).map_or(0.0, |p| p[i]);
        match self {
            Self::Same => {
                for (i, px) in out.iter_mut().enumerate() {
                    (px[0], px[1], px[2]) = (get(0, i), get(1, i), get(2, i));
                }
            }
            Self::Gray => {
                for (i, px) in out.iter_mut().enumerate() {
                    px[..3].fill(get(0, i));
                }
            }
            Self::Table(table, clear) => {
                for (i, px) in out.iter_mut().enumerate() {
                    let index = (get(0, i) * 255.0).round().max(0.0) as usize;
                    let color = table.get(index).copied().unwrap_or_default();
                    px[..3].copy_from_slice(&color);
                    if *clear == Some(index) {
                        px[3] = 0.0;
                    }
                }
            }
            Self::Press(transform) => {
                let missing = |c: usize| planes.get(c).is_none();
                // A channel the file does not have holds no ink.
                let ink = |c: usize, i: usize| if missing(c) { 0.0 } else { 1.0 - get(c, i) };
                let inks: Vec<f32> = (0..out.len())
                    .flat_map(|i| [ink(0, i), ink(1, i), ink(2, i), ink(3, i)])
                    .collect();
                let mut rgb = vec![0.0; out.len() * 3];
                transform.run(&inks, &mut rgb);
                for (px, c) in out.iter_mut().zip(rgb.chunks_exact(3)) {
                    px[..3].copy_from_slice(c);
                }
            }
            Self::Inks => {
                for (i, px) in out.iter_mut().enumerate() {
                    let black = planes.get(3).map_or(1.0, |p| p[i]);
                    for (c, v) in px.iter_mut().take(3).enumerate() {
                        *v = planes.get(c).map_or(1.0, |p| p[i]) * black;
                    }
                }
            }
            // `whole` is for those.
            Self::Own | Self::OwnLab(_) => {}
            Self::Lab => {
                for (i, px) in out.iter_mut().enumerate() {
                    let ab = |c: usize| get(c, i) * 255.0 - 128.0;
                    px[..3].copy_from_slice(&from_lab([get(0, i) * 100.0, ab(1), ab(2)]));
                }
            }
        }
    }
}

/// From inks to sRGB by the press profile that comes with Photogon.
fn press() -> Reading {
    let to = |p: Profile| Transform::from_cmyk(&p, &Profile::srgb(), Intent::Perceptual).ok();
    let own = Profile::press_cmyk().ok().and_then(to);
    own.map_or(Reading::Inks, |t| Reading::Press(Box::new(t)))
}

/// CIE Lab as Photoshop keeps it (D50 white) to sRGB.
pub fn from_lab([l, a, b]: [f32; 3]) -> [f32; 3] {
    let fy = (l + 16.0) / 116.0;
    let cube = |f: f32| {
        if f > 6.0 / 29.0 {
            f * f * f
        } else {
            (f - 4.0 / 29.0) * 108.0 / 841.0
        }
    };
    let x = 0.964_22 * cube(fy + a / 500.0);
    let y = cube(fy);
    let z = 0.825_21 * cube(fy - b / 200.0);
    // XYZ under D50 to linear sRGB, by Bradford's method.
    let light = [
        3.133_856 * x - 1.616_867 * y - 0.490_615 * z,
        -0.978_768 * x + 1.916_142 * y + 0.033_454 * z,
        0.071_945 * x - 0.228_991 * y + 1.405_243 * z,
    ];
    light.map(|v| crate::transfer::linear_to_srgb(v.clamp(0.0, 1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.012)
    }

    #[test]
    fn lab_values_of_well_known_colors() {
        assert!(near(from_lab([100.0, 0.0, 0.0]), [1.0; 3]));
        assert!(near(from_lab([0.0, 0.0, 0.0]), [0.0; 3]));
        // sRGB red under D50.
        let red = from_lab([54.29, 80.81, 69.89]);
        assert!(near(red, [1.0, 0.0, 0.0]), "{red:?}");
        assert!(near(from_lab([53.39, 0.0, 0.0]), [0.5; 3]));
    }

    #[test]
    fn an_index_picks_from_the_table_and_may_be_see_through() {
        let table = vec![[0.0; 3], [1.0, 0.5, 0.0]];
        let reading = Reading::Table(table, Some(0));
        let mut out = [[0.0, 0.0, 0.0, 1.0]; 2];
        reading.colors(&[vec![1.0 / 255.0, 0.0]], &mut out);
        assert_eq!(out[0], [1.0, 0.5, 0.0, 1.0]);
        assert_eq!(out[1][3], 0.0);
    }
}
