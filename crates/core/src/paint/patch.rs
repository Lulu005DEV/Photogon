//! The Patch tool and Content-Aware Move. Both work on an area (usually the
//! selection) that is dragged by some distance, and both blend what they
//! bring into the surroundings with the healing solver.

use serde::{Deserialize, Serialize};

use super::heal::{Lay, lay_onto};
use super::{CloneSource, Inpaint, Onto, heal_onto, inpaint_onto};
use crate::doc::{Document, LayerId};
use crate::tile::Plane;
use crate::transform::shift_plane;

/// What the Patch tool does with the area it is dragged by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatchMode {
    /// The area is mended with texture found where it was dragged to.
    #[default]
    Source,
    /// The area's content is copied to where it was dragged to.
    Destination,
}

/// How the Patch tool mends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PatchHow {
    pub mode: PatchMode,
    /// Rebuild the seam from the texture on both sides of it, instead of
    /// only matching the tones across it.
    pub content_aware: bool,
    /// Bring over the detail and leave the background it stands on.
    pub transparent: bool,
    /// Look at every visible layer, and paint on the chosen one only.
    pub all_layers: bool,
}

/// Runs `edit` with the selection set aside: the area being healed already
/// acts as the mask, and the selection would weight it a second time.
fn without_selection(doc: &mut Document, edit: impl FnOnce(&mut Document) -> bool) -> bool {
    let selection = doc.selection.take();
    let done = edit(doc);
    doc.selection = selection;
    done
}

/// Mends or copies `area` (canvas space) by dragging it `by` pixels.
/// Returns false if nothing could change.
pub fn patch(
    doc: &mut Document,
    id: LayerId,
    area: &Plane<u8>,
    by: (i32, i32),
    mode: PatchMode,
    opacity: f32,
) -> bool {
    let how = PatchHow {
        mode,
        ..PatchHow::default()
    };
    patch_with(doc, id, area, by, how, opacity)
}

/// As `patch`, with the rest of the tool's choices.
pub fn patch_with(
    doc: &mut Document,
    id: LayerId,
    area: &Plane<u8>,
    by: (i32, i32),
    how: PatchHow,
    opacity: f32,
) -> bool {
    if by == (0, 0) {
        return false;
    }
    // Where the result lands, and where its pixels come from relative to it.
    let (target, from) = match how.mode {
        PatchMode::Source => (area.clone(), by),
        PatchMode::Destination => (shift_plane(area, by.0, by.1), (-by.0, -by.1)),
    };
    let view = how.all_layers.then(|| doc.clone());
    let source = match &view {
        Some(view) => Some(CloneSource::image(view, from)),
        None => CloneSource::layer(doc, id, from),
    };
    let Some(source) = source else {
        return false;
    };
    without_selection(doc, |doc| {
        let onto = Onto::plain(opacity).seeing(view.as_ref());
        let done = heal_onto(doc, id, &target, &source, onto, how.transparent);
        if done && how.content_aware {
            let seam = seam_of(&target);
            let view = how.all_layers.then(|| doc.clone());
            let onto = Onto::plain(opacity).seeing(view.as_ref());
            inpaint_onto(doc, id, &seam, &Inpaint::SPOT, onto);
        }
        done
    })
}

/// Fills `area` with a pattern, matched to the tones around it.
pub fn patch_pattern(
    doc: &mut Document,
    id: LayerId,
    area: &Plane<u8>,
    pattern: &CloneSource,
    transparent: bool,
) -> bool {
    let onto = Onto::default();
    without_selection(doc, |doc| {
        heal_onto(doc, id, area, pattern, onto, transparent)
    })
}

/// The band just inside the edge of `area`.
fn seam_of(area: &Plane<u8>) -> Plane<u8> {
    const WIDE: i32 = 4;
    let rect = area.content_bounds();
    let wide = rect.inflate(WIDE);
    let seen = area.read_rect(wide);
    let covered = |x: i32, y: i32| seen[((y + WIDE) * wide.w + x + WIDE) as usize] > 0;
    let mut seam = Plane::new(0);
    let band: Vec<u8> = (0..rect.area() as i32)
        .map(|i| {
            let (x, y) = (i % rect.w, i / rect.w);
            let edge = [(WIDE, 0), (-WIDE, 0), (0, WIDE), (0, -WIDE)]
                .iter()
                .any(|(dx, dy)| !covered(x + dx, y + dy));
            if edge && covered(x, y) { 255 } else { 0 }
        })
        .collect();
    seam.write_rect(rect, &band);
    seam
}

/// Content-Aware Move (basic): the area's content is moved by `by` and
/// blended in, and the place it left is filled the way Remove fills holes.
/// With `extend` the content is copied instead and nothing is filled.
pub fn content_move(
    doc: &mut Document,
    id: LayerId,
    area: &Plane<u8>,
    by: (i32, i32),
    extend: bool,
) -> bool {
    content_move_with(doc, id, area, by, extend, false)
}

/// As `content_move`; `all` looks at every visible layer and paints on the
/// chosen one only, which may be empty.
pub fn content_move_with(
    doc: &mut Document,
    id: LayerId,
    area: &Plane<u8>,
    by: (i32, i32),
    extend: bool,
    all: bool,
) -> bool {
    if by == (0, 0) {
        return false;
    }
    let from = (-by.0, -by.1);
    let view = all.then(|| doc.clone());
    // The content as it was, before the hole is filled.
    let original = match &view {
        Some(view) => Some(CloneSource::image(view, from)),
        None => CloneSource::layer(doc, id, from),
    };
    let Some(original) = original else {
        return false;
    };
    let target = shift_plane(area, by.0, by.1);
    without_selection(doc, |doc| {
        let onto = Onto::default().seeing(view.as_ref());
        let vacated = extend || inpaint_onto(doc, id, area, &Inpaint::REMOVE, onto);
        let filled = all.then(|| doc.clone());
        let onto = Onto::default().seeing(filled.as_ref());
        let placed = lay_onto(doc, id, &target, &original, onto, Lay::Thing);
        vacated && placed
    })
}
