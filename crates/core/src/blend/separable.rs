//! Per-channel blend functions (backdrop `b`, source `s`, both 0..1).

use super::BlendMode;

fn multiply(b: f32, s: f32) -> f32 {
    b * s
}

fn screen(b: f32, s: f32) -> f32 {
    b + s - b * s
}

fn color_dodge(b: f32, s: f32) -> f32 {
    if b <= 0.0 {
        0.0
    } else if s >= 1.0 {
        1.0
    } else {
        (b / (1.0 - s)).min(1.0)
    }
}

fn color_burn(b: f32, s: f32) -> f32 {
    if b >= 1.0 {
        1.0
    } else if s <= 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - b) / s).min(1.0)
    }
}

fn hard_light(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        multiply(b, 2.0 * s)
    } else {
        screen(b, 2.0 * s - 1.0)
    }
}

fn soft_light(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        b - (1.0 - 2.0 * s) * b * (1.0 - b)
    } else {
        let d = if b <= 0.25 {
            ((16.0 * b - 12.0) * b + 4.0) * b
        } else {
            b.sqrt()
        };
        b + (2.0 * s - 1.0) * (d - b)
    }
}

/// Burns with the darker half of `s` and dodges with the lighter. Unlike the
/// two modes on their own, black always gives black and white white, whatever
/// lies below.
fn vivid_light(b: f32, s: f32) -> f32 {
    if s <= 0.0 {
        0.0
    } else if s >= 1.0 {
        1.0
    } else if s <= 0.5 {
        1.0 - ((1.0 - b) / (2.0 * s)).min(1.0)
    } else {
        (b / (2.0 * (1.0 - s))).min(1.0)
    }
}

/// White where the two add up to more than white, black where to less. On the
/// line itself the darker or lighter half of the backdrop decides.
fn hard_mix(b: f32, s: f32) -> f32 {
    let over = b + s - 1.0;
    let white = over > 1e-6 || (over > -1e-6 && b > 0.5);
    if white { 1.0 } else { 0.0 }
}

/// Result for one colour channel. Modes handled elsewhere return the source.
#[inline]
pub fn channel(mode: BlendMode, b: f32, s: f32) -> f32 {
    use BlendMode as M;
    match mode {
        M::Darken => b.min(s),
        M::Multiply => multiply(b, s),
        M::ColorBurn => color_burn(b, s),
        M::LinearBurn => (b + s - 1.0).max(0.0),
        M::Lighten => b.max(s),
        M::Screen => screen(b, s),
        M::ColorDodge => color_dodge(b, s),
        M::LinearDodge => (b + s).min(1.0),
        M::Overlay => hard_light(s, b),
        M::SoftLight => soft_light(b, s),
        M::HardLight => hard_light(b, s),
        M::VividLight => vivid_light(b, s),
        M::LinearLight => (b + 2.0 * s - 1.0).clamp(0.0, 1.0),
        M::PinLight if s <= 0.5 => b.min(2.0 * s),
        M::PinLight => b.max(2.0 * s - 1.0),
        M::HardMix => hard_mix(b, s),
        M::Difference => (b - s).abs(),
        M::Exclusion => b + s - 2.0 * b * s,
        M::Subtract => (b - s).max(0.0),
        M::Divide if s <= 0.0 && b <= 0.0 => 0.0,
        M::Divide if s <= 0.0 => 1.0,
        M::Divide => (b / s).min(1.0),
        _ => s,
    }
}
