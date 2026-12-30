//! Changed tiles of a layer's colour planes, at any depth.

use super::planes::PlaneDelta;
use crate::tile::Pixels;
use crate::tile::rest::Round;

/// Tile changes within one kind of storage, or both whole versions when the
/// kind itself changed (every tile changes then, so there is nothing smaller
/// to keep).
pub(super) enum PixelsDelta {
    U8(PlaneDelta<[u8; 4]>),
    U16(PlaneDelta<[u16; 4]>),
    F32(PlaneDelta<[f32; 4]>),
    C8(PlaneDelta<[u8; 5]>),
    C16(PlaneDelta<[u16; 5]>),
    S8(PlaneDelta<u8>),
    S16(PlaneDelta<u16>),
    Swap(Box<[Pixels; 2]>),
}

/// Runs `$body` with the changes of one plane, or `$swap` with both versions.
macro_rules! each {
    ($self:expr, $d:ident => $body:expr, $both:ident => $swap:expr) => {
        match $self {
            Self::U8($d) => $body,
            Self::U16($d) => $body,
            Self::F32($d) => $body,
            Self::C8($d) => $body,
            Self::C16($d) => $body,
            Self::S8($d) => $body,
            Self::S16($d) => $body,
            Self::Swap($both) => $swap,
        }
    };
}

impl PixelsDelta {
    pub fn between(before: &Pixels, after: &Pixels) -> Self {
        use Pixels as P;
        match (before, after) {
            (P::U8(a), P::U8(b)) => Self::U8(PlaneDelta::between(a, b)),
            (P::U16(a), P::U16(b)) => Self::U16(PlaneDelta::between(a, b)),
            (P::F32(a), P::F32(b)) => Self::F32(PlaneDelta::between(a, b)),
            (P::C8(a, _), P::C8(b, _)) => Self::C8(PlaneDelta::between(a, b)),
            (P::C16(a, _), P::C16(b, _)) => Self::C16(PlaneDelta::between(a, b)),
            (P::S8(a), P::S8(b)) => Self::S8(PlaneDelta::between(a, b)),
            (P::S16(a), P::S16(b)) => Self::S16(PlaneDelta::between(a, b)),
            _ => Self::Swap(Box::new([before.clone(), after.clone()])),
        }
    }

    pub fn is_empty(&self) -> bool {
        each!(self, d => d.is_empty(), _both => false)
    }

    pub fn apply(&self, target: &mut Pixels, side: usize) {
        use Pixels as P;
        match (self, &mut *target) {
            (Self::U8(d), P::U8(p)) => d.apply(p, side),
            (Self::U16(d), P::U16(p)) => d.apply(p, side),
            (Self::F32(d), P::F32(p)) => d.apply(p, side),
            (Self::C8(d), P::C8(p, _)) => d.apply(p, side),
            (Self::C16(d), P::C16(p, _)) => d.apply(p, side),
            (Self::S8(d), P::S8(p)) => d.apply(p, side),
            (Self::S16(d), P::S16(p)) => d.apply(p, side),
            (Self::Swap(both), _) => *target = both[side].clone(),
            _ => {}
        }
    }

    pub fn rest(&mut self, round: &mut Round) {
        each!(
            self,
            d => d.rest(round),
            both => both.iter_mut().for_each(|p| round.pixels(p))
        );
    }

    pub fn stored_tiles(&self) -> usize {
        each!(
            self,
            d => d.stored_tiles(),
            both => both.iter().map(Pixels::tile_count).sum()
        )
    }
}
