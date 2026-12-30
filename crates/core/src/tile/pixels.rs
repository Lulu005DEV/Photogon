//! `Pixels`: a layer's tiles, whatever the picture's bit depth and color mode.

use super::Plane;
use super::ink::{self, InkPx, InkSample, Sheet};
use super::store::{Make, Store};
use crate::depth::{Depth, Px, Sample};
use crate::geom::IRect;
use crate::rows::map;

/// Runs `$body` with `$p` bound to the plane, whatever it holds.
macro_rules! each {
    ($self:expr, $p:ident => $body:expr) => {
        match $self {
            Pixels::U8($p) => $body,
            Pixels::U16($p) => $body,
            Pixels::F32($p) => $body,
            Pixels::C8($p, _) => $body,
            Pixels::C16($p, _) => $body,
            Pixels::S8($p) => $body,
            Pixels::S16($p) => $body,
        }
    };
}
pub(super) use each;

/// The same with one way for pixels a tool sees whole, and another for CMYK,
/// of which it sees the sheet `$s`.
macro_rules! seen {
    ($self:expr, $p:ident => $body:expr, $s:ident => $ink:expr) => {
        match $self {
            Pixels::U8($p) => $body,
            Pixels::U16($p) => $body,
            Pixels::F32($p) => $body,
            Pixels::S8($p) => $body,
            Pixels::S16($p) => $body,
            Pixels::C8($p, $s) => $ink,
            Pixels::C16($p, $s) => $ink,
        }
    };
}
pub(super) use seen;

/// Runs `$body` with the two planes of a pair that holds the same, or `$or`.
macro_rules! both {
    ($pair:expr, $a:ident, $b:ident => $body:expr, $or:expr) => {
        match $pair {
            (Pixels::U8($a), Pixels::U8($b)) => $body,
            (Pixels::U16($a), Pixels::U16($b)) => $body,
            (Pixels::F32($a), Pixels::F32($b)) => $body,
            (Pixels::C8($a, _), Pixels::C8($b, _)) => $body,
            (Pixels::C16($a, _), Pixels::C16($b, _)) => $body,
            (Pixels::S8($a), Pixels::S8($b)) => $body,
            (Pixels::S16($a), Pixels::S16($b)) => $body,
            _ => $or,
        }
    };
}
pub(super) use both;

/// Tiles of pixels at 8, 16 or 32 bits per channel. Edits go through `Px`
/// blocks; the storage rounds to its own depth when written.
///
/// What the numbers mean is up to the picture's color mode (see `space`). Of
/// CMYK pixels, `Px` blocks carry one sheet at a time.
#[derive(Clone, Debug)]
pub enum Pixels {
    U8(Plane<[u8; 4]>),
    U16(Plane<[u16; 4]>),
    F32(Plane<[f32; 4]>),
    C8(Plane<[u8; 5]>, Sheet),
    C16(Plane<[u16; 5]>, Sheet),
    /// Channels of Multichannel pictures.
    S8(Plane<u8>),
    S16(Plane<u16>),
}

impl Default for Pixels {
    fn default() -> Self {
        Self::new(Depth::Eight)
    }
}

impl Pixels {
    /// Nothing yet, stored as `store` says (a depth alone means colors).
    pub fn new(store: impl Into<Store>) -> Self {
        let store = store.into();
        let wide = store.depth != Depth::Eight;
        match (store.make, store.depth) {
            (Make::Colors, Depth::Eight) => Pixels::U8(Plane::default()),
            (Make::Colors, Depth::Sixteen) => Pixels::U16(Plane::default()),
            (Make::Colors, Depth::Float) => Pixels::F32(Plane::default()),
            // There are no 32-bit inks.
            (Make::Inks, _) if wide => Pixels::C16(Plane::default(), Sheet::Colors),
            (Make::Inks, _) => Pixels::C8(Plane::default(), Sheet::Colors),
            (Make::Sheet, _) if wide => Pixels::S16(Plane::new(u16::MAX)),
            (Make::Sheet, _) => Pixels::S8(Plane::new(u8::MAX)),
        }
    }

    /// A plane holding `data` with its top-left corner at `rect.x, rect.y`.
    pub fn from_rect(store: impl Into<Store>, rect: IRect, data: &[Px]) -> Self {
        let mut pixels = Self::new(store);
        pixels.write_rect(rect, data);
        pixels
    }

    /// An 8-bit plane (text and shape renders) stored at `depth`.
    pub fn from_u8(plane: Plane<[u8; 4]>, depth: Depth) -> Self {
        let eight = Pixels::U8(plane);
        eight.convert(depth)
    }

    pub fn depth(&self) -> Depth {
        match self {
            Pixels::U8(_) | Pixels::C8(..) | Pixels::S8(_) => Depth::Eight,
            Pixels::U16(_) | Pixels::C16(..) | Pixels::S16(_) => Depth::Sixteen,
            Pixels::F32(_) => Depth::Float,
        }
    }

    pub fn store(&self) -> Store {
        let make = match self {
            Pixels::C8(..) | Pixels::C16(..) => Make::Inks,
            Pixels::S8(_) | Pixels::S16(_) => Make::Sheet,
            _ => Make::Colors,
        };
        Store {
            depth: self.depth(),
            make,
        }
    }

    /// Chooses the sheet of a CMYK picture that `Px` blocks stand for.
    pub fn look_at(&mut self, sheet: Sheet) {
        if let Pixels::C8(_, s) | Pixels::C16(_, s) = self {
            *s = sheet;
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Px {
        seen!(self, p => p.get(x, y).to_px(), s => s.view(p.get(x, y).to_ink()))
    }

    /// The pixel as 8-bit, rounded and clamped to 0..1.
    pub fn get8(&self, x: i32, y: i32) -> [u8; 4] {
        crate::color::from_f32(self.get(x, y))
    }

    pub fn set8(&mut self, x: i32, y: i32, value: [u8; 4]) {
        self.set(x, y, crate::color::to_f32(value));
    }

    pub fn set(&mut self, x: i32, y: i32, value: Px) {
        seen!(self, p => p.set(x, y, Sample::from_px(value)), s => ink::put(p, *s, (x, y), value));
    }

    pub fn read_rect(&self, rect: IRect) -> Vec<Px> {
        seen!(self, p => map(&p.read_rect(rect), |v| v.to_px()), s => ink::read(p, *s, rect))
    }

    /// `read_rect` of a given sheet, or of the one chosen.
    pub fn read_on(&self, sheet: Option<Sheet>, rect: IRect) -> Vec<Px> {
        match (self, sheet) {
            (Pixels::C8(p, _), Some(s)) => ink::read(p, s, rect),
            (Pixels::C16(p, _), Some(s)) => ink::read(p, s, rect),
            _ => self.read_rect(rect),
        }
    }

    pub fn write_rect(&mut self, rect: IRect, data: &[Px]) {
        seen!(
            self,
            p => p.write_rect(rect, &map(data, |v| Sample::from_px(*v))),
            s => ink::write(p, *s, rect, data)
        );
    }

    /// All five numbers of CMYK pixels. Others have no black to give, which
    /// is a black of bare paper.
    pub fn read_inks(&self, rect: IRect) -> Vec<InkPx> {
        match self {
            Pixels::C8(p, _) => map(&p.read_rect(rect), |v| v.to_ink()),
            Pixels::C16(p, _) => map(&p.read_rect(rect), |v| v.to_ink()),
            _ => map(&self.read_rect(rect), |p| [p[0], p[1], p[2], p[3], 1.0]),
        }
    }

    pub fn write_inks(&mut self, rect: IRect, data: &[InkPx]) {
        match self {
            Pixels::C8(p, _) => p.write_rect(rect, &map(data, |v| InkSample::from_ink(*v))),
            Pixels::C16(p, _) => p.write_rect(rect, &map(data, |v| InkSample::from_ink(*v))),
            _ => self.write_rect(rect, &map(data, |p| Sheet::Colors.view(*p))),
        }
    }

    /// Takes over the black of `black`, which had the same done to it.
    pub fn join_black(&mut self, black: &Self) {
        match (self, black) {
            (Pixels::C8(a, _), Pixels::C8(b, _)) => ink::join(a, b),
            (Pixels::C16(a, _), Pixels::C16(b, _)) => ink::join(a, b),
            _ => {}
        }
    }

    /// Applies `f` to every pixel in `rect`, writing back only changed tiles.
    pub fn update_rect(&mut self, rect: IRect, mut f: impl FnMut(i32, i32, Px) -> Px) {
        seen!(
            self,
            p => p.update_rect(rect, |x, y, v| Sample::from_px(f(x, y, v.to_px()))),
            s => ink::update(p, *s, rect, f)
        );
    }
}

#[cfg(test)]
#[path = "pixels_tests.rs"]
mod tests;
