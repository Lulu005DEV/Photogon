//! What the hand holds: a mouse, which only presses, or a pen with its
//! pressure, its lean, its turn and its wheel.

use serde::{Deserialize, Serialize};

use super::parts::Control;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pen {
    /// 0 to 1.
    pub pressure: f32,
    /// Lean to the right and towards the hand, each -1 to 1. `None` when the
    /// device does not tell.
    pub tilt: Option<(f32, f32)>,
    /// How far it is turned about itself, in degrees.
    pub rotation: Option<f32>,
    /// The wheel or slider at its side, 0 to 1.
    pub wheel: Option<f32>,
}

impl Default for Pen {
    fn default() -> Self {
        Self::pressed(1.0)
    }
}

impl Pen {
    pub fn pressed(pressure: f32) -> Self {
        Self {
            pressure,
            tilt: None,
            rotation: None,
            wheel: None,
        }
    }

    /// How far it leans, from upright (0) to flat (1).
    pub fn lean(&self) -> Option<f32> {
        self.tilt.map(|(x, y)| x.hypot(y).min(1.0))
    }

    /// The way it leans, in radians.
    pub fn towards(&self) -> Option<f32> {
        self.tilt
            .filter(|(x, y)| x.hypot(*y) > 0.02)
            .map(|(x, y)| y.atan2(x))
    }

    /// A moment between this one and `next`.
    pub fn between(&self, next: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let both = |a: Option<f32>, b: Option<f32>| match (a, b) {
            (Some(a), Some(b)) => Some(mix(a, b)),
            (_, b) => b,
        };
        // The short way round.
        let turn = |a: f32, b: f32| a + ((b - a + 180.0).rem_euclid(360.0) - 180.0) * t;
        Self {
            pressure: mix(self.pressure, next.pressure),
            tilt: match (self.tilt, next.tilt) {
                (Some(a), Some(b)) => Some((mix(a.0, b.0), mix(a.1, b.1))),
                (_, b) => b,
            },
            rotation: match (self.rotation, next.rotation) {
                (Some(a), Some(b)) => Some(turn(a, b)),
                (_, b) => b,
            },
            wheel: both(self.wheel, next.wheel),
        }
    }

    /// What a control makes of it, 0 to 1. What the device does not tell
    /// counts as full, as a mouse has full pressure. `fade` is how much is
    /// left of the fading out.
    pub fn drive(&self, control: Control, least: f32, fade: f32) -> f32 {
        let v = match control {
            Control::Off => return 1.0,
            Control::Pressure => self.pressure,
            Control::Fade => fade,
            Control::Tilt => self.lean().unwrap_or(1.0),
            Control::Wheel => self.wheel.unwrap_or(1.0),
            Control::Rotation => self
                .rotation
                .map_or(1.0, |r| 1.0 - (r.rem_euclid(360.0) / 180.0 - 1.0).abs()),
        };
        least + (1.0 - least) * v.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mouse_is_a_pen_that_only_presses() {
        let mouse = Pen::pressed(0.5);
        assert_eq!(mouse.drive(Control::Pressure, 0.2, 1.0), 0.6);
        for c in [Control::Tilt, Control::Wheel, Control::Rotation] {
            assert_eq!(mouse.drive(c, 0.2, 0.0), 1.0, "{c:?}");
        }
    }

    #[test]
    fn tilt_wheel_and_turn_drive_a_setting() {
        let pen = Pen {
            pressure: 1.0,
            tilt: Some((0.3, 0.4)),
            rotation: Some(90.0),
            wheel: Some(0.25),
        };
        assert!((pen.drive(Control::Tilt, 0.0, 0.0) - 0.5).abs() < 1e-5);
        assert_eq!(pen.drive(Control::Wheel, 0.0, 0.0), 0.25);
        assert_eq!(pen.drive(Control::Rotation, 0.0, 0.0), 0.5);
        let later = Pen {
            rotation: Some(350.0),
            ..pen
        };
        let turned = Pen {
            rotation: Some(10.0),
            ..pen
        };
        assert_eq!(later.between(&turned, 0.5).rotation, Some(360.0));
    }
}
