//! Giving a selection the soft edge that something else found (hair, fur)
//! without changing what lies well inside or outside it.

use crate::filter::distance::distance_to;

/// `mask` with the values of `soft` (0 to 1) near its edge. `reach` is how
/// far that goes to either side, in pixels. `None` if the two show different
/// things.
pub fn take_soft_edge(
    mask: &[u8],
    soft: &[f32],
    (w, h): (usize, usize),
    reach: f32,
) -> Option<Vec<u8>> {
    let on: Vec<bool> = mask.iter().map(|v| *v > 127).collect();
    let (mut both, mut either) = (0usize, 0usize);
    for (on, soft) in on.iter().zip(soft) {
        both += usize::from(*on && *soft > 0.5);
        either += usize::from(*on || *soft > 0.5);
    }
    if both * 2 < either || both == 0 {
        return None;
    }
    let off: Vec<bool> = on.iter().map(|v| !v).collect();
    let (outside, inside) = (distance_to(&on, w, h), distance_to(&off, w, h));
    let one = |i: usize| {
        let away = outside[i].max(inside[i]) / reach.max(1.0);
        // All of it up to three quarters of the way, then less and less.
        let much = ((1.0 - away) * 4.0).clamp(0.0, 1.0);
        let old = f32::from(mask[i]);
        (old + (soft[i].clamp(0.0, 1.0) * 255.0 - old) * much).round() as u8
    };
    Some((0..mask.len()).map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_edge_becomes_soft() {
        let (w, h) = (60, 20);
        let mask: Vec<u8> = (0..w * h)
            .map(|i| if i % w < 30 { 255 } else { 0 })
            .collect();
        let soft: Vec<f32> = (0..w * h)
            .map(|i| match i % w {
                5 => 0.0,
                x if x < 28 => 1.0,
                x if x < 36 => 0.6,
                50 => 1.0,
                _ => 0.0,
            })
            .collect();
        let out = take_soft_edge(&mask, &soft, (w, h), 10.0).unwrap_or_default();
        let row = &out[10 * w..11 * w];
        assert_eq!((row[5], row[50]), (255, 0), "far from the edge");
        assert_eq!((row[31], row[29]), (153, 153));
        let other: Vec<f32> = soft.iter().map(|v| 1.0 - v).collect();
        assert!(take_soft_edge(&mask, &other, (w, h), 10.0).is_none());
    }
}
