//! Where the marks of a ruler go.

use photogon_core::units::Unit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Major,
    Mid,
    Minor,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// Document pixels.
    pub px: f32,
    /// In the ruler's unit.
    pub value: f64,
    pub size: Size,
}

/// The least distance, in screen points, between two labelled marks.
const LABEL_GAP: f64 = 60.0;
/// The least distance between two small marks; closer ones are left out.
const MINOR_GAP: f64 = 4.0;

/// A step of 1, 2 or 5 times a power of ten that is at least `least`, and how
/// many small marks fit in it.
fn step(least: f64) -> (f64, i64) {
    let base = 10f64.powf(least.log10().floor());
    [(1.0, 10), (2.0, 4), (5.0, 5), (10.0, 10)]
        .into_iter()
        .map(|(m, subs)| (m * base, subs))
        .find(|(s, _)| *s >= least)
        .unwrap_or((10.0 * base, 10))
}

/// The marks between `first` and `last` (document pixels) for a ruler in a
/// unit worth `per_px` of itself per pixel, drawn `pts_per_px` points per pixel.
pub fn ticks(first: f32, last: f32, per_px: f64, pts_per_px: f32) -> Vec<Tick> {
    let pts_per_unit = f64::from(pts_per_px) / per_px;
    if !(pts_per_unit.is_finite() && pts_per_unit > 0.0) {
        return Vec::new();
    }
    let (major, subs) = step(LABEL_GAP / pts_per_unit);
    let subs = if major / subs as f64 * pts_per_unit >= MINOR_GAP {
        subs
    } else {
        1
    };
    let small = major / subs as f64;
    let (lo, hi) = (
        f64::from(first.min(last)) * per_px,
        f64::from(first.max(last)) * per_px,
    );
    let from = (lo / small).floor() as i64;
    let to = ((hi / small).ceil() as i64).min(from + 4000);
    (from..=to)
        .map(|i| {
            let value = i as f64 * small;
            let size = if i.rem_euclid(subs) == 0 {
                Size::Major
            } else if subs % 2 == 0 && i.rem_euclid(subs) == subs / 2 {
                Size::Mid
            } else {
                Size::Minor
            };
            Tick {
                px: (value / per_px) as f32,
                value,
                size,
            }
        })
        .collect()
}

/// A mark's number as the ruler writes it: whole in pixels, otherwise with
/// the decimals it needs (up to three).
pub fn label(value: f64, unit: Unit) -> String {
    if unit == Unit::Pixels {
        return format!("{}", value.round() as i64);
    }
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_at_least_sixty_points_apart_and_use_round_numbers() {
        // 1 point per pixel: a label every 100 pixels.
        let t = ticks(0.0, 400.0, 1.0, 1.0);
        let majors: Vec<f64> = t
            .iter()
            .filter(|t| t.size == Size::Major)
            .map(|t| t.value)
            .collect();
        assert_eq!(majors, vec![0.0, 100.0, 200.0, 300.0, 400.0]);
        // Zoomed in to 8 points a pixel, every 10 pixels is 80 points.
        let t = ticks(0.0, 40.0, 1.0, 8.0);
        let majors: Vec<f64> = t
            .iter()
            .filter(|t| t.size == Size::Major)
            .map(|t| t.value)
            .collect();
        assert_eq!(majors, vec![0.0, 10.0, 20.0, 30.0, 40.0]);
    }

    #[test]
    fn marks_are_never_closer_than_the_least_gap_and_small_ones_have_sizes() {
        for pts in [0.05_f32, 0.1, 0.5, 1.0, 4.0, 16.0] {
            let t = ticks(0.0, 2000.0, 1.0, pts);
            let gap = t
                .windows(2)
                .map(|w| (w[1].px - w[0].px) * pts)
                .fold(f32::MAX, f32::min);
            assert!(
                gap >= MINOR_GAP as f32 - 0.01,
                "{pts} points a pixel: gap {gap}"
            );
        }
        let far = ticks(0.0, 100.0, 1.0, 1.0);
        assert!(far.iter().any(|t| t.size == Size::Mid));
        assert!(far.iter().any(|t| t.size == Size::Minor));
        let near = ticks(0.0, 100.0, 1.0, 0.1);
        assert!(near.iter().any(|t| t.size == Size::Major));
    }

    #[test]
    fn other_units_land_on_round_values_in_that_unit() {
        // At 100 dpi an inch is 100 pixels; 1 point a pixel gives an inch label.
        let per_px = Unit::Inches.per_pixel(100.0);
        let t = ticks(0.0, 250.0, per_px, 1.0);
        let majors: Vec<f64> = t
            .iter()
            .filter(|t| t.size == Size::Major)
            .map(|t| t.value)
            .collect();
        assert!(
            majors.iter().all(|v| (v * 2.0).fract().abs() < 1e-9),
            "{majors:?}"
        );
        let first = t.iter().find(|t| t.value == 1.0).unwrap();
        assert!((first.px - 100.0).abs() < 1e-3);
    }

    #[test]
    fn labels_drop_needless_decimals() {
        assert_eq!(label(100.0, Unit::Pixels), "100");
        assert_eq!(label(0.5, Unit::Inches), "0.5");
        assert_eq!(label(2.0, Unit::Inches), "2");
        assert_eq!(label(-0.0, Unit::Inches), "0");
        assert_eq!(label(0.125, Unit::Inches), "0.125");
    }

    #[test]
    fn a_nonsense_scale_gives_no_marks() {
        assert!(ticks(0.0, 10.0, 1.0, 0.0).is_empty());
        assert!(ticks(0.0, 10.0, 0.0, 1.0).is_empty());
    }
}
