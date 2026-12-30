//! How colors go between RGB and inks.

use super::{Intent, Profile, wide};
use crate::transfer::{linear_to_srgb, srgb_to_linear};

/// The RGB that inks are turned into and out of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Middle {
    #[default]
    Srgb,
    /// Large enough for all inks; see `wide`.
    Wide,
}

impl Middle {
    pub(super) fn to_xyz(self) -> &'static [[f32; 3]; 3] {
        match self {
            Self::Srgb => &super::paper::SRGB,
            Self::Wide => &wide::TO_XYZ,
        }
    }

    pub(super) fn profile(self) -> Profile {
        match self {
            Self::Srgb => Profile::srgb(),
            Self::Wide => Profile::pro_photo(),
        }
    }

    pub(super) fn light(self, v: f32) -> f32 {
        match self {
            Self::Srgb => srgb_to_linear(v),
            Self::Wide => wide::decode(v),
        }
    }

    pub(super) fn coded(self, v: f32) -> f32 {
        match self {
            Self::Srgb => linear_to_srgb(v),
            Self::Wide => wide::encode(v),
        }
    }
}

/// How colors go between a picture's inks and RGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    pub intent: Intent,
    pub black_point: bool,
    pub middle: Middle,
}

impl Way {
    /// What Color Settings start with.
    pub(super) fn plain() -> Self {
        Self {
            intent: Intent::RelativeColorimetric,
            black_point: true,
            middle: Middle::Srgb,
        }
    }
}

/// As Color Settings say.
impl Default for Way {
    fn default() -> Self {
        let now = super::working();
        Self {
            intent: now.intent,
            black_point: now.black_point,
            ..Self::plain()
        }
    }
}
