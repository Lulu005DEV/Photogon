//! The curves and tables of Shadows/Highlights. They were measured on
//! Photoshop 25.4 by the PhotoCraft project (see `NOTICE.md`); the reference
//! file with its usual settings comes out the same with them.

/// The two numbers of the Beta distribution that says which surroundings are
/// treated, for a Tone of 0, 5, 10... to 95.
const TONES: [(f32, f32); 20] = [
    (1.9468, 22.9366),
    (1.7770, 18.3471),
    (1.6403, 14.7559),
    (1.5270, 11.9346),
    (1.4269, 9.6467),
    (1.3470, 7.8430),
    (1.2807, 6.4038),
    (1.2240, 5.2384),
    (1.1772, 4.2967),
    (1.1373, 3.5350),
    (1.1021, 2.9109),
    (1.0755, 2.4186),
    (1.0508, 2.0189),
    (1.0307, 1.7034),
    (1.0140, 1.4583),
    (1.0015, 1.2758),
    (1.0, 1.1403),
    (1.0, 1.0510),
    (1.0, 1.0002),
    (1.0, 1.0),
];

/// Color above zero: how strongly it works, and the power of the change.
const MORE: [(f32, f32); 10] = [
    (0.0, 0.0),
    (1.0, 0.1566),
    (2.0, 0.2271),
    (5.0, 0.3776),
    (10.0, 0.5653),
    (20.0, 0.8669),
    (40.0, 1.315),
    (60.0, 1.578),
    (75.0, 1.747),
    (100.0, 1.965),
];
const MORE_POWER: [(f32, f32); 5] = [
    (20.0, 1.0),
    (40.0, 0.99),
    (60.0, 0.94),
    (75.0, 0.905),
    (100.0, 0.87),
];
/// The same below zero.
const LESS: [(f32, f32); 5] = [
    (0.0, 0.0),
    (25.0, 0.494),
    (50.0, 0.813),
    (75.0, 1.027),
    (100.0, 1.212),
];
const LESS_POWER: f32 = 1.26;

/// Midtone: the setting, how strong its curve is, and its power.
const MIDDLE: [(f32, f32, f32); 11] = [
    (-100.0, -0.6955, 2.267),
    (-75.0, -0.5873, 2.362),
    (-50.0, -0.4429, 2.492),
    (-25.0, -0.2514, 2.667),
    (-10.0, -0.1088, 2.803),
    (0.0, 0.0, 2.9),
    (10.0, 0.1206, 3.016),
    (25.0, 0.3262, 3.216),
    (50.0, 0.7423, 3.625),
    (75.0, 1.2635, 4.160),
    (100.0, 1.9032, 4.850),
];

/// The value at `x` on straight lines between the points of `table`.
fn between(table: &[(f32, f32)], x: f32) -> f32 {
    let after = table.partition_point(|p| p.0 < x);
    match (after.checked_sub(1).map(|i| table[i]), table.get(after)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0),
        (Some(a), None) => a.1,
        (None, Some(b)) => b.1,
        (None, None) => 0.0,
    }
}

/// How much is treated where the surroundings have each of 256 brightnesses.
pub fn treated(tone: f32) -> Vec<f32> {
    let t = tone.clamp(0.0, 95.0) / 5.0;
    let i = (t as usize).min(TONES.len() - 2);
    let mix = |a: f32, b: f32| f64::from(a + (b - a) * (t - i as f32));
    let (from, to) = (TONES[i], TONES[i + 1]);
    let (a, b) = (mix(from.0, to.0), mix(from.1, to.1));
    // The density added up in small steps.
    const FINE: usize = 16;
    let steps = 255 * FINE;
    let density = |k: usize| {
        let x = (k as f64 + 0.5) / steps as f64;
        ((a - 1.0) * x.ln() + (b - 1.0) * (1.0 - x).ln()).exp()
    };
    let mut sums = vec![0.0];
    for level in 0..255 {
        let more: f64 = (0..FINE).map(|k| density(level * FINE + k)).sum();
        sums.push(sums[level] + more);
    }
    let all = sums[255].max(f64::MIN_POSITIVE);
    sums.iter().map(|s| (1.0 - s / all) as f32).collect()
}

/// The strength of the curve for an Amount from 0 to 100: from 0 to 3.
pub fn strength(amount: f32) -> f32 {
    let u = (amount.clamp(0.0, 100.0) / 100.0).powf(0.6216);
    if u <= 0.3 {
        u / 0.3
    } else {
        (1.0 + 20.0 * u) / 7.0
    }
}

/// The curve: `v` screened with itself, twice as often with each whole
/// `strength`.
pub fn lifted(strength: f32, v: f32) -> f32 {
    let whole = strength.floor().clamp(0.0, 2.0);
    let dark = (1.0 - v).clamp(0.0, 1.0);
    let once = dark.powi(1 << whole as i32);
    1.0 - (once + (once * once - once) * (strength - whole).clamp(0.0, 1.0))
}

/// How much farther from gray a color goes where the brightness changed by
/// `change`, a part of it.
pub fn color_gain(color: f32) -> impl Fn(f32) -> f32 {
    let up = color >= 0.0;
    let (much, power) = if up {
        (between(&MORE, color), between(&MORE_POWER, color))
    } else {
        (between(&LESS, -color), LESS_POWER)
    };
    move |change| {
        let by = much * change.powf(power);
        if up { by.exp() } else { (1.0 - by).max(0.0) }
    }
}

/// Midtone's curve on the brightness.
pub fn middle(amount: f32) -> impl Fn(f32) -> f32 {
    let much = between(&MIDDLE.map(|m| (m.0, m.1)), amount);
    let power = between(&MIDDLE.map(|m| (m.0, m.2)), amount);
    move |y| {
        if amount == 0.0 {
            return y;
        }
        let near = (4.0 * y * (1.0 - y)).max(0.0).powf(power);
        (y + much * (y - 0.5) * near).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curves_have_their_ends_where_they_should() {
        let all = treated(50.0);
        assert!(all[0] == 1.0 && all[255].abs() < 1e-6);
        assert!(all.windows(2).all(|w| w[0] >= w[1]));
        assert!((strength(100.0) - 3.0).abs() < 1e-4 && (strength(50.0) - 2.0).abs() < 0.01);
        // At full strength the curve is 1 - (1 - v)^8.
        assert!((lifted(3.0, 0.2) - (1.0 - 0.8f32.powi(8))).abs() < 1e-5);
        assert!((color_gain(0.0)(0.5) - 1.0).abs() < 1e-6);
        assert!(middle(50.0)(0.7) > 0.7 && middle(50.0)(0.3) < 0.3);
    }
}
