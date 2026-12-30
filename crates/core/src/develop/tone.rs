//! Light: contrast and the four regions, on the smooth base of the picture,
//! so that the detail on it stays. Photogon's own curves.

use super::knobs::{BLACKS, CLARITY, CONTRAST, HIGHLIGHTS, Knobs, SHADOWS, WHITES};
use super::space::smooth;

/// A smooth lift that begins and ends at nothing.
fn hill(x: f32, from: f32, top: f32, to: f32) -> f32 {
    if x < top {
        smooth(from, top, x)
    } else {
        1.0 - smooth(top, to, x)
    }
}

/// The base after the sliders. `v` is brightness in steps even to the eye,
/// where 1 is white; brighter is possible.
pub fn base(v: f32, k: &Knobs) -> f32 {
    let part = |i: usize| k.0[i] / 100.0;
    let mut x = v;
    let whites = part(WHITES);
    if whites != 0.0 {
        x *= 1.0 + whites * 0.28 * smooth(0.25, 1.0, x);
    }
    let blacks = part(BLACKS);
    if blacks != 0.0 {
        let deep = 1.0 - smooth(0.0, 0.5, x);
        x += blacks
            * 0.12
            * deep
            * if blacks > 0.0 {
                1.0
            } else {
                smooth(0.0, 0.05, x) + 0.4
            };
    }
    let highlights = part(HIGHLIGHTS);
    if highlights != 0.0 {
        x = if highlights < 0.0 {
            // What is above the middle is drawn towards it, the brightest
            // most, so that light above white comes back.
            let over = (x - 0.45).max(0.0);
            let kept = x.min(0.45) + over / (1.0 + over * 1.6);
            x + (kept - x) * -highlights
        } else {
            x + highlights * 0.17 * hill(x, 0.35, 0.74, 1.2)
        };
    }
    let shadows = part(SHADOWS);
    if shadows > 0.0 {
        let near = x.max(0.0);
        x += shadows * 0.32 * near.sqrt() * (1.0 - smooth(0.0, 0.62, near));
    } else if shadows < 0.0 {
        x *= 1.0 + shadows * 0.6 * (1.0 - smooth(0.05, 0.6, x));
    }
    let contrast = part(CONTRAST);
    if contrast != 0.0 {
        let y = x.clamp(0.0, 1.0);
        let bent = y + 0.46 * (y - 0.46) * 4.0 * y * (1.0 - y);
        let flat = 0.46 + (y - 0.46) * 0.55;
        let to = if contrast > 0.0 { bent } else { flat };
        x += (to - y) * contrast.abs();
    }
    x.max(0.0)
}

/// How much stronger the detail on the base gets.
pub fn detail(base: f32, k: &Knobs) -> f32 {
    let c = k.0[CLARITY] / 100.0;
    if c == 0.0 {
        return 1.0;
    }
    let middle = 0.35 + 0.65 * hill(base, 0.0, 0.45, 1.05);
    1.0 + c * middle * if c > 0.0 { 1.1 } else { 0.85 }
}

/// Bends what is brighter than white back under it. `soft` from 0 (cuts) to 1.
pub fn shoulder(v: f32, soft: f32) -> f32 {
    let knee = 1.0 - 0.3 * soft.clamp(0.0, 1.0);
    if v <= knee || knee >= 1.0 {
        return v.min(1.0);
    }
    let room = 1.0 - knee;
    knee + room * (1.0 - (-(v - knee) / room).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(i: usize, v: f32) -> Knobs {
        let mut k = Knobs::default();
        k.0[i] = v;
        k
    }

    #[test]
    fn nothing_set_changes_nothing() {
        for i in 0..=20 {
            let v = i as f32 / 20.0;
            assert_eq!(base(v, &Knobs::default()), v);
        }
    }

    #[test]
    fn a_brighter_place_never_ends_up_darker() {
        for i in [CONTRAST, HIGHLIGHTS, SHADOWS, WHITES, BLACKS] {
            for v in [-100.0, -40.0, 40.0, 100.0] {
                let k = with(i, v);
                let mut last = -1.0;
                for n in 0..=200 {
                    let y = base(n as f32 / 160.0, &k);
                    assert!(y >= last - 1e-4, "{i} {v} at {n}: {y} < {last}");
                    last = y;
                }
            }
        }
    }

    #[test]
    fn each_region_moves_its_own_part() {
        assert!(base(0.8, &with(HIGHLIGHTS, -100.0)) < 0.72);
        assert!((base(0.1, &with(HIGHLIGHTS, -100.0)) - 0.1).abs() < 1e-3);
        assert!(base(0.15, &with(SHADOWS, 100.0)) > 0.25);
        assert!((base(0.9, &with(SHADOWS, 100.0)) - 0.9).abs() < 1e-3);
        assert!(base(1.4, &with(HIGHLIGHTS, -100.0)) < 1.0, "comes back");
        assert!(shoulder(5.0, 1.0) <= 1.0 && shoulder(0.5, 1.0) == 0.5);
    }
}
