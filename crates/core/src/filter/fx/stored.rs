//! Settings are written as far as they go, and read whatever their number:
//! older files have fewer of them.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{MAX_PARAMS, Values};

/// What 0.3.0 and older always wrote.
const LEAST: usize = 32;

pub fn serialize<S: Serializer>(v: &Values, to: S) -> Result<S::Ok, S::Error> {
    let used = v.iter().rposition(|x| *x != 0.0).map_or(0, |i| i + 1);
    v[..used.max(LEAST)].serialize(to)
}

pub fn deserialize<'d, D: Deserializer<'d>>(from: D) -> Result<Values, D::Error> {
    let read = Vec::<f32>::deserialize(from)?;
    let mut out = [0.0; MAX_PARAMS];
    out.iter_mut().zip(read).for_each(|(o, v)| *o = v);
    Ok(out)
}
