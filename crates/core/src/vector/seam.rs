//! How a shape's fill and stroke share the pixels they both touch.

use tiny_skia::{Pixmap, PremultipliedColorU8};

/// A pixel's colour times its alpha, and the alpha.
pub(super) type Pre = [f32; 4];

/// A stroke inside the edge: where the edge itself crosses a pixel, fill and
/// stroke are cut by the same amount, so no fill shows beside the stroke.
pub(super) fn within(fill: Pre, line: Pre) -> Pre {
    let whole = fill[3].max(line[3]);
    if whole <= 0.0 {
        return [0.0; 4];
    }
    let share = line[3] / whole;
    std::array::from_fn(|i| line[i] + fill[i] * (1.0 - share))
}

/// A stroke outside the edge: the two share a pixel side by side.
pub(super) fn beside(fill: Pre, line: Pre) -> Pre {
    let room = if fill[3] + line[3] > 1.0 {
        (1.0 - line[3]) / fill[3]
    } else {
        1.0
    };
    std::array::from_fn(|i| line[i] + fill[i] * room)
}

/// Puts `band` onto `map` pixel by pixel. Always true.
pub(super) fn join(map: &mut Pixmap, band: &Pixmap, mix: impl Fn(Pre, Pre) -> Pre) -> bool {
    let part = |p: &PremultipliedColorU8| [p.red(), p.green(), p.blue(), p.alpha()].map(f32::from);
    for (p, line) in map.pixels_mut().iter_mut().zip(band.pixels()) {
        if line.alpha() == 0 {
            continue;
        }
        let of = |p: &PremultipliedColorU8| part(p).map(|v| v / 255.0);
        let out = mix(of(p), of(line)).map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        let most = |v: u8| v.min(out[3]);
        if let Some(n) =
            PremultipliedColorU8::from_rgba(most(out[0]), most(out[1]), most(out[2]), out[3])
        {
            *p = n;
        }
    }
    true
}
