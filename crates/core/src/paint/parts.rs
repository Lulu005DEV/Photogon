//! The parts a brush is made of beyond a round tip. All plain numbers, so a
//! whole brush stays `Copy` and is easy to save.

pub use super::dynamics::{Driven, Dynamics, Turning};
pub use super::meeting::{Dual, Meeting, Texture};
use serde::{Deserialize, Serialize};

/// What drives a value while painting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Control {
    #[default]
    Off,
    /// Pen pressure. A mouse reports full pressure.
    Pressure,
    /// Fades out over `Dynamics::fade_steps` dabs.
    Fade,
    /// How far the pen leans.
    Tilt,
    /// The wheel at the side of a pen.
    Wheel,
    /// How far the pen is turned about itself.
    Rotation,
}

impl Control {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Off, "Off"),
        (Self::Fade, "Fade"),
        (Self::Pressure, "Pen Pressure"),
        (Self::Tilt, "Pen Tilt"),
        (Self::Wheel, "Stylus Wheel"),
        (Self::Rotation, "Rotation"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipKind {
    #[default]
    Round,
    /// A picture (see `BrushImages::tip`).
    Sampled,
    /// A plain square with sides as long as the size (the Block eraser).
    Square,
    /// A bundle of bristles that bend (see `Bristle`).
    Bristle,
    /// A point that wears off while it draws (see `Erodible`).
    Erodible,
    /// Spray with single drops (see `Airbrush`).
    Airbrush,
}

/// Mirrors every dab around a centre.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Symmetry {
    #[default]
    Off,
    /// A mirror line running up and down.
    Vertical,
    /// A mirror line running left and right.
    Horizontal,
    Both,
    /// This many copies turned around the centre (2 to 32).
    Radial(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scatter {
    /// How far dabs stray, in brush sizes (0 is none).
    pub amount: f32,
    /// Strays along the stroke as well as across it.
    pub both_axes: bool,
    /// Dabs placed at each step (1 to 16).
    pub count: u8,
    /// What drives how far they stray, and how many there are.
    pub control: Control,
    pub count_control: Control,
    /// Some steps get fewer, 0 to 1.
    pub count_jitter: f32,
}

impl Default for Scatter {
    fn default() -> Self {
        Self {
            amount: 0.0,
            both_axes: false,
            count: 1,
            control: Control::Off,
            count_control: Control::Off,
            count_jitter: 0.0,
        }
    }
}

/// Colour that changes from dab to dab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColourDynamics {
    pub hue: f32,
    pub saturation: f32,
    pub brightness: f32,
    /// Chance of a dab taking the background colour instead.
    pub foreground_background: f32,
    /// What drives the way from the foreground to the background color.
    pub control: Control,
    /// Colors made stronger or weaker, -1 to 1.
    pub purity: f32,
    /// One color for the whole stroke instead of one for each dab.
    pub per_stroke: bool,
}

impl ColourDynamics {
    pub fn is_active(&self) -> bool {
        self.hue > 0.0
            || self.saturation > 0.0
            || self.brightness > 0.0
            || self.foreground_background > 0.0
            || self.control != Control::Off
            || self.purity != 0.0
    }
}
