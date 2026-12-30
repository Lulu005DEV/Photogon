//! The settings of the tips that are neither a disc nor a picture: brushes of
//! bristles, points that wear off, and airbrushes.

use serde::{Deserialize, Serialize};

/// The outline of a bundle of bristles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bundle {
    RoundPoint,
    #[default]
    RoundBlunt,
    RoundCurve,
    RoundAngle,
    RoundFan,
    FlatPoint,
    FlatBlunt,
    FlatCurve,
    FlatAngle,
    FlatFan,
}

impl Bundle {
    pub const ALL: [(Self, &'static str); 10] = [
        (Self::RoundPoint, "Round Point"),
        (Self::RoundBlunt, "Round Blunt"),
        (Self::RoundCurve, "Round Curve"),
        (Self::RoundAngle, "Round Angle"),
        (Self::RoundFan, "Round Fan"),
        (Self::FlatPoint, "Flat Point"),
        (Self::FlatBlunt, "Flat Blunt"),
        (Self::FlatCurve, "Flat Curve"),
        (Self::FlatAngle, "Flat Angle"),
        (Self::FlatFan, "Flat Fan"),
    ];

    pub fn is_flat(self) -> bool {
        matches!(
            self,
            Self::FlatPoint | Self::FlatBlunt | Self::FlatCurve | Self::FlatAngle | Self::FlatFan
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bristle {
    pub shape: Bundle,
    /// How many there are, 0 to 1.
    pub bristles: f32,
    /// Their length against the width of the brush, 0.25 to 5.
    pub length: f32,
    /// How thick each one is, 0.01 to 2.
    pub thickness: f32,
    /// How little they bend, 0 to 1.
    pub stiffness: f32,
}

impl Default for Bristle {
    fn default() -> Self {
        Self {
            shape: Bundle::RoundBlunt,
            bristles: 0.35,
            length: 1.5,
            thickness: 0.3,
            stiffness: 0.5,
        }
    }
}

/// The point of a pencil or a crayon, as it is when it is sharp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Point {
    #[default]
    Point,
    Flat,
    Round,
    Square,
    Triangle,
}

impl Point {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Point, "Erodible Point"),
        (Self::Flat, "Erodible Flat"),
        (Self::Round, "Erodible Round"),
        (Self::Square, "Erodible Square"),
        (Self::Triangle, "Erodible Triangle"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Erodible {
    pub shape: Point,
    /// How fast it wears off, 0 to 1.
    pub softness: f32,
}

impl Default for Erodible {
    fn default() -> Self {
        Self {
            shape: Point::Point,
            softness: 0.4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Airbrush {
    /// How far the spray is drawn out where the brush leans, 0 to 1.
    pub distortion: f32,
    /// How grainy the spray is, 0 to 1.
    pub granularity: f32,
    /// The size of single drops against the brush, 0 to 1.
    pub spatter: f32,
    /// How many of them there are, 0 to 200.
    pub drops: f32,
}

impl Default for Airbrush {
    fn default() -> Self {
        Self {
            distortion: 0.5,
            granularity: 0.0,
            spatter: 0.05,
            drops: 20.0,
        }
    }
}
