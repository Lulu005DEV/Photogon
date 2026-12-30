//! Changing an adjustment by dragging on the picture: Curves moves the level
//! under the pointer, Hue/Saturation and Black & White the color range.

use super::hue_sat::{LIMITS, range_weight};
use super::{Adjustment, spline};
use crate::color::rgb_to_hsl;

#[derive(Clone, Debug, PartialEq)]
enum What {
    /// The point of this curve at this input level.
    Curve { channel: usize, at: u8 },
    /// 0 is Master, then reds, yellows, greens, cyans, blues, magentas.
    Hue(usize),
    /// Reds, yellows, greens, cyans, blues, magentas.
    Gray(usize),
}

/// A drag that has begun: what it changes, and the settings before it.
#[derive(Clone, Debug, PartialEq)]
pub struct Hold {
    start: Adjustment,
    what: What,
}

/// Which of the six color ranges a color is in the middle of, or `None` for
/// a gray.
pub fn range_of(rgb: [f32; 3]) -> Option<usize> {
    let [r, g, b] = rgb.map(|v| v.clamp(0.0, 1.0));
    let (h, s, _) = rgb_to_hsl(r, g, b);
    if s < 0.02 {
        return None;
    }
    let weight = |i: &usize| range_weight(h * 360.0, LIMITS[*i]);
    (0..6).max_by(|a, b| weight(a).total_cmp(&weight(b)))
}

/// Points closer than this to the level picked are taken instead of adding
/// another one.
const NEAR: u8 = 5;

/// Begins a drag at a pixel of this color. `channel` is the curve being
/// edited. `None` for adjustments without an on-image tool.
pub fn hold(a: &Adjustment, channel: usize, rgb: [f32; 3]) -> Option<Hold> {
    let mut start = a.clone();
    let what = match &mut start {
        Adjustment::Curves(all) => {
            let channel = channel.min(3);
            let value = match channel {
                0 => crate::color::luma(rgb[0], rgb[1], rgb[2]),
                c => rgb[c - 1],
            };
            let mut at = (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let points = &mut all[channel];
            match points.iter().find(|p| p.0.abs_diff(at) < NEAR) {
                Some(p) => at = p.0,
                None => {
                    let y = spline(points)[usize::from(at)];
                    let index = points.partition_point(|p| p.0 < at);
                    points.insert(index, (at, y));
                }
            }
            What::Curve { channel, at }
        }
        Adjustment::HueSaturation { colorize, .. } => What::Hue(if *colorize {
            0
        } else {
            range_of(rgb).map_or(0, |r| r + 1)
        }),
        Adjustment::BlackWhite {
            weights, others, ..
        } => {
            others.get_or_insert_with(|| between(*weights));
            What::Gray(range_of(rgb)?)
        }
        _ => return None,
    };
    Some(Hold { start, what })
}

/// Yellows, cyans and magentas that do what three sliders alone do.
pub fn between([r, g, b]: [i32; 3]) -> [i32; 3] {
    [(r + g) / 2, (g + b) / 2, (r + b) / 2]
}

impl Hold {
    /// The channel or range the controls should show, counted as they do.
    pub fn channel(&self) -> Option<usize> {
        match self.what {
            What::Curve { .. } | What::Gray(_) => None,
            What::Hue(range) => Some(range),
        }
    }

    /// For Curves, which point is held.
    pub fn point(&self) -> Option<usize> {
        match (&self.what, &self.start) {
            (What::Curve { channel, at }, Adjustment::Curves(all)) => {
                all[*channel].iter().position(|p| p.0 == *at)
            }
            _ => None,
        }
    }

    /// The settings after dragging `right` and `up` this many screen points.
    /// With `hue`, Hue/Saturation turns the hue instead of the saturation.
    pub fn drag(&self, right: f32, up: f32, hue: bool) -> Adjustment {
        let mut a = self.start.clone();
        let across = right.round() as i32;
        match (&mut a, &self.what) {
            (Adjustment::Curves(all), What::Curve { channel, at }) => {
                if let Some(p) = all[*channel].iter_mut().find(|p| p.0 == *at) {
                    p.1 = (f32::from(p.1) + up).round().clamp(0.0, 255.0) as u8;
                }
            }
            (
                Adjustment::HueSaturation {
                    hue: h,
                    saturation,
                    ranges,
                    ..
                },
                What::Hue(range),
            ) => {
                let index = usize::from(!hue);
                let limit = if hue { 180 } else { 100 };
                let moved = |v: i32| (v + across).clamp(-limit, limit);
                if *range == 0 {
                    let v = if hue { h } else { saturation };
                    *v = moved(*v);
                } else {
                    let all = ranges.get_or_insert_default();
                    let v = &mut all[*range - 1][index];
                    *v = moved(*v);
                    if **all == [[0; 3]; 6] {
                        *ranges = None;
                    }
                }
            }
            (
                Adjustment::BlackWhite {
                    weights, others, ..
                },
                What::Gray(range),
            ) => {
                let v = match (range % 2, others) {
                    (1, Some(o)) => &mut o[range / 2],
                    _ => &mut weights[range / 2],
                };
                *v = (*v + across).clamp(-200, 300);
            }
            _ => {}
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_up_lifts_the_level_under_the_pointer() {
        let line = || vec![(0u8, 0u8), (255, 255)];
        let a = Adjustment::Curves([line(), line(), line(), line(), line()]);
        let gray = [100.0 / 255.0; 3];
        let held = hold(&a, 0, gray).expect("curves have the tool");
        assert_eq!(held.point(), Some(1));
        let Adjustment::Curves(all) = held.drag(0.0, 30.0, false) else {
            panic!("still curves");
        };
        assert_eq!(all[0], vec![(0, 0), (100, 130), (255, 255)]);
        // A second drag from nearly the same tone takes the same point.
        let again = hold(&Adjustment::Curves(all), 0, [102.0 / 255.0; 3]);
        assert_eq!(again.and_then(|h| h.point()), Some(1));
    }

    #[test]
    fn hue_and_gray_drags_change_the_range_of_the_color() {
        let blue = [0.1, 0.2, 0.9];
        let a = Adjustment::HueSaturation {
            hue: 0,
            saturation: 0,
            lightness: 0,
            colorize: false,
            ranges: None,
            limits: None,
        };
        let held = hold(&a, 0, blue).expect("the tool");
        assert_eq!(held.channel(), Some(5));
        let Adjustment::HueSaturation { ranges, .. } = held.drag(-40.0, 0.0, false) else {
            panic!("still hue and saturation");
        };
        assert_eq!(ranges.expect("a range")[4], [0, -40, 0]);
        assert_eq!(held.drag(0.0, 0.0, false), a);

        let a = Adjustment::BlackWhite {
            weights: [40, 40, 20],
            others: Some([60, 60, 80]),
            tint: None,
        };
        let yellow = hold(&a, 0, [0.9, 0.9, 0.1]).expect("the tool");
        let Adjustment::BlackWhite { others, .. } = yellow.drag(25.0, 0.0, false) else {
            panic!("still black and white");
        };
        assert_eq!(others, Some([85, 60, 80]));
        assert!(hold(&a, 0, [0.5; 3]).is_none(), "a gray has no range");
    }
}
