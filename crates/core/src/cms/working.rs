//! What Color Settings decides for the whole program: the spaces new and
//! untagged pictures are in, and how colors go from one profile to another.

use std::sync::{Arc, PoisonError, RwLock};

use super::{Intent, Profile, Tone, press_for};
use crate::cms::Way;

/// The working spaces and the way of converting.
#[derive(Clone, Debug)]
pub struct Working {
    pub rgb: Profile,
    /// `None` only if the shipped press profile cannot be read.
    pub cmyk: Option<Profile>,
    pub gray: Tone,
    /// How spot inks spread on paper.
    pub spot: Tone,
    pub intent: Intent,
    pub black_point: bool,
    /// The gamma that type is mixed with; `None` mixes it like other layers.
    pub type_gamma: Option<f32>,
}

/// What Photoshop starts with.
pub const TYPE_GAMMA: f32 = 1.45;

impl Default for Working {
    fn default() -> Self {
        Self {
            rgb: Profile::srgb(),
            cmyk: Profile::press_cmyk().ok(),
            gray: Tone::Srgb,
            spot: Tone::Srgb,
            intent: Intent::RelativeColorimetric,
            black_point: true,
            type_gamma: Some(TYPE_GAMMA),
        }
    }
}

static NOW: RwLock<Option<Arc<Working>>> = RwLock::new(None);

/// What is set now.
pub fn working() -> Arc<Working> {
    if let Some(now) = NOW.read().unwrap_or_else(PoisonError::into_inner).as_ref() {
        return Arc::clone(now);
    }
    let first = Arc::new(Working::default());
    let mut place = NOW.write().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(place.get_or_insert(first))
}

/// Sets it for every picture from here on. False, with nothing changed, if the
/// CMYK profile cannot be used for printing.
pub fn work_with(new: Working) -> bool {
    let way = Way {
        intent: new.intent,
        black_point: new.black_point,
        ..Way::plain()
    };
    if new
        .cmyk
        .as_ref()
        .is_some_and(|p| press_for(p, way).is_none())
    {
        return false;
    }
    *NOW.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(new));
    true
}
