//! Curves drawn by hand. One is kept as a point for every input level, which
//! the spline then passes through exactly.

use super::{CurvePoints, spline};

/// As many points as a curve of points may have.
pub const MOST_POINTS: usize = 16;

pub fn is_drawn(points: &[(u8, u8)]) -> bool {
    points.len() > MOST_POINTS
}

fn all(table: [u8; 256]) -> CurvePoints {
    (0..=255u8).zip(table).collect()
}

/// The curve as one drawn by hand, to go on drawing on.
pub fn drawn(points: &[(u8, u8)]) -> CurvePoints {
    all(spline(points))
}

/// Draws a straight stroke from one place to another.
pub fn stroke(points: &mut CurvePoints, from: (u8, u8), to: (u8, u8)) {
    let (a, b) = if from.0 <= to.0 {
        (from, to)
    } else {
        (to, from)
    };
    let span = f32::from(b.0 - a.0).max(1.0);
    for p in points.iter_mut().filter(|p| (a.0..=b.0).contains(&p.0)) {
        let t = f32::from(p.0 - a.0) / span;
        p.1 = (f32::from(a.1) + (f32::from(b.1) - f32::from(a.1)) * t).round() as u8;
    }
    if from.0 == to.0
        && let Some(p) = points.iter_mut().find(|p| p.0 == to.0)
    {
        p.1 = to.1;
    }
}

/// A drawn curve with its bumps evened out a little.
pub fn smoothed(points: &[(u8, u8)]) -> CurvePoints {
    const REACH: i32 = 6;
    let table = spline(points);
    let near = |i: i32| {
        // Closer to the ends it reaches less far, so that they stay put.
        let reach = REACH.min(i).min(255 - i);
        let sum: i32 = (i - reach..=i + reach)
            .map(|k| i32::from(table[k as usize]))
            .sum();
        (sum as f32 / (2 * reach + 1) as f32).round() as u8
    };
    all(std::array::from_fn(|i| near(i as i32)))
}

/// A drawn curve as one of few points.
pub fn pointed(points: &[(u8, u8)]) -> CurvePoints {
    if !is_drawn(points) {
        return points.to_vec();
    }
    let table = spline(points);
    (0..MOST_POINTS)
        .map(|i| i * 255 / (MOST_POINTS - 1))
        .map(|x| (x as u8, table[x]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawn_curve_is_followed_exactly_and_can_be_made_points_again() {
        let mut c = drawn(&[(0, 0), (255, 255)]);
        assert!(is_drawn(&c));
        stroke(&mut c, (100, 200), (50, 0));
        let table = spline(&c);
        assert_eq!((table[50], table[75], table[100]), (0, 100, 200));
        assert_eq!((table[49], table[101]), (49, 101));
        let soft = spline(&smoothed(&c));
        assert!(soft[50] > 0 && soft[100] < 200);
        assert_eq!((soft[0], soft[255]), (0, 255));
        let few = pointed(&c);
        assert_eq!(few.len(), MOST_POINTS);
        assert_eq!(few[0], (0, 0));
        assert_eq!(few[15], (255, 255));
    }
}
