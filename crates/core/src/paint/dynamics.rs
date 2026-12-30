//! What changes along a stroke: Shape Dynamics and Transfer.

use super::parts::Control;
use serde::{Deserialize, Serialize};

/// What turns the tip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Turning {
    #[default]
    Off,
    Fade,
    Pressure,
    /// The way the pen leans.
    Tilt,
    Wheel,
    /// The way the stroke began.
    InitialDirection,
    /// The way the stroke goes.
    Direction,
    /// How the pen was turned when the stroke began.
    InitialRotation,
    /// How the pen is turned.
    Rotation,
}

impl Turning {
    pub const ALL: [(Self, &'static str); 9] = [
        (Self::Off, "Off"),
        (Self::Fade, "Fade"),
        (Self::Pressure, "Pen Pressure"),
        (Self::Tilt, "Pen Tilt"),
        (Self::Wheel, "Stylus Wheel"),
        (Self::InitialDirection, "Initial Direction"),
        (Self::Direction, "Direction"),
        (Self::InitialRotation, "Initial Rotation"),
        (Self::Rotation, "Rotation"),
    ];
}

/// How size, shape, opacity and flow change from dab to dab. Jitters are 0
/// to 1, where 1 is the whole range.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dynamics {
    pub size: Control,
    pub size_jitter: f32,
    /// Smallest size as a fraction of the full size.
    pub size_min: f32,
    pub flow: Control,
    pub flow_jitter: f32,
    pub flow_min: f32,
    pub opacity: Control,
    pub opacity_jitter: f32,
    pub opacity_min: f32,
    pub angle_jitter: f32,
    /// Turns the tip to follow the direction of the stroke. The same as
    /// `Turning::Direction`, as older brushes have it.
    pub follow_direction: bool,
    pub angle: Turning,
    pub roundness_jitter: f32,
    pub roundness: Control,
    pub roundness_min: f32,
    /// The size of a brush that leans all the way, 0 to 2 times its own, where
    /// the lean sets the size.
    pub tilt_scale: f32,
    /// The lean and the turn of the pen change the tip as if it were solid.
    pub projection: bool,
    /// Mirrors the tip left to right at random.
    pub flip_x: bool,
    /// Mirrors the tip top to bottom at random.
    pub flip_y: bool,
    /// Dabs it takes to fade out.
    pub fade_steps: f32,
    /// For the Mixer Brush.
    pub wet: Driven,
    pub mix: Driven,
}

/// A setting that changes along the stroke.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Driven {
    pub control: Control,
    pub jitter: f32,
    /// The least the control lets it fall to.
    pub least: f32,
}

impl Driven {
    pub fn is_active(&self) -> bool {
        self.control != Control::Off || self.jitter > 0.0
    }
}

impl Default for Dynamics {
    fn default() -> Self {
        Self {
            size: Control::Off,
            size_jitter: 0.0,
            size_min: 0.0,
            flow: Control::Off,
            flow_jitter: 0.0,
            flow_min: 0.0,
            opacity: Control::Off,
            opacity_jitter: 0.0,
            opacity_min: 0.0,
            angle_jitter: 0.0,
            follow_direction: false,
            angle: Turning::Off,
            roundness_jitter: 0.0,
            roundness: Control::Off,
            roundness_min: 0.25,
            tilt_scale: 1.0,
            projection: false,
            flip_x: false,
            flip_y: false,
            fade_steps: 25.0,
            wet: Driven::default(),
            mix: Driven::default(),
        }
    }
}

impl Dynamics {
    /// Shape Dynamics: size, angle, roundness or flips differ between dabs.
    pub fn shape_active(&self) -> bool {
        self.size != Control::Off
            || self.follow_direction
            || self.angle != Turning::Off
            || self.roundness != Control::Off
            || self.projection
            || self.flip_x
            || self.flip_y
            || self.size_jitter > 0.0
            || self.angle_jitter > 0.0
            || self.roundness_jitter > 0.0
    }

    /// What turns the tip, older brushes included.
    pub fn turning(&self) -> Turning {
        if self.follow_direction && self.angle == Turning::Off {
            Turning::Direction
        } else {
            self.angle
        }
    }

    /// The first dab has to wait until the stroke has a direction.
    pub fn waits(&self) -> bool {
        matches!(
            self.turning(),
            Turning::Direction | Turning::InitialDirection
        )
    }

    /// Transfer: opacity or flow differ between dabs.
    pub fn transfer_active(&self) -> bool {
        self.flow != Control::Off
            || self.opacity != Control::Off
            || self.flow_jitter > 0.0
            || self.opacity_jitter > 0.0
            || self.wet.is_active()
            || self.mix.is_active()
    }

    /// True when any dab can differ from the one before it.
    pub fn is_active(&self) -> bool {
        self.shape_active() || self.transfer_active()
    }

    /// Everything Shape Dynamics changes, put back to nothing.
    pub fn clear_shape(&mut self) {
        let plain = Self::default();
        *self = Self {
            flow: self.flow,
            flow_jitter: self.flow_jitter,
            flow_min: self.flow_min,
            opacity: self.opacity,
            opacity_jitter: self.opacity_jitter,
            opacity_min: self.opacity_min,
            fade_steps: self.fade_steps,
            wet: self.wet,
            mix: self.mix,
            ..plain
        };
    }

    /// Everything Transfer changes, put back to nothing.
    pub fn clear_transfer(&mut self) {
        self.flow = Control::Off;
        self.opacity = Control::Off;
        (self.flow_jitter, self.flow_min) = (0.0, 0.0);
        (self.opacity_jitter, self.opacity_min) = (0.0, 0.0);
        (self.wet, self.mix) = (Driven::default(), Driven::default());
    }
}
