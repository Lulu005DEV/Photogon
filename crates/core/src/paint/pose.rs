//! Brush Pose: how the pen is held, set by hand for a mouse, or in place of
//! what a pen tells.

use serde::{Deserialize, Serialize};

use super::pen::Pen;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pose {
    pub enabled: bool,
    /// Lean to the left (-1) or right (1).
    pub tilt_x: f32,
    /// Lean away (-1) or towards the hand (1).
    pub tilt_y: f32,
    /// Degrees the pen is turned.
    pub rotation: f32,
    /// How hard it presses, 0 to 1.
    pub pressure: f32,
    /// Use `pressure` even when a real pen reports its own.
    pub override_pressure: bool,
    /// The same for its lean and its turn.
    pub override_x: bool,
    pub override_y: bool,
    pub override_rotation: bool,
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            enabled: false,
            tilt_x: 0.0,
            tilt_y: 0.0,
            rotation: 0.0,
            pressure: 1.0,
            override_pressure: false,
            override_x: false,
            override_y: false,
            override_rotation: false,
        }
    }
}

impl Pose {
    /// The pressure to paint with. `pen` is what a real pen reports; a mouse
    /// reports nothing.
    pub fn pressure(&self, pen: Option<f32>) -> f32 {
        match pen {
            Some(p) if !(self.enabled && self.override_pressure) => p,
            _ if self.enabled => self.pressure.clamp(0.0, 1.0),
            _ => 1.0,
        }
    }

    /// What to paint with: what the pen tells, and the pose where that says
    /// nothing or is not to count.
    pub fn held(&self, real: Pen) -> Pen {
        if !self.enabled {
            return real;
        }
        let pick = |mine: f32, own: Option<f32>, over: bool| match own {
            Some(v) if !over => v,
            _ => mine,
        };
        Pen {
            pressure: if self.override_pressure {
                self.pressure
            } else {
                real.pressure
            },
            tilt: Some((
                pick(self.tilt_x, real.tilt.map(|t| t.0), self.override_x),
                pick(self.tilt_y, real.tilt.map(|t| t.1), self.override_y),
            )),
            rotation: Some(pick(self.rotation, real.rotation, self.override_rotation)),
            wheel: real.wheel,
        }
    }

    /// How far a pen held like this turns a solid tip, in radians, and how
    /// much shorter its lean makes it across (1 is not at all).
    pub fn lean(pen: &Pen) -> (f32, f32) {
        let turn = pen.rotation.unwrap_or(0.0).to_radians();
        let tilt = pen.lean().unwrap_or(0.0);
        (turn + pen.towards().unwrap_or(0.0), 1.0 - 0.7 * tilt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pose_stands_in_for_a_pen_and_can_overrule_one() {
        let off = Pose {
            pressure: 0.3,
            ..Pose::default()
        };
        assert_eq!((off.pressure(None), off.pressure(Some(0.6))), (1.0, 0.6));
        let on = Pose {
            enabled: true,
            ..off
        };
        assert_eq!((on.pressure(None), on.pressure(Some(0.6))), (0.3, 0.6));
        let over = Pose {
            override_pressure: true,
            ..on
        };
        assert_eq!(over.pressure(Some(0.6)), 0.3);
    }

    #[test]
    fn leaning_flattens_the_tip_along_the_lean() {
        let mut pose = Pose {
            tilt_y: 1.0,
            ..Pose::default()
        };
        let mouse = Pen::default();
        assert_eq!(pose.held(mouse), mouse, "off does nothing");
        pose.enabled = true;
        let (turn, squash) = Pose::lean(&pose.held(mouse));
        assert!((turn - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((squash - 0.3).abs() < 1e-5);
        // A real pen counts, unless it is overruled.
        let real = Pen {
            tilt: Some((0.5, 0.0)),
            ..mouse
        };
        assert_eq!(pose.held(real).tilt, Some((0.5, 0.0)));
        pose.override_y = true;
        assert_eq!(pose.held(real).tilt, Some((0.5, 1.0)));
    }
}
