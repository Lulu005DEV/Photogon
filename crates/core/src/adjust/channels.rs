//! Levels and Curves in files: four channels as ever, and a fifth only where
//! the black of a CMYK picture has settings of its own.

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{CurvePoints, LevelsChannel, straight};

pub(super) trait Channel: Clone + PartialEq {
    fn plain() -> Self;
}

impl Channel for LevelsChannel {
    fn plain() -> Self {
        Self::default()
    }
}

impl Channel for CurvePoints {
    fn plain() -> Self {
        straight()
    }
}

pub(super) fn serialize<T, S>(all: &[T; 5], to: S) -> Result<S::Ok, S::Error>
where
    T: Channel + Serialize,
    S: Serializer,
{
    let few = if all[4] == T::plain() { 4 } else { 5 };
    all[..few].serialize(to)
}

pub(super) fn deserialize<'de, T, D>(from: D) -> Result<[T; 5], D::Error>
where
    T: Channel + Deserialize<'de>,
    D: Deserializer<'de>,
{
    let mut all = Vec::<T>::deserialize(from)?;
    if all.len() == 4 {
        all.push(T::plain());
    }
    all.try_into()
        .map_err(|_| D::Error::custom("Levels and Curves have four or five channels"))
}
