//! Laying one buffer of pixels on another.

use crate::blend::BlendMode;
use crate::geom::IRect;
use crate::space::{Letters, Pixel, Space};

/// Mixes two straight-alpha colours in premultiplied space.
pub(super) fn lerp<P: Pixel>(a: P, b: P, t: f32) -> P {
    if t >= 1.0 {
        return b;
    }
    let alpha = a[3] + (b[3] - a[3]) * t;
    if alpha <= 0.0 {
        return P::default();
    }
    P::each(|i| match i {
        3 => alpha,
        i => (a[i] * a[3] * (1.0 - t) + b[i] * b[3] * t) / alpha,
    })
}

/// The blend mode, the fill opacity that is already in the source's alpha, and
/// how the edges of letters are mixed, if it is type.
pub(super) type Way = (BlendMode, f32, Option<Letters>);

/// `source` over `dst`, one pixel each.
#[inline]
pub(super) fn over<S: Space>(dst: S::Px, src: S::Px, (mode, fill, letters): Way) -> S::Px {
    match letters {
        Some(letters) if src[3] > 0.0 && src[3] < 1.0 => {
            S::over_type(dst, src, mode, fill, letters)
        }
        _ => S::over(dst, src, mode, fill),
    }
}

/// Blends `source` into `acc`.
pub(super) fn blend_into<S: Space>(
    acc: &mut [S::Px],
    source: &[S::Px],
    rect: IRect,
    opacity: f32,
    way: Way,
) {
    let w = rect.w.max(1) as usize;
    for (i, (dst, src)) in acc.iter_mut().zip(source).enumerate() {
        let mut s = *src;
        s[3] *= opacity;
        if way.0 == BlendMode::Dissolve {
            let x = rect.x + (i % w) as i32;
            let y = rect.y + (i / w) as i32;
            s[3] = if noise(x, y) < s[3] { 1.0 } else { 0.0 };
        }
        *dst = over::<S>(*dst, s, way);
    }
}

/// Stable pseudo-random value in 0..1 for a canvas position.
pub(super) fn noise(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h >> 8) as f32 / 16_777_216.0
}
