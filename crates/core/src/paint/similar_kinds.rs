//! The choices of the tools that only touch colours like the one under the
//! brush.

use serde::{Deserialize, Serialize};

/// Where the colour comes from that a stroke works on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Sampling {
    /// Taken again at every dab.
    #[default]
    Continuous,
    /// Taken where the stroke begins.
    Once,
    /// The background color.
    Swatch,
}

impl Sampling {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Continuous, "Continuous"),
        (Self::Once, "Once"),
        (Self::Swatch, "Background Swatch"),
    ];
}

/// Which of the alike pixels under the brush are touched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Limits {
    /// All of them.
    Discontiguous,
    /// Those that hang together with the middle of the brush.
    #[default]
    Contiguous,
    /// The same, stopping sharply at the edges of shapes.
    FindEdges,
}

impl Limits {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Discontiguous, "Discontiguous"),
        (Self::Contiguous, "Contiguous"),
        (Self::FindEdges, "Find Edges"),
    ];
}
