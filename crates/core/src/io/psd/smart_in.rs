//! Smart objects from PSD: the file inside, and where it lies on the canvas.

use std::collections::HashMap;

use ag_psd::descriptor::{Descriptor, DescriptorValue};
use ag_psd::psd::PlacedLayer;

use super::filters_in;
use super::fx::Notes;
use super::links_in::{self, File};
use super::raw::{Raw, RawLayer, sheet};
use super::settings::{inner, versioned, yes};
use super::warp_in::{Warp, warp};
use crate::doc::{Bend, Document, Matrix, SmartSpec};
use crate::tile::Plane;

/// The files inside the PSD, by their names in it, and Photogon's copies of
/// the ones opened so far.
pub struct Inside<'a> {
    files: Vec<File<'a>>,
    opened: HashMap<String, Option<u32>>,
}

impl<'a> Inside<'a> {
    pub fn new(raw: &Raw<'a>) -> Self {
        Self {
            files: links_in::read(raw),
            opened: HashMap::new(),
        }
    }

    /// The files opened, by name, with the numbers of their originals.
    pub fn into_opened(self) -> super::kept_in::Opened {
        let all = self.opened.into_iter();
        all.filter_map(|(id, made)| Some((id, made?))).collect()
    }

    /// The document's original for file `id`, opened the first time it is
    /// asked for. `None` when it is not in the PSD or cannot be read.
    fn source(&mut self, doc: &mut Document, id: &str) -> Option<u32> {
        if let Some(known) = self.opened.get(id) {
            return *known;
        }
        let file = self.files.iter().find(|f| f.id == id)?;
        let made = crate::io::from_bytes(file.data, &file.name)
            .ok()
            .map(|picture| {
                let picture = picture.doc;
                let pixels = doc.pixels_of(&picture);
                let made = doc.add_source(&file.name, picture.width, picture.height, pixels);
                doc.keep_layers_of(made, &picture);
                made
            });
        self.opened.insert(id.to_owned(), made);
        made
    }
}

/// The matrix that puts a `w` by `h` picture on these four corners (left top,
/// right top, right bottom, left bottom), if any does without bending it.
fn placed(corners: &[f64], w: f64, h: f64) -> Option<Matrix> {
    let [ax, ay, bx, by, cx, cy, dx, dy] = *corners else {
        return None;
    };
    let bent = (ax + cx - bx - dx).abs().max((ay + cy - by - dy).abs());
    let m = [
        (bx - ax) / w,
        (by - ay) / w,
        (dx - ax) / h,
        (dy - ay) / h,
        ax,
        ay,
    ];
    let flat = (m[0] * m[3] - m[1] * m[2]).abs() < 1e-9;
    (bent < 0.5 && !flat && m.iter().all(|v| v.is_finite())).then_some(m)
}

/// The smart object of a layer. `None`, with a note why, when only its
/// pixels can be kept.
pub fn smart(
    n: &mut Notes,
    doc: &mut Document,
    inside: &mut Inside,
    placed_layer: &PlacedLayer,
    record: Option<&RawLayer>,
    raw: &Raw,
) -> Option<SmartSpec> {
    let Some(source) = inside.source(doc, placed_layer.id.trim_end_matches('\0')) else {
        n.add("The file inside a smart object could not be opened, so its pixels are kept");
        return None;
    };
    let size = doc
        .source(source)
        .map(|s| (f64::from(s.w), f64::from(s.h)))?;
    let settings = record.and_then(|r| r.block(b"SoLd").or_else(|| r.block(b"SoLE")));
    let settings = settings.and_then(|b| versioned(b.get(8..)?));
    let warp = settings.as_ref().map_or(Warp::None, |d| warp(d, size));
    if matches!(warp, Warp::Named) {
        n.add("A smart object warped with one of the named shapes is kept as pixels");
        return None;
    }
    let corners = placed_layer
        .non_affine_transform
        .as_ref()
        .unwrap_or(&placed_layer.transform);
    let mut spec = match (placed(corners, size.0, size.1), &corners[..]) {
        (Some(transform), _) => SmartSpec::new(source, transform),
        // In perspective: the corners say it all.
        (None, &[a, b, c, d, e, f, g, h]) if !matches!(warp, Warp::Surface(_)) => {
            let mut spec = SmartSpec::new(source, crate::doc::IDENTITY);
            spec.bend = Some(Bend::Corners([[a, b], [c, d], [e, f], [g, h]]));
            spec
        }
        _ => {
            n.add("A smart object that is warped and in perspective is kept as pixels");
            return None;
        }
    };
    if let Warp::Surface(surface) = warp {
        spec.bend = Some(Bend::Surface(surface));
    }
    if let Some(d) = settings.as_ref()
        && let Some(fx) = inner(d, "filterFX")
    {
        match filters_in::list(n, fx) {
            Ok(all) => spec.filters = all,
            Err(name) => {
                n.add(&format!("A smart object with the smart filter \u{201c}{name}\u{201d}, whose settings Photogon cannot take over, is kept as pixels"));
                return None;
            }
        }
        spec.filters_off = yes(fx, "enab") == Some(false);
        spec.filter_mask.off = yes(fx, "filterMaskEnable") == Some(false);
        spec.filter_mask.plane = filter_mask(d, raw);
    }
    Some(spec)
}

/// The mask of the filters, unless it hides nothing.
fn filter_mask(d: &Descriptor, raw: &Raw) -> Option<Plane<u8>> {
    let Some(DescriptorValue::Text(place)) = d.get("placed") else {
        return None;
    };
    let place = place.trim_end_matches('\0');
    let mut blocks = raw
        .blocks
        .iter()
        .filter(|b| matches!(&b.0, b"FEid" | b"FXid"));
    let (rect, packing, data) = blocks.find_map(|b| filters_in::mask(b.1, place))?;
    let plane = sheet::read(raw, rect, packing, data)?;
    (plane.tile_count() > 0).then_some(plane)
}

#[cfg(test)]
mod tests {
    use super::placed;

    #[test]
    fn corners_become_a_matrix_unless_they_are_bent() {
        let m = placed(
            &[10.0, 20.0, 110.0, 20.0, 110.0, 70.0, 10.0, 70.0],
            200.0,
            100.0,
        );
        assert_eq!(m, Some([0.5, 0.0, 0.0, 0.5, 10.0, 20.0]));
        let bent = placed(&[0.0, 0.0, 100.0, 0.0, 80.0, 50.0, 0.0, 50.0], 100.0, 50.0);
        assert_eq!(bent, None);
        assert_eq!(placed(&[0.0; 8], 10.0, 10.0), None);
    }
}
