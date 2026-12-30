//! Fixed ratio and fixed size for the rectangular and elliptical marquees.

use photogon_core::IRect;

use super::pick::{MarqueeStyle, PickOptions};

/// The marquee for a drag from `anchor` to `to` under `options`. Shift makes
/// it square and Alt grows it from the centre, except in Fixed Size where the
/// click places the whole rectangle.
pub fn styled(
    anchor: (f32, f32),
    to: (f32, f32),
    square: bool,
    centred: bool,
    options: &PickOptions,
) -> IRect {
    let (dx, dy) = (to.0 - anchor.0, to.1 - anchor.1);
    match options.marquee {
        MarqueeStyle::FixedSize => {
            // The rectangle follows the pointer, which is its top left corner
            // (its centre with Alt).
            let (w, h) = (options.fixed_size.0 as i32, options.fixed_size.1 as i32);
            let (x, y) = (to.0.round() as i32, to.1.round() as i32);
            if centred {
                IRect::new(x - w / 2, y - h / 2, w, h)
            } else {
                IRect::new(x, y, w, h)
            }
        }
        MarqueeStyle::FixedRatio => {
            let (rw, rh) = (options.ratio.0.max(0.01), options.ratio.1.max(0.01));
            // The longer side of the drag, measured in ratio units, rules.
            let unit = (dx.abs() / rw).max(dy.abs() / rh);
            let (w, h) = (unit * rw, unit * rh);
            let (ex, ey) = (w.copysign(dx), h.copysign(dy));
            let start = if centred {
                (anchor.0 - ex, anchor.1 - ey)
            } else {
                anchor
            };
            IRect::from_corners(
                start.0.round() as i32,
                start.1.round() as i32,
                (anchor.0 + ex).round() as i32,
                (anchor.1 + ey).round() as i32,
            )
        }
        MarqueeStyle::Normal => {
            let (mut dx, mut dy) = (dx, dy);
            if square {
                let side = dx.abs().max(dy.abs());
                (dx, dy) = (side.copysign(dx), side.copysign(dy));
            }
            let start = if centred {
                (anchor.0 - dx, anchor.1 - dy)
            } else {
                anchor
            };
            IRect::from_corners(
                start.0.round() as i32,
                start.1.round() as i32,
                (anchor.0 + dx).round() as i32,
                (anchor.1 + dy).round() as i32,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(style: MarqueeStyle) -> PickOptions {
        PickOptions {
            marquee: style,
            ratio: (16.0, 9.0),
            fixed_size: (50, 20),
            ..PickOptions::default()
        }
    }

    #[test]
    fn normal_matches_the_plain_drag_and_shift_squares_it() {
        let o = with(MarqueeStyle::Normal);
        assert_eq!(
            styled((10.0, 10.0), (40.0, 30.0), false, false, &o),
            IRect::new(10, 10, 30, 20)
        );
        assert_eq!(
            styled((10.0, 10.0), (40.0, 30.0), true, false, &o),
            IRect::new(10, 10, 30, 30)
        );
        assert_eq!(
            styled((50.0, 50.0), (60.0, 55.0), false, true, &o),
            IRect::new(40, 45, 20, 10)
        );
    }

    #[test]
    fn fixed_ratio_keeps_the_ratio_in_every_direction() {
        let o = with(MarqueeStyle::FixedRatio);
        let r = styled((100.0, 100.0), (260.0, 130.0), false, false, &o);
        assert_eq!((r.w, r.h), (160, 90));
        let up_left = styled((100.0, 100.0), (20.0, 90.0), false, false, &o);
        assert_eq!((up_left.w, up_left.h, up_left.x), (80, 45, 20));
        let centred = styled((100.0, 100.0), (132.0, 100.0), false, true, &o);
        assert_eq!((centred.w, centred.h, centred.x), (64, 36, 68));
    }

    #[test]
    fn fixed_size_ignores_the_drag_distance() {
        let o = with(MarqueeStyle::FixedSize);
        assert_eq!(
            styled((0.0, 0.0), (30.0, 40.0), false, false, &o),
            IRect::new(30, 40, 50, 20)
        );
        assert_eq!(
            styled((0.0, 0.0), (30.0, 40.0), false, true, &o),
            IRect::new(5, 30, 50, 20)
        );
    }
}
