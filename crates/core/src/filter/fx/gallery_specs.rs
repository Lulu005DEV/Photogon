//! The parameters and names of the Blur Gallery filters: Field, Iris,
//! Tilt-Shift, Spin and Path blur.

use super::kinds::FxKind;
use super::spec::{Group, Param, Reach, Spec};

macro_rules! pin {
    ($n:literal, $on:literal, $x:literal, $y:literal, $blur:literal) => {
        [
            Param::check(concat!("Pin ", $n), $on),
            Param::float(concat!("Pin ", $n, " x (%)"), 0.0, 100.0, $x),
            Param::float(concat!("Pin ", $n, " y (%)"), 0.0, 100.0, $y),
            Param::float(concat!("Pin ", $n, " blur (px)"), 0.0, 200.0, $blur),
        ]
    };
}

const PINS: [[Param; 4]; 4] = [
    pin!("1", true, 50.0, 50.0, 15.0),
    pin!("2", false, 12.0, 12.0, 0.0),
    pin!("3", false, 88.0, 12.0, 0.0),
    pin!("4", false, 50.0, 90.0, 0.0),
];

static FIELD: Spec = Spec::new(
    "Field Blur",
    Group::Blur,
    &[
        PINS[0][0], PINS[0][1], PINS[0][2], PINS[0][3], PINS[1][0], PINS[1][1], PINS[1][2],
        PINS[1][3], PINS[2][0], PINS[2][1], PINS[2][2], PINS[2][3], PINS[3][0], PINS[3][1],
        PINS[3][2], PINS[3][3],
    ],
)
.reach(Reach::Fixed(200))
.spreads()
.basic()
.tip("Up to four pins, each with its own blur; the blur between them is a weighted mix. Gaussian only: no bokeh, light or noise settings.");

static IRIS: Spec = Spec::new(
    "Iris Blur",
    Group::Blur,
    &[
        Param::float("Center x (%)", 0.0, 100.0, 50.0),
        Param::float("Center y (%)", 0.0, 100.0, 50.0),
        Param::float("Radius x (% of width)", 1.0, 100.0, 25.0),
        Param::float("Radius y (% of width)", 1.0, 100.0, 18.0),
        Param::angle("Angle", 0.0),
        Param::float("Feather (%)", 1.0, 200.0, 60.0),
        Param::float("Blur (px)", 0.0, 200.0, 20.0),
    ],
)
.reach(Reach::Fixed(200))
.spreads()
.basic()
.tip("Sharp inside an ellipse and blurred outside it. One ellipse, Gaussian blur only.");

static TILT: Spec = Spec::new(
    "Tilt-Shift Blur",
    Group::Blur,
    &[
        Param::float("Center x (%)", 0.0, 100.0, 50.0),
        Param::float("Center y (%)", 0.0, 100.0, 50.0),
        Param::angle("Angle", 0.0),
        Param::float("Sharp band (% of width)", 0.0, 100.0, 10.0),
        Param::float("Feather (% of width)", 1.0, 100.0, 15.0),
        Param::float("Blur (px)", 0.0, 200.0, 20.0),
    ],
)
.reach(Reach::Fixed(200))
.spreads()
.basic()
.tip("A sharp band across the picture that fades into blur on both sides. No distortion control.");

static SPIN: Spec = Spec::new(
    "Spin Blur",
    Group::Blur,
    &[
        Param::float("Center x (%)", 0.0, 100.0, 50.0),
        Param::float("Center y (%)", 0.0, 100.0, 50.0),
        Param::float("Sharp radius (% of width)", 0.0, 100.0, 10.0),
        Param::float("Feather (% of width)", 1.0, 100.0, 25.0),
        Param::float("Blur angle", 0.0, 90.0, 12.0),
    ],
)
.reach(Reach::Whole)
.spreads()
.basic()
.tip("Blurs around a center, more the farther out. One center, no strobe or flash settings.");

static PATH: Spec = Spec::new(
    "Path Blur",
    Group::Blur,
    &[
        Param::float("Start x (%)", 0.0, 100.0, 25.0),
        Param::float("Start y (%)", 0.0, 100.0, 50.0),
        Param::float("End x (%)", 0.0, 100.0, 75.0),
        Param::float("End y (%)", 0.0, 100.0, 50.0),
        Param::float("Blur length (px)", 0.0, 400.0, 40.0),
        Param::float("Fade away from path (% of width)", 1.0, 200.0, 40.0),
    ],
)
.reach(Reach::Fixed(400))
.spreads()
.basic()
.tip("Blurs along one straight line, strongest on it and fading away from it. No curves, several paths or speed effects.");

pub(super) fn spec(kind: FxKind) -> Option<&'static Spec> {
    match kind {
        FxKind::FieldBlur => Some(&FIELD),
        FxKind::IrisBlur => Some(&IRIS),
        FxKind::TiltShiftBlur => Some(&TILT),
        FxKind::SpinBlur => Some(&SPIN),
        FxKind::PathBlur => Some(&PATH),
        _ => None,
    }
}
