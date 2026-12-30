//! Stored pixels of CMYK pictures: cyan, magenta, yellow, coverage and black.
//!
//! The first three and the black are kept as light, as in a PSD: 0 is full
//! ink, 1 is bare paper. The coverage stays fourth, where it is in every
//! other picture. Most tools work on four numbers and do not know about
//! black; they see one sheet at a time (`Sheet`) and are run once for each.

use super::{Plane, TileCoord};
use crate::depth::Px;
use crate::geom::IRect;

/// A working pixel with its black: cyan, magenta, yellow, coverage, black.
pub type InkPx = [f32; 5];

/// Which numbers of a CMYK pixel a tool that knows only four sees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sheet {
    /// Cyan, magenta and yellow.
    #[default]
    Colors,
    /// Black, three times.
    Black,
}

impl Sheet {
    pub fn view(self, p: InkPx) -> Px {
        match self {
            Self::Colors => [p[0], p[1], p[2], p[3]],
            Self::Black => [p[4], p[4], p[4], p[3]],
        }
    }

    /// `old` with this sheet's numbers replaced.
    fn put(self, old: InkPx, new: Px) -> InkPx {
        match self {
            Self::Colors => [new[0], new[1], new[2], new[3], old[4]],
            Self::Black => [old[0], old[1], old[2], new[3], new[0]],
        }
    }
}

/// A stored CMYK pixel.
pub trait InkSample: super::Texel {
    fn to_ink(self) -> InkPx;
    /// Rounds to the nearest stored value.
    fn from_ink(px: InkPx) -> Self;
    /// The colors and coverage of one, the black of the other.
    fn join(colors: Self, black: Self) -> Self;
}

macro_rules! ink_sample {
    ($t:ty, $max:expr) => {
        impl InkSample for [$t; 5] {
            #[inline]
            fn to_ink(self) -> InkPx {
                let [c, m, y, a, k] = self;
                let one = |v: $t| f32::from(v) / $max;
                [one(c), one(m), one(y), one(a), one(k)]
            }

            #[inline]
            fn from_ink([c, m, y, a, k]: InkPx) -> Self {
                let one = |v: f32| (v.clamp(0.0, 1.0) * $max + 0.5) as $t;
                let out = [one(c), one(m), one(y), one(a), one(k)];
                // Fully transparent pixels are stored alike.
                if out[3] == 0 { [0; 5] } else { out }
            }

            #[inline]
            fn join(colors: Self, black: Self) -> Self {
                let [c, m, y, a, _] = colors;
                if a == 0 {
                    [0; 5]
                } else {
                    [c, m, y, a, black[4]]
                }
            }
        }
    };
}

ink_sample!(u8, 255.0);
ink_sample!(u16, 65535.0);

pub(super) fn read<S: InkSample>(plane: &Plane<S>, sheet: Sheet, rect: IRect) -> Vec<Px> {
    crate::rows::map(&plane.read_rect(rect), |v| sheet.view(v.to_ink()))
}

pub(super) fn write<S: InkSample>(plane: &mut Plane<S>, sheet: Sheet, rect: IRect, data: &[Px]) {
    let mut block = plane.read_rect(rect);
    for (v, new) in block.iter_mut().zip(data) {
        *v = S::from_ink(sheet.put(v.to_ink(), *new));
    }
    plane.write_rect(rect, &block);
}

pub(super) fn put<S: InkSample>(plane: &mut Plane<S>, sheet: Sheet, (x, y): (i32, i32), px: Px) {
    let old = plane.get(x, y).to_ink();
    plane.set(x, y, S::from_ink(sheet.put(old, px)));
}

pub(super) fn update<S: InkSample>(
    plane: &mut Plane<S>,
    sheet: Sheet,
    rect: IRect,
    mut f: impl FnMut(i32, i32, Px) -> Px,
) {
    plane.update_rect(rect, |x, y, v| {
        let old = v.to_ink();
        S::from_ink(sheet.put(old, f(x, y, sheet.view(old))))
    });
}

/// `colors` with the black of `black`: two outcomes of the same work, each
/// done on its own sheet. Tiles that both still share are left alone.
pub(super) fn join<S: InkSample>(colors: &mut Plane<S>, black: &Plane<S>) {
    let mut coords: Vec<TileCoord> = colors.changed_tiles(black);
    coords.sort_unstable();
    for coord in coords {
        let rect = coord.rect();
        let k = black.read_rect(rect);
        let mut block = colors.read_rect(rect);
        for (c, k) in block.iter_mut().zip(&k) {
            *c = S::join(*c, *k);
        }
        colors.write_rect(rect, &block);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stored_ink_value_survives_a_round_trip() {
        for v in 1..=255u8 {
            let px = [v, 255 - v, v / 2, v, v / 3];
            assert_eq!(<[u8; 5]>::from_ink(px.to_ink()), px);
        }
        let px = [9u16, 65535, 300, 65534, 31000];
        assert_eq!(<[u16; 5]>::from_ink(px.to_ink()), px);
    }

    #[test]
    fn the_sheets_are_written_apart_and_joined() {
        let rect = IRect::new(0, 0, 2, 1);
        let mut before: Plane<[u8; 5]> = Plane::default();
        before.write_rect(rect, &[[10, 20, 30, 255, 40]; 2]);
        let (mut colors, mut black) = (before.clone(), before.clone());
        write(&mut colors, Sheet::Colors, rect, &[[1.0, 0.0, 1.0, 1.0]; 2]);
        write(&mut black, Sheet::Black, rect, &[[0.2, 0.2, 0.2, 1.0]; 2]);
        assert_eq!(colors.get(0, 0), [255, 0, 255, 255, 40]);
        assert_eq!(black.get(0, 0), [10, 20, 30, 255, 51]);
        join(&mut colors, &black);
        assert_eq!(colors.get(1, 0), [255, 0, 255, 255, 51]);
        let one = read(&colors, Sheet::Black, rect);
        assert_eq!(one[0], [0.2, 0.2, 0.2, 1.0]);
    }
}
