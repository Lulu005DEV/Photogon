//! Content-Aware Fill with its own window: where pieces may come from, and
//! how they may be changed.

use serde::{Deserialize, Serialize};

use super::by_model::{Filler, fill_by};
use super::copies::{self, Way, beside};
use super::fill_with;
use super::grid::Grid;
use super::layer::{Inpaint, grown, premultiplied, straight, window};
use super::tones::{self, Adapt};
use crate::composite::render;
use crate::depth::Px;
use crate::doc::{Document, Layer, LayerId};
use crate::geom::IRect;
use crate::tile::Plane;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rotation {
    #[default]
    None,
    Low,
    Medium,
    High,
    Full,
}

impl Rotation {
    fn angles(self) -> &'static [f32] {
        match self {
            Self::None => &[],
            Self::Low => &[-12.0, 12.0],
            Self::Medium => &[-30.0, 30.0],
            Self::High => &[-90.0, -45.0, 45.0, 90.0],
            Self::Full => &[-90.0, -45.0, 45.0, 90.0, 180.0],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Refill {
    pub color: Adapt,
    pub rotation: Rotation,
    pub scale: bool,
    pub mirror: bool,
    /// Pieces come from what all layers show together.
    pub all_layers: bool,
}

/// Where the new pixels go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FillTo {
    Layer,
    #[default]
    NewLayer,
    Copy,
}

impl Refill {
    fn ways(&self) -> Vec<Way> {
        let plain = Way {
            angle: 0.0,
            scale: 1.0,
            mirror: false,
        };
        let turned = self.rotation.angles().iter();
        let mut out: Vec<Way> = turned.map(|a| Way { angle: *a, ..plain }).collect();
        if self.scale {
            out.extend([0.75, 1.3].map(|scale| Way { scale, ..plain }));
        }
        if self.mirror {
            let mirror = true;
            out.push(Way { mirror, ..plain });
        }
        out
    }
}

/// New pixels for part of the canvas: straight colors as they look, in RGB
/// whatever the picture's mode is, and how much of each is new, 0 to 255.
#[derive(Clone, Debug)]
pub struct Refilled {
    pub rect: IRect,
    pub px: Vec<Px>,
    pub cover: Vec<u8>,
}

/// The area that is searched when none is painted: about as much round the
/// hole as it is large.
pub fn sampling_area(hole: IRect, canvas: IRect) -> IRect {
    window(hole, canvas, i32::MAX / 4)
}

/// Fills what `hole` covers from the pixels that `sample` covers (or from
/// `sampling_area` when there is none), without changing the document.
/// With `by`, a model thinks up what was there, and only `all_layers` of `how`
/// counts. `None` when there is nothing to fill, or nothing to fill it with.
pub fn refill(
    doc: &Document,
    id: LayerId,
    hole: &Plane<u8>,
    sample: Option<&Plane<u8>>,
    how: &Refill,
    by: Option<&dyn Filler>,
) -> Option<Refilled> {
    let canvas = doc.canvas();
    let bounds = hole.content_bounds().intersect(canvas);
    if bounds.is_empty() {
        return None;
    }
    if !doc.is_rgb() {
        let (copy, id) = doc.rgb_copy(id, how.all_layers);
        return refill(&copy, id, hole, sample, how, by);
    }
    let thought_up = by.and_then(|f| think_up(doc, id, (hole, bounds), how, f));
    if thought_up.is_some() {
        return thought_up;
    }
    let base = Inpaint::REMOVE;
    let grow = 1;
    let near = bounds
        .inflate(4 * base.radius as i32 + grow)
        .intersect(canvas);
    let win = match sample {
        Some(s) => near.union(s.content_bounds().intersect(canvas)),
        None => sampling_area(bounds, canvas),
    };
    let (w, h) = (win.w as usize, win.h as usize);
    let covered = hole.read_rect(win);
    let layer = doc.layer(id)?;
    let known = if how.all_layers {
        render(doc, win)
    } else {
        layer.read_canvas(win)
    };
    let is_hole: Vec<bool> = covered.iter().map(|&c| c > 0).collect();
    let is_hole = grown(&is_hole, w, h, grow);
    let barred = sample.map(|s| s.read_rect(win).iter().map(|&v| v < 128).collect());
    let mut grid = Grid {
        w,
        h,
        px: known.iter().map(|&p| premultiplied(p)).collect(),
        busy: Vec::new(),
        hole: is_hole,
        barred: barred.unwrap_or_default(),
    };
    let wide = (bounds.w.max(bounds.h) as usize / 5).clamp(6, 80);
    let slow = tones::take_out(&mut grid, how.color, wide);
    let sheet = beside(grid, &how.ways());
    let meet = how.color != Adapt::None;
    let (filled, matched) = fill_with(sheet, base.radius, base.passes, base.seed, meet);
    if !matched {
        return None;
    }
    let mut px = copies::first(&filled, w);
    if let Some(slow) = &slow {
        tones::restore(&mut px, slow, how.color);
    }
    let own: Vec<bool> = filled
        .hole
        .chunks_exact(filled.w)
        .flat_map(|row| &row[..w])
        .copied()
        .collect();
    let cover = covered.iter().zip(&own);
    let cover = cover.map(|(c, own)| {
        if *own {
            (*c).max(u8::from(*c == 0) * 255)
        } else {
            0
        }
    });
    let cover: Vec<u8> = cover.collect();
    Some(Refilled {
        rect: win,
        px: px.into_iter().map(straight).collect(),
        cover,
    })
}

/// What was behind the hole, by a model that looks at all around it.
fn think_up(
    doc: &Document,
    id: LayerId,
    (hole, bounds): (&Plane<u8>, IRect),
    how: &Refill,
    by: &dyn Filler,
) -> Option<Refilled> {
    let win = sampling_area(bounds, doc.canvas());
    let covered = hole.read_rect(win);
    let known = if how.all_layers {
        render(doc, win)
    } else {
        doc.layer(id)?.read_canvas(win)
    };
    let grid = Grid {
        w: win.w as usize,
        h: win.h as usize,
        px: known.iter().map(|&p| premultiplied(p)).collect(),
        busy: Vec::new(),
        hole: covered.iter().map(|&c| c > 0).collect(),
        barred: Vec::new(),
    };
    let filled = fill_by(grid, by)?;
    Some(Refilled {
        rect: win,
        px: filled.px.into_iter().map(straight).collect(),
        cover: covered,
    })
}

impl Refilled {
    /// Puts the new pixels where they belong. The layer that has them now.
    pub fn put(&self, doc: &mut Document, id: LayerId, to: FillTo) -> Option<LayerId> {
        doc.in_rgb(id, None, |doc, _| self.lay(doc, id, to))
    }

    fn lay(&self, doc: &mut Document, id: LayerId, to: FillTo) -> Option<LayerId> {
        let target = match to {
            FillTo::Layer => id,
            FillTo::Copy => doc.duplicate(id)?,
            FillTo::NewLayer => {
                let name = doc.unique_name("Layer");
                let layer = Layer::raster(doc.allocate_id(), name);
                doc.active = Some(id);
                doc.insert_above_active(layer)
            }
        };
        let layer = doc.layer_mut(target)?;
        let mut px = layer.read_canvas(self.rect);
        for ((old, new), c) in px.iter_mut().zip(&self.px).zip(&self.cover) {
            let much = f32::from(*c) / 255.0;
            if much <= 0.0 {
                continue;
            }
            let (a, b) = (premultiplied(*old), premultiplied(*new));
            let mixed = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * much);
            *old = straight(mixed);
        }
        layer.write_canvas(self.rect, &px);
        doc.active = Some(target);
        Some(target)
    }
}
