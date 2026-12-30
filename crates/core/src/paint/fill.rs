//! Flood fill: used by the paint bucket and the magic wand.

pub use super::flood::{FloodSettings, flood_mask};
use super::{can_paint, selection_weights};
use crate::blend::BlendMode;
use crate::color::Rgba8;
use crate::depth::Px;
use crate::doc::{Document, LayerId};
use crate::fill::{Pattern, PatternFill, PatternRef};
use crate::select::apart::over_what_is_left;
use crate::tile::Plane;

/// What the bucket pours.
#[derive(Clone, Debug)]
pub enum Pour {
    Colour(Rgba8),
    /// A pattern tile, at `scale` percent, shifted by `phase` pixels.
    Pattern(Pattern, f32, (i32, i32)),
}

/// Paint bucket. Returns false if nothing could be filled.
pub fn bucket(
    doc: &mut Document,
    layer: LayerId,
    seed: (i32, i32),
    color: Rgba8,
    opacity: f32,
    settings: FloodSettings,
) -> bool {
    let how = PourHow {
        opacity,
        ..PourHow::default()
    };
    pour_with(doc, layer, seed, &Pour::Colour(color), how, settings)
}

/// Paint bucket with a colour or a pattern, mixed the way `blend` says.
pub fn pour(
    doc: &mut Document,
    layer: LayerId,
    seed: (i32, i32),
    what: &Pour,
    (opacity, blend): (f32, BlendMode),
    settings: FloodSettings,
) -> bool {
    let how = PourHow {
        opacity,
        blend,
        anti_alias: false,
    };
    pour_with(doc, layer, seed, what, how, settings)
}

/// How poured paint goes on.
#[derive(Clone, Copy, Debug)]
pub struct PourHow {
    pub opacity: f32,
    pub blend: BlendMode,
    /// Paint the pixels on the edge by as much as they hold of what is filled.
    pub anti_alias: bool,
}

impl Default for PourHow {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            blend: BlendMode::Normal,
            anti_alias: false,
        }
    }
}

pub fn pour_with(
    doc: &mut Document,
    layer: LayerId,
    seed: (i32, i32),
    what: &Pour,
    how: PourHow,
    settings: FloodSettings,
) -> bool {
    if !can_paint(doc, layer) {
        return false;
    }
    let settings = FloodSettings {
        smooth: how.anti_alias,
        ..settings
    };
    let Some(mask) = flood_mask(doc, seed, settings) else {
        return false;
    };
    let solid = matches!(what, Pour::Colour([_, _, _, 255]));
    let whole = solid && how.opacity >= 1.0 && how.blend == BlendMode::Normal;
    on_picked(doc, layer, mask, whole, |doc, mask| {
        doc.on_sheets(|doc| pour_into(doc, layer, what, how, mask))
    })
}

/// Does `work` with what a click picked, as far as the selection lets it. If
/// nothing of the old color is to be left there (`whole`), the pixels on the
/// edge keep only what is outside of it.
pub(super) fn on_picked(
    doc: &mut Document,
    layer: LayerId,
    mut mask: Vec<u8>,
    whole: bool,
    work: impl FnOnce(&mut Document, &[u8]) -> bool,
) -> bool {
    let canvas = doc.canvas();
    for (m, w) in mask.iter_mut().zip(selection_weights(doc, canvas)) {
        *m = ((u16::from(*m) * u16::from(w) + 127) / 255) as u8;
    }
    if !whole || mask.iter().all(|m| matches!(m, 0 | 255)) {
        return work(doc, &mask);
    }
    let picked = Plane::from_rect(canvas, &mask, 0);
    let chosen = doc.selection.replace(picked);
    let done = over_what_is_left(doc, layer, |doc| {
        let picked = doc.selection.take();
        work(doc, &picked.map_or(mask, |p| p.read_rect(canvas)))
    });
    doc.selection = chosen;
    done
}

/// Pours over the pixels that `mask` picks.
fn pour_into(doc: &mut Document, layer: LayerId, what: &Pour, how: PourHow, mask: &[u8]) -> bool {
    let canvas = doc.canvas();
    let (own, lay) = (doc.own(), doc.lay());
    let paint: Vec<Px> = match what {
        Pour::Colour(c) => vec![own.color(*c); canvas.area()],
        Pour::Pattern(tile, scale, phase) => {
            let fill = PatternFill {
                pattern: PatternRef::Doc(tile.id),
                scale: *scale,
                phase: *phase,
                ..PatternFill::default()
            };
            own.colors(fill.render(std::slice::from_ref(tile), canvas, canvas))
        }
    };
    let Some(target) = doc.layer_mut(layer) else {
        return false;
    };
    let mut pixels = target.read_canvas(canvas);
    for (i, px) in pixels.iter_mut().enumerate() {
        if mask[i] > 0 {
            let amount = f32::from(mask[i]) / 255.0 * how.opacity;
            *px = super::blend_with(*px, paint[i], amount, (how.blend, lay));
        }
    }
    target.write_painted(canvas, &pixels);
    true
}
