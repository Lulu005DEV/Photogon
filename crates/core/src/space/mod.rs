//! What the numbers of a pixel mean, and how layers mix by it.
//!
//! All pictures but CMYK ones keep four numbers per pixel: three color values
//! and coverage. The color mode says what the three are. `Space` is that
//! meaning for the compositor, which is written once for all of them and
//! compiled for each, so RGB pictures run the code they always ran.

mod adjust;
mod adjust_lab;
mod adjust_light;
mod doc;
mod in_rgb;
pub mod inks;
pub mod lab;
mod letters;
mod linear;
mod look;
mod own;

pub use adjust::{Change, InkRows, Rule};
pub use doc::{Lay, LayWhole};
pub use letters::Letters;
pub use linear::Linear;
pub use own::{Kind, Own, Typed};

use std::ops::IndexMut;

use crate::adjust::{Adjustment, Mapper};
use crate::blend::{BlendMode, over_filled, over_filled_by};
use crate::color::luma;
use crate::depth::Px;
use crate::geom::IRect;
use crate::tile::{InkPx, Pixels};

/// A working pixel: numbers of which the fourth is the coverage.
pub trait Pixel: Copy + Default + Send + Sync + IndexMut<usize, Output = f32> + 'static {
    /// A pixel made number by number.
    fn each(f: impl FnMut(usize) -> f32) -> Self;
}

impl Pixel for Px {
    #[inline]
    fn each(f: impl FnMut(usize) -> f32) -> Self {
        std::array::from_fn(f)
    }
}

impl Pixel for InkPx {
    #[inline]
    fn each(f: impl FnMut(usize) -> f32) -> Self {
        std::array::from_fn(f)
    }
}

/// How one kind of picture mixes its pixels.
pub trait Space: Copy + Send + Sync + 'static {
    type Px: Pixel;
    /// Where the color values are; the fourth number is coverage.
    const COLORS: &'static [usize];

    /// Composites `src` over `dst`, both with their coverage. `src`'s already
    /// includes `fill`, the layer's fill opacity.
    fn over(dst: Self::Px, src: Self::Px, mode: BlendMode, fill: f32) -> Self::Px;
    /// The same for the edge of a letter. Only RGB and gray have a way of
    /// their own for that.
    fn over_type(d: Self::Px, s: Self::Px, mode: BlendMode, fill: f32, _: Letters) -> Self::Px {
        Self::over(d, s, mode, fill)
    }

    /// How bright a pixel looks, for Blend If.
    fn gray(p: Self::Px) -> f32;

    /// Settings' colors as own values.
    fn own(own: &Own, px: Vec<Px>) -> Vec<Self::Px>;

    fn read(pixels: &Pixels, rect: IRect) -> Vec<Self::Px>;

    fn write(pixels: &mut Pixels, rect: IRect, data: &[Self::Px]);

    /// Own values as sRGB, or as the picture's own RGB.
    fn shown(own: &Own, px: Vec<Self::Px>) -> Vec<Px>;

    /// An adjustment made ready for many pixels.
    type Change: Change<Self::Px>;
    fn mapper(adjustment: &Adjustment, own: &Own) -> Self::Change;

    /// Whether an adjustment cannot be done pixel by pixel.
    fn needs_area(a: &Adjustment, own: &Own) -> bool {
        let _ = own;
        a.looks_around()
    }

    /// All of an area at once, for those. `None` for the others.
    fn whole(a: &Adjustment, own: &Own, rect: IRect, px: &[Self::Px]) -> Option<Vec<Self::Px>>;
}

/// Red, green and blue; also gray, indexed and 32-bit pictures.
#[derive(Clone, Copy)]
pub struct Rgb;

/// Lightness, a and b.
#[derive(Clone, Copy)]
pub struct Lab;

/// Cyan, magenta, yellow and, after the coverage, black.
#[derive(Clone, Copy)]
pub struct Cmyk;

impl Space for Rgb {
    type Px = Px;
    const COLORS: &'static [usize] = &[0, 1, 2];

    #[inline]
    fn over(dst: Px, src: Px, mode: BlendMode, fill: f32) -> Px {
        over_filled(dst, src, mode, fill)
    }

    fn over_type(d: Px, s: Px, mode: BlendMode, fill: f32, letters: Letters) -> Px {
        letters.over(d, s, over_filled(d, [s[0], s[1], s[2], 1.0], mode, fill))
    }

    fn gray(p: Px) -> f32 {
        0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]
    }

    fn own(own: &Own, px: Vec<Px>) -> Vec<Px> {
        own.colors(px)
    }

    fn read(pixels: &Pixels, rect: IRect) -> Vec<Px> {
        pixels.read_rect(rect)
    }

    fn write(pixels: &mut Pixels, rect: IRect, data: &[Px]) {
        pixels.write_rect(rect, data);
    }

    fn shown(own: &Own, px: Vec<Px>) -> Vec<Px> {
        own.shown(px)
    }

    type Change = Mapper;

    fn mapper(adjustment: &Adjustment, own: &Own) -> Mapper {
        adjustment.mapper_in(own)
    }

    fn whole(a: &Adjustment, _: &Own, rect: IRect, px: &[Px]) -> Option<Vec<Px>> {
        a.whole(rect, px)
    }
}

impl Space for Lab {
    type Px = Px;
    const COLORS: &'static [usize] = &[0, 1, 2];

    fn over(dst: Px, src: Px, mode: BlendMode, fill: f32) -> Px {
        over_filled_by(dst, src, mode, fill, |m, b: [f32; 3], s| {
            lab::blend(m, b, s)
        })
    }

    fn gray(p: Px) -> f32 {
        p[0]
    }

    fn own(own: &Own, px: Vec<Px>) -> Vec<Px> {
        own.colors(px)
    }

    fn read(pixels: &Pixels, rect: IRect) -> Vec<Px> {
        pixels.read_rect(rect)
    }

    fn write(pixels: &mut Pixels, rect: IRect, data: &[Px]) {
        pixels.write_rect(rect, data);
    }

    fn shown(own: &Own, px: Vec<Px>) -> Vec<Px> {
        own.shown(px)
    }

    type Change = Rule<Px>;

    fn mapper(adjustment: &Adjustment, own: &Own) -> Rule<Px> {
        adjust_lab::lab(adjustment, own)
    }

    fn whole(a: &Adjustment, own: &Own, rect: IRect, px: &[Px]) -> Option<Vec<Px>> {
        a.looks_around().then(|| {
            let done = a.whole(rect, &own.shown(px.to_vec()));
            own.colors(done.unwrap_or_default())
        })
    }
}

impl Space for Cmyk {
    type Px = InkPx;
    const COLORS: &'static [usize] = &[0, 1, 2, 4];

    fn over(dst: InkPx, src: InkPx, mode: BlendMode, fill: f32) -> InkPx {
        over_filled_by(dst, src, mode, fill, inks::blend)
    }

    fn gray(p: InkPx) -> f32 {
        luma(p[0], p[1], p[2]) * p[4]
    }

    fn own(own: &Own, px: Vec<Px>) -> Vec<InkPx> {
        own.inks(&px)
    }

    fn read(pixels: &Pixels, rect: IRect) -> Vec<InkPx> {
        pixels.read_inks(rect)
    }

    fn write(pixels: &mut Pixels, rect: IRect, data: &[InkPx]) {
        pixels.write_inks(rect, data);
    }

    fn shown(own: &Own, px: Vec<InkPx>) -> Vec<Px> {
        own.shown_inks(&px)
    }

    type Change = Rule<InkPx>;

    fn mapper(adjustment: &Adjustment, own: &Own) -> Rule<InkPx> {
        adjust::cmyk(adjustment, own)
    }

    fn needs_area(a: &Adjustment, own: &Own) -> bool {
        a.looks_around() || adjust::needs_rgb(a, own)
    }

    fn whole(a: &Adjustment, own: &Own, rect: IRect, px: &[InkPx]) -> Option<Vec<InkPx>> {
        if a.looks_around() {
            let done = a.whole(rect, &own.shown_inks(px));
            return Some(adjust::through_rgb(a, own, px, done));
        }
        adjust::needs_rgb(a, own).then(|| adjust::through_rgb(a, own, px, None))
    }
}
