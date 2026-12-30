//! Changes to a plane that may or may not exist (selection, masks).

use super::planes::PlaneDelta;
use crate::tile::rest::Round;
use crate::tile::{Plane, Texel};

pub(super) enum OptionalDelta<P: Texel> {
    Same,
    /// The plane appeared or disappeared: `[before, after]`.
    Swap(Box<[Option<Plane<P>>; 2]>),
    Edit(PlaneDelta<P>),
}

impl<P: Texel> OptionalDelta<P> {
    pub fn between(before: &Option<Plane<P>>, after: &Option<Plane<P>>) -> Self {
        match (before, after) {
            (None, None) => Self::Same,
            (Some(a), Some(b)) => {
                let delta = PlaneDelta::between(a, b);
                if delta.is_empty() {
                    Self::Same
                } else {
                    Self::Edit(delta)
                }
            }
            _ => Self::Swap(Box::new([before.clone(), after.clone()])),
        }
    }

    pub fn is_same(&self) -> bool {
        matches!(self, Self::Same)
    }

    pub fn apply(&self, target: &mut Option<Plane<P>>, side: usize) {
        match self {
            Self::Same => {}
            Self::Swap(versions) => target.clone_from(&versions[side]),
            Self::Edit(delta) => {
                if let Some(plane) = target {
                    delta.apply(plane, side);
                }
            }
        }
    }

    pub fn rest(&mut self, round: &mut Round) {
        match self {
            Self::Same => {}
            Self::Swap(both) => both.iter_mut().flatten().for_each(|p| round.plane(p)),
            Self::Edit(delta) => delta.rest(round),
        }
    }

    pub fn stored_tiles(&self) -> usize {
        match self {
            Self::Same => 0,
            Self::Swap(v) => v.iter().flatten().map(Plane::tile_count).sum(),
            Self::Edit(delta) => delta.stored_tiles(),
        }
    }
}
