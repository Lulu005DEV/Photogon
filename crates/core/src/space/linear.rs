//! 32-bit pictures: the numbers are amounts of light, and white is not the
//! end of them. Layers mix as light does, and nothing here clips highlights.

use super::adjust::Rule;
use super::{Own, Space, adjust_light};
use crate::adjust::Adjustment;
use crate::blend::{self, BlendMode, over_filled_by};
use crate::color::luma;
use crate::depth::Px;
use crate::geom::IRect;
use crate::tile::Pixels;
use crate::transfer::{encode_pixel, linear_to_srgb, srgb_to_linear};

/// Red, green and blue as amounts of light.
#[derive(Clone, Copy)]
pub struct Linear;

fn lum(c: [f32; 3]) -> f32 {
    luma(c[0], c[1], c[2])
}

fn spread(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

/// `c` as bright as `l`. Only what falls below black gives up color.
pub(super) fn with_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    let c = c.map(|v| v + d);
    let min = c[0].min(c[1]).min(c[2]);
    if min >= 0.0 {
        return c;
    }
    c.map(|v| (l + (v - l) * l / (l - min).max(1e-6)).max(0.0))
}

fn with_spread(c: [f32; 3], s: f32) -> [f32; 3] {
    let (min, range) = (c[0].min(c[1]).min(c[2]), spread(c));
    if range <= 0.0 {
        return [0.0; 3];
    }
    c.map(|v| (v - min) * s / range)
}

/// The blended color. Modes that 32-bit pictures do not have, which older
/// files may still use, are worked out on the picture as it looks.
pub fn mix(mode: BlendMode, b: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    use BlendMode as M;
    let each = |f: fn(f32, f32) -> f32| [0, 1, 2].map(|i| f(b[i], s[i]));
    match mode {
        M::LinearDodge => each(|b, s| b + s),
        M::Subtract => each(|b, s| b - s),
        M::Divide => each(|b, s| if b <= 0.0 { 0.0 } else { b / s.max(1e-5) }),
        M::Darken | M::Multiply | M::Lighten | M::Difference => blend::mix(mode, b, s),
        M::DarkerColor | M::LighterColor => blend::mix(mode, b, s),
        M::Hue => with_lum(with_spread(s, spread(b)), lum(b)),
        M::Saturation => with_lum(with_spread(b, spread(s)), lum(b)),
        M::Color => with_lum(s, lum(b)),
        M::Luminosity => with_lum(b, lum(s)),
        _ => {
            let seen = |c: [f32; 3]| c.map(|v| linear_to_srgb(v).clamp(0.0, 1.0));
            blend::mix(mode, seen(b), seen(s)).map(srgb_to_linear)
        }
    }
}

impl Space for Linear {
    type Px = Px;
    const COLORS: &'static [usize] = &[0, 1, 2];

    fn over(dst: Px, src: Px, mode: BlendMode, fill: f32) -> Px {
        over_filled_by(dst, src, mode, fill, mix)
    }

    /// As it looks, so that Blend If means the same as in other pictures.
    fn gray(p: Px) -> f32 {
        let [r, g, b, _] = encode_pixel(p);
        luma(r, g, b)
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

    fn mapper(adjustment: &Adjustment, _: &Own) -> Rule<Px> {
        adjust_light::rule(adjustment)
    }

    fn whole(a: &Adjustment, own: &Own, rect: IRect, px: &[Px]) -> Option<Vec<Px>> {
        a.looks_around().then(|| {
            let done = a.whole(rect, &own.shown(px.to_vec()));
            own.colors(done.unwrap_or_default())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_add_up_beyond_white() {
        let (b, s) = ([3.0, 0.5, 0.0], [2.0, 0.25, 1.0]);
        assert_eq!(mix(BlendMode::LinearDodge, b, s), [5.0, 0.75, 1.0]);
        assert_eq!(mix(BlendMode::Multiply, b, s), [6.0, 0.125, 0.0]);
        assert_eq!(mix(BlendMode::Subtract, b, s), [1.0, 0.25, -1.0]);
        let l = mix(BlendMode::Luminosity, [0.2, 0.2, 0.2], [4.0, 4.0, 4.0]);
        assert!(l.iter().all(|v| (v - 4.0).abs() < 1e-5), "{l:?}");
    }
}
