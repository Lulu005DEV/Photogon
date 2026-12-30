//! The ways a transform box can be changed.

/// How the box is being changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Move, scale and turn.
    Free,
    Skew,
    Distort,
    Perspective,
    /// Pull a grid of control points.
    Warp,
    /// Pin points of the picture and drag them.
    Puppet,
    /// Mark planes, then move their corners.
    PerspectiveWarp,
}

impl Mode {
    pub const ALL: [(Self, &'static str); 7] = [
        (Self::Free, "Free"),
        (Self::Skew, "Skew"),
        (Self::Distort, "Distort"),
        (Self::Perspective, "Perspective"),
        (Self::Warp, "Warp"),
        (Self::Puppet, "Puppet Warp"),
        (Self::PerspectiveWarp, "Perspective Warp"),
    ];

    /// The name of the history step.
    pub fn step(self) -> &'static str {
        match self {
            Self::Free => "Free Transform",
            Self::Skew => "Skew",
            Self::Distort => "Distort",
            Self::Perspective => "Perspective",
            Self::Warp => "Warp",
            Self::Puppet => "Puppet Warp",
            Self::PerspectiveWarp => "Perspective Warp",
        }
    }

    pub fn bends_corners(self) -> bool {
        matches!(self, Self::Skew | Self::Distort | Self::Perspective)
    }
}

/// Free with one job, as the Scale and Rotate entries of the menu ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Only {
    #[default]
    Anything,
    Scale,
    Rotate,
}
