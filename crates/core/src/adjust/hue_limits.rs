//! Moving the limits of a colour range of Hue/Saturation: by hand, and with
//! the three eyedroppers.

use super::hue_sat::{LIMITS, Limits, range_weight};

/// What an eyedropper does with the hue it is clicked on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// The range goes to the hue, as wide as it was.
    Set,
    Add,
    Subtract,
}

/// How far `h` is from the start of the range, going up, in degrees.
fn along(limits: Limits) -> [i16; 4] {
    limits.map(|v| (v - limits[0]).rem_euclid(360))
}

fn back(start: i16, along: [i16; 4]) -> Limits {
    along.map(|v| (start + v).rem_euclid(360))
}

/// The limits moved around the circle together.
pub fn turned(limits: Limits, by: i16) -> Limits {
    limits.map(|v| (v + by).rem_euclid(360))
}

/// Limit `which` moved `by` degrees, kept between its neighbours.
pub fn moved(limits: Limits, which: usize, by: i16) -> Limits {
    let mut at = along(limits);
    let low = if which == 0 {
        at[3] - 359
    } else {
        at[which - 1]
    };
    let high = if which == 3 { 359 } else { at[which + 1] };
    at[which] = (at[which] + by).clamp(low, high.max(low));
    back(limits[0], at)
}

/// The limits after an eyedropper was clicked on hue `h`, in degrees.
pub fn picked(limits: Limits, h: f32, reach: Reach) -> Limits {
    let hue = (h.round() as i16).rem_euclid(360);
    let at = along(limits);
    let place = (hue - limits[0]).rem_euclid(360);
    let nearer_end = place - at[3] <= 360 - place;
    match reach {
        Reach::Set => {
            let middle = (at[1] + at[2]) / 2;
            turned(limits, hue - limits[0] - middle)
        }
        // Outside: the nearer side, with its soft edge, moves out to it.
        Reach::Add if range_weight(h, limits) < 1.0 => {
            let (after, before) = if place > at[3] && !nearer_end {
                (false, 360 - place + at[1])
            } else if place < at[1] {
                (false, at[1] - place)
            } else {
                (true, place - at[2])
            };
            let room = (359 - at[3]).max(0);
            let by = before.clamp(0, room);
            if after {
                back(limits[0], [at[0], at[1], at[2] + by, at[3] + by])
            } else {
                back(limits[0] - by, [0, at[1], at[2] + by, at[3] + by])
            }
        }
        Reach::Subtract if place < at[3] => {
            // The side nearer to the hue comes in until the hue is out.
            if place <= at[3] - place {
                let start = place.min(at[2]);
                let soft = (start + at[1]).min(at[2]);
                back(limits[0], [start, soft, at[2], at[3]])
            } else {
                let end = place.max(at[1]);
                let soft = (end - (at[3] - at[2])).max(at[1]);
                back(limits[0], [at[0], at[1], soft, end])
            }
        }
        _ => limits,
    }
}

/// The limits of range `at` (0 is reds).
pub fn of(limits: &Option<Box<[Limits; 6]>>, at: usize) -> Limits {
    limits.as_ref().map_or(LIMITS, |l| **l)[at.min(5)]
}

/// Sets the limits of range `at`; the usual ones are kept as none at all.
pub fn set(limits: &mut Option<Box<[Limits; 6]>>, at: usize, to: Limits) {
    let mut all = limits.as_ref().map_or(LIMITS, |l| **l);
    all[at.min(5)] = to;
    *limits = (all != LIMITS).then(|| Box::new(all));
}

#[cfg(test)]
mod tests {
    use super::*;

    const REDS: Limits = LIMITS[0];

    #[test]
    fn a_range_goes_to_the_hue_that_was_picked() {
        assert_eq!(picked(REDS, 60.0, Reach::Set), LIMITS[1]);
        assert_eq!(picked(LIMITS[3], 0.0, Reach::Set), REDS);
    }

    #[test]
    fn add_takes_a_hue_in_and_subtract_takes_it_out() {
        for hue in [30.0, 80.0, 330.0, 280.0] {
            let wider = picked(REDS, hue, Reach::Add);
            assert_eq!(range_weight(hue, wider), 1.0, "{hue}: {wider:?}");
            assert_eq!(range_weight(0.0, wider), 1.0, "{hue}: {wider:?}");
        }
        for hue in [5.0, 25.0, 340.0, 355.0] {
            let less = picked(REDS, hue, Reach::Subtract);
            assert_eq!(range_weight(hue, less), 0.0, "{hue}: {less:?}");
        }
    }

    #[test]
    fn a_limit_stops_at_its_neighbours() {
        assert_eq!(moved(REDS, 1, 90), [315, 15, 15, 45]);
        assert_eq!(moved(REDS, 0, -30), [285, 345, 15, 45]);
        assert_eq!(moved(REDS, 3, -90), [315, 345, 15, 15]);
        assert_eq!(turned(REDS, 60), LIMITS[1]);
    }

    #[test]
    fn the_usual_limits_are_not_kept() {
        let mut all = None;
        set(&mut all, 0, [300, 345, 15, 45]);
        assert_eq!(of(&all, 0), [300, 345, 15, 45]);
        assert_eq!(of(&all, 1), LIMITS[1]);
        set(&mut all, 0, REDS);
        assert!(all.is_none());
    }
}
