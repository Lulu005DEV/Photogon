//! Masks: the one being worked on, and adding, turning round and removing
//! them.

use photogon_core::develop::{Mask, MaskPart, Place, Shape};
use photogon_core::doc::CombineOp;

use super::mask_canvas::Grab;
use super::session::Session;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Subject,
    Sky,
    Brush,
    Linear,
    Radial,
    Color,
    Luminance,
}

impl Kind {
    pub const ALL: [(Self, &'static str, &'static str); 7] = [
        (Self::Subject, "Select Subject", ""),
        (Self::Sky, "Select Sky", ""),
        (Self::Brush, "Brush", "K"),
        (Self::Linear, "Linear Gradient", "L"),
        (Self::Radial, "Radial Gradient", "R"),
        (Self::Color, "Color Range", ""),
        (Self::Luminance, "Luminance Range", "Shift+U"),
    ];
}

pub struct MaskWork {
    /// The mask being worked on, and which part of it.
    pub at: Option<usize>,
    pub part: usize,
    /// Shows it in red.
    pub overlay: bool,
    /// The next thing drawn makes a new mask, or changes the chosen one.
    pub adding: Option<(Option<CombineOp>, Kind)>,
    /// Diameter of the brush in full pixels, and percents.
    pub size: f32,
    pub feather: f32,
    pub flow: f32,
    pub erase: bool,
    pub grab: Option<Grab>,
    /// The subject or the sky is being looked for.
    pub looking: bool,
}

impl Default for MaskWork {
    fn default() -> Self {
        Self {
            at: None,
            part: 0,
            overlay: true,
            adding: None,
            size: 300.0,
            feather: 60.0,
            flow: 100.0,
            erase: false,
            grab: None,
            looking: false,
        }
    }
}

impl MaskWork {
    pub fn shows(&self) -> bool {
        self.at.is_some()
    }
}

impl Session {
    pub fn mask_now(&self) -> Option<&Mask> {
        self.photo().now.masks.get(self.mask.at?)
    }

    pub(super) fn mask_mut(&mut self) -> Option<&mut Mask> {
        let at = self.mask.at?;
        self.now().masks.get_mut(at)
    }

    pub(super) fn part_shape(&self) -> Option<&Shape> {
        self.mask_now()?.parts.get(self.mask.part).map(|p| &p.shape)
    }

    pub(super) fn part_shape_mut(&mut self) -> Option<&mut Shape> {
        let part = self.mask.part;
        let m = self.mask_mut()?;
        m.parts.get_mut(part).map(|p| &mut p.shape)
    }

    /// The picture's own color at a place.
    pub(super) fn first_color(&self, at: Place) -> Option<[f32; 3]> {
        self.shots[0].plan.as_ref().map(|p| p.first_at(at))
    }

    /// Puts a shape into the chosen mask, or makes a new one of it.
    pub(super) fn add_shape(&mut self, op: Option<CombineOp>, shape: Shape) {
        if let (Some(op), Some(m)) = (op, self.mask_mut()) {
            m.parts.push(MaskPart {
                op,
                invert: false,
                shape,
            });
            let last = m.parts.len() - 1;
            self.mask.part = last;
            return;
        }
        let list = &mut self.now().masks;
        let taken = |n: usize| list.iter().any(|m| m.name == format!("Mask {n}"));
        let n = (1..).find(|n| !taken(*n)).unwrap_or(1);
        list.push(Mask::new(format!("Mask {n}"), shape));
        let last = list.len() - 1;
        (self.mask.at, self.mask.part) = (Some(last), 0);
        self.mask.overlay = true;
    }

    /// Begins a new mask, or a part of the chosen one. Some are there at
    /// once, the others are drawn first.
    pub fn begin_mask(&mut self, op: Option<CombineOp>, kind: Kind) {
        self.mask.adding = None;
        match kind {
            Kind::Brush => self.add_shape(op, Shape::Brush(Vec::new())),
            Kind::Luminance => self.add_shape(op, Shape::Luminance([0.5, 0.65, 1.0, 1.0])),
            _ => self.mask.adding = Some((op, kind)),
        }
    }

    /// Takes out the chosen part; the last one takes the mask with it.
    pub(super) fn drop_part(&mut self) {
        let Some(at) = self.mask.at else {
            return;
        };
        let part = self.mask.part;
        let list = &mut self.now().masks;
        let Some(m) = list.get_mut(at) else {
            return;
        };
        if part < m.parts.len() {
            m.parts.remove(part);
        }
        if m.parts.is_empty() {
            list.remove(at);
            self.mask.at = None;
        }
        self.mask.part = 0;
    }

    pub fn drop_mask(&mut self) -> bool {
        let Some(at) = self.mask.at.take() else {
            return false;
        };
        self.mask.part = 0;
        if at < self.photo().now.masks.len() {
            self.now().masks.remove(at);
        }
        true
    }
}

impl Session {
    pub(super) fn invert_part(&mut self) {
        let part = self.mask.part;
        if let Some(p) = self.mask_mut().and_then(|m| m.parts.get_mut(part)) {
            p.invert = !p.invert;
        }
    }

    pub(super) fn invert_mask(&mut self) {
        if let Some(m) = self.mask_mut() {
            m.invert = !m.invert;
        }
    }
}
