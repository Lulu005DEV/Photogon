//! The handles of the Blur Gallery filters: where they sit on the picture,
//! and what each one changes when it is dragged. The dialog draws them on
//! the canvas; the maths lives here so it can be tested.

use super::Fx;
use super::kinds::FxKind;
use crate::geom::IRect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    /// Which handle of the filter this is (see `drag`).
    pub id: usize,
    /// Canvas pixels.
    pub at: (f32, f32),
    pub name: &'static str,
}

fn to_pixels(f: IRect, x: f32, y: f32) -> (f32, f32) {
    (
        f.x as f32 + x / 100.0 * f.w as f32,
        f.y as f32 + y / 100.0 * f.h as f32,
    )
}

fn to_percent(f: IRect, p: (f32, f32)) -> (f32, f32) {
    let pc = |v: f32, o: i32, n: i32| ((v - o as f32) / n.max(1) as f32 * 100.0).clamp(0.0, 100.0);
    (pc(p.0, f.x, f.w), pc(p.1, f.y, f.h))
}

fn handle(id: usize, at: (f32, f32), name: &'static str) -> Handle {
    Handle { id, at, name }
}

/// The handles a filter shows on the picture; none for other filters.
pub fn handles(fx: &Fx, f: IRect) -> Vec<Handle> {
    let v = &fx.values;
    let w = f.w as f32;
    let centre = to_pixels(f, v[0], v[1]);
    let along = |angle: f32, dist: f32| {
        let (s, c) = angle.to_radians().sin_cos();
        (centre.0 + c * dist, centre.1 + s * dist)
    };
    match fx.kind {
        FxKind::FieldBlur => (0..4)
            .filter(|n| v[n * 4] >= 0.5)
            .map(|n| handle(n, to_pixels(f, v[n * 4 + 1], v[n * 4 + 2]), "Pin"))
            .collect(),
        FxKind::IrisBlur => vec![
            handle(0, centre, "Center"),
            handle(1, along(v[4], v[2] / 100.0 * w), "Width"),
            handle(2, along(v[4] + 90.0, v[3] / 100.0 * w), "Height"),
        ],
        FxKind::TiltShiftBlur => {
            let band = v[3] / 100.0 * w;
            vec![
                handle(0, centre, "Center"),
                handle(1, along(v[2] + 90.0, band), "Sharp band"),
                handle(2, along(v[2] + 90.0, band + v[4] / 100.0 * w), "Feather"),
            ]
        }
        FxKind::SpinBlur => vec![
            handle(0, centre, "Center"),
            handle(1, along(0.0, v[2] / 100.0 * w), "Sharp radius"),
            handle(2, along(0.0, (v[2] + v[3]) / 100.0 * w), "Feather"),
        ],
        FxKind::PathBlur => vec![
            handle(0, to_pixels(f, v[0], v[1]), "Start"),
            handle(1, to_pixels(f, v[2], v[3]), "End"),
        ],
        _ => Vec::new(),
    }
}

/// Moves handle `id` to `to` (canvas pixels).
pub fn drag(fx: &mut Fx, f: IRect, id: usize, to: (f32, f32)) {
    let w = f.w.max(1) as f32;
    let (kind, centre) = (fx.kind, to_pixels(f, fx.values[0], fx.values[1]));
    let from_centre = (to.0 - centre.0, to.1 - centre.1);
    let v = &mut fx.values;
    let moved = to_percent(f, to);
    let pct = |d: f32| (d / w * 100.0).max(0.0);
    match (kind, id) {
        (FxKind::FieldBlur, n) if n < 4 => (v[n * 4 + 1], v[n * 4 + 2]) = moved,
        (FxKind::PathBlur, 0) => (v[0], v[1]) = moved,
        (FxKind::PathBlur, 1) => (v[2], v[3]) = moved,
        (FxKind::IrisBlur | FxKind::TiltShiftBlur | FxKind::SpinBlur, 0) => {
            (v[0], v[1]) = moved;
        }
        (FxKind::IrisBlur, _) => {
            let (s, c) = v[4].to_radians().sin_cos();
            let (u, t) = (
                from_centre.0 * c + from_centre.1 * s,
                -from_centre.0 * s + from_centre.1 * c,
            );
            let slot = if id == 1 { 2 } else { 3 };
            v[slot] = pct(if id == 1 { u } else { t }).clamp(1.0, 100.0);
        }
        (FxKind::TiltShiftBlur, _) => {
            let (s, c) = v[2].to_radians().sin_cos();
            let across = (-from_centre.0 * s + from_centre.1 * c).abs();
            if id == 1 {
                v[3] = pct(across).min(100.0);
            } else {
                v[4] = (pct(across) - v[3]).clamp(1.0, 100.0);
            }
        }
        (FxKind::SpinBlur, 1) => v[2] = pct(from_centre.0.hypot(from_centre.1)).min(100.0),
        (FxKind::SpinBlur, 2) => {
            let r = pct(from_centre.0.hypot(from_centre.1));
            v[3] = (r - v[2]).clamp(1.0, 100.0);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: IRect = IRect {
        x: 0,
        y: 0,
        w: 200,
        h: 100,
    };

    #[test]
    fn dragging_a_centre_moves_it_and_stays_inside_the_picture() {
        let mut fx = Fx::new(FxKind::IrisBlur);
        drag(&mut fx, FRAME, 0, (50.0, 25.0));
        assert_eq!((fx.values[0], fx.values[1]), (25.0, 25.0));
        drag(&mut fx, FRAME, 0, (900.0, -50.0));
        assert_eq!((fx.values[0], fx.values[1]), (100.0, 0.0));
    }

    #[test]
    fn a_radius_handle_sits_where_the_setting_says_and_dragging_it_sets_the_setting() {
        let mut fx = Fx::new(FxKind::IrisBlur);
        fx.values[4] = 0.0;
        let h = handles(&fx, FRAME);
        let width = h.iter().find(|h| h.name == "Width").unwrap();
        // Centre 100, 50; radius 25% of 200 = 50 px.
        assert!((width.at.0 - 150.0).abs() < 1e-3 && (width.at.1 - 50.0).abs() < 1e-3);
        drag(&mut fx, FRAME, 1, (170.0, 50.0));
        assert!((fx.values[2] - 35.0).abs() < 1e-3, "{}", fx.values[2]);
    }

    #[test]
    fn field_blur_shows_only_the_pins_that_are_on() {
        let mut fx = Fx::new(FxKind::FieldBlur);
        assert_eq!(handles(&fx, FRAME).len(), 1);
        fx.values[4] = 1.0;
        let all = handles(&fx, FRAME);
        assert_eq!(all.len(), 2);
        drag(&mut fx, FRAME, 1, (20.0, 10.0));
        assert_eq!((fx.values[5], fx.values[6]), (10.0, 10.0));
    }

    #[test]
    fn other_filters_have_no_handles() {
        assert!(handles(&Fx::new(FxKind::Clouds), FRAME).is_empty());
    }

    #[test]
    fn tilt_shift_edges_follow_the_band_and_the_feather() {
        let mut fx = Fx::new(FxKind::TiltShiftBlur);
        let edge = handles(&fx, FRAME)[1].at;
        assert!((edge.1 - 50.0 - 20.0).abs() < 1e-3, "{edge:?}");
        drag(&mut fx, FRAME, 2, (100.0, 50.0 + 60.0));
        assert!((fx.values[4] - 20.0).abs() < 1e-3, "{}", fx.values[4]);
    }
}
