//! The Clone Source panel's state: up to five places to copy from, each with
//! its own scale, turn and mirroring, shared by the Clone Stamp and the
//! Healing Brush.

use photogon_core::paint::Warp;

pub const SLOTS: usize = 5;

/// One place to copy from, and how the copy is changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub at: (f32, f32),
    /// Percent; 100 copies at the same size.
    pub scale: f32,
    /// Degrees, clockwise.
    pub angle: f32,
    pub flip: bool,
}

impl Slot {
    pub fn new(at: (f32, f32)) -> Self {
        Self {
            at,
            scale: 100.0,
            angle: 0.0,
            flip: false,
        }
    }

    /// True if the copy is the same size and way up as the source.
    pub fn is_plain(&self) -> bool {
        (self.scale - 100.0).abs() < 0.01 && self.angle == 0.0 && !self.flip
    }

    /// The warp for a brush that began at `anchor`.
    pub fn warp(&self, anchor: (f32, f32)) -> Warp {
        Warp {
            anchor,
            scale: self.scale / 100.0,
            angle: self.angle.to_radians(),
            flip: self.flip,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CloneSources {
    pub slots: [Option<Slot>; SLOTS],
    pub active: usize,
    /// Show the source under the brush while hovering.
    pub overlay: bool,
    pub overlay_opacity: f32,
}

impl Default for CloneSources {
    fn default() -> Self {
        Self {
            slots: [None; SLOTS],
            active: 0,
            overlay: false,
            overlay_opacity: 0.5,
        }
    }
}

impl CloneSources {
    /// The source the brush copies from.
    pub fn current(&self) -> Option<&Slot> {
        self.slots.get(self.active)?.as_ref()
    }

    /// Sets the point of the active source, keeping how it was changed.
    pub fn set(&mut self, at: (f32, f32)) {
        if let Some(slot) = self.slots.get_mut(self.active) {
            match slot {
                Some(kept) => kept.at = at,
                None => *slot = Some(Slot::new(at)),
            }
        }
    }
}
