//! Things placed on the picture that are not pixels: slices, colour
//! samplers, the ruler, notes and counts. They are saved in the project and
//! never change the picture itself.

use kurbo::{Affine, Point};
use serde::{Deserialize, Serialize};

use crate::geom::IRect;
use crate::transform::mapped_rect;

/// Photoshop allows four colour samplers, and so does Photogon.
pub const MAX_SAMPLERS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SliceFormat {
    #[default]
    Png,
    Jpeg,
}

impl SliceFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }
}

/// A rectangle of the picture that is exported as a file of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slice {
    pub id: u32,
    pub name: String,
    pub rect: IRect,
    #[serde(default)]
    pub format: SliceFormat,
}

/// The measuring line.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ruler {
    pub from: (f32, f32),
    pub to: (f32, f32),
}

impl Ruler {
    pub fn length(&self) -> f32 {
        (self.to.0 - self.from.0).hypot(self.to.1 - self.from.1)
    }

    /// `to` moved to the nearest multiple of 45 degrees around `from`, with
    /// the length kept.
    pub fn snapped(from: (f32, f32), to: (f32, f32)) -> (f32, f32) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let step = std::f32::consts::FRAC_PI_4;
        let turn = (dy.atan2(dx) / step).round() * step;
        let length = dx.hypot(dy);
        (from.0 + length * turn.cos(), from.1 + length * turn.sin())
    }

    /// Degrees anticlockwise from the right, as on a protractor.
    pub fn angle(&self) -> f32 {
        (self.from.1 - self.to.1)
            .atan2(self.to.0 - self.from.0)
            .to_degrees()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: u32,
    pub at: (i32, i32),
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    pub slices: Vec<Slice>,
    pub next_slice: u32,
    /// Up to `MAX_SAMPLERS` pinned points.
    pub samplers: Vec<(i32, i32)>,
    pub ruler: Option<Ruler>,
    pub notes: Vec<Note>,
    pub next_note: u32,
    /// Numbered points made with the Count tool.
    pub counts: Vec<(i32, i32)>,
    /// Lines that tools snap to (see `guides.rs`).
    pub guides: Vec<super::Guide>,
}

impl Marks {
    pub fn is_empty(&self) -> bool {
        self.slices.is_empty()
            && self.samplers.is_empty()
            && self.ruler.is_none()
            && self.notes.is_empty()
            && self.counts.is_empty()
            && self.guides.is_empty()
    }

    /// Adds a slice over `rect` (kept inside `canvas`). None if it is empty.
    pub fn add_slice(&mut self, rect: IRect, canvas: IRect, format: SliceFormat) -> Option<u32> {
        let rect = rect.intersect(canvas);
        if rect.w < 1 || rect.h < 1 {
            return None;
        }
        let id = self
            .next_slice
            .max(self.slices.iter().map(|s| s.id).max().unwrap_or(0))
            + 1;
        self.next_slice = id;
        let name = format!("Slice {id}");
        self.slices.push(Slice {
            id,
            name,
            rect,
            format,
        });
        Some(id)
    }

    pub fn slice_at(&self, x: i32, y: i32) -> Option<u32> {
        // The newest is on top.
        let hit = |s: &&Slice| s.rect.contains(x, y);
        self.slices.iter().rev().find(hit).map(|s| s.id)
    }

    pub fn slice_mut(&mut self, id: u32) -> Option<&mut Slice> {
        self.slices.iter_mut().find(|s| s.id == id)
    }

    /// Pins a colour sampler. False when all four are in use.
    pub fn add_sampler(&mut self, at: (i32, i32)) -> bool {
        if self.samplers.len() >= MAX_SAMPLERS {
            return false;
        }
        self.samplers.push(at);
        true
    }

    pub fn add_note(&mut self, at: (i32, i32)) -> u32 {
        let id = self
            .next_note
            .max(self.notes.iter().map(|n| n.id).max().unwrap_or(0))
            + 1;
        self.next_note = id;
        self.notes.push(Note {
            id,
            at,
            text: String::new(),
        });
        id
    }

    /// Moves everything with the picture under `map` (canvas to canvas).
    /// Marks that land outside are removed by `clip`.
    pub fn map(&mut self, map: Affine) {
        let point = |p: (i32, i32)| {
            let q = map * Point::new(f64::from(p.0) + 0.5, f64::from(p.1) + 0.5);
            (q.x.floor() as i32, q.y.floor() as i32)
        };
        let float = |p: (f32, f32)| {
            let q = map * Point::new(f64::from(p.0), f64::from(p.1));
            (q.x as f32, q.y as f32)
        };
        for s in &mut self.slices {
            s.rect = mapped_rect(s.rect, map);
        }
        self.samplers.iter_mut().for_each(|p| *p = point(*p));
        self.counts.iter_mut().for_each(|p| *p = point(*p));
        self.notes.iter_mut().for_each(|n| n.at = point(n.at));
        if let Some(r) = &mut self.ruler {
            (r.from, r.to) = (float(r.from), float(r.to));
        }
        self.map_guides(map);
    }

    /// Drops what is outside `canvas` and trims slices to it.
    pub fn clip(&mut self, canvas: IRect) {
        let inside = |p: &(i32, i32)| canvas.contains(p.0, p.1);
        self.slices.retain_mut(|s| {
            s.rect = s.rect.intersect(canvas);
            s.rect.w > 0 && s.rect.h > 0
        });
        self.samplers.retain(inside);
        self.counts.retain(inside);
        self.notes.retain(|n| inside(&n.at));
        let inside_f = |p: (f32, f32)| canvas.contains(p.0.floor() as i32, p.1.floor() as i32);
        if self
            .ruler
            .is_some_and(|r| !inside_f(r.from) || !inside_f(r.to))
        {
            self.ruler = None;
        }
        self.clip_guides(canvas);
    }
}
