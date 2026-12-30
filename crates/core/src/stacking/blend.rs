//! Auto-Blend Layers (basic): a mask for each layer, so that together they
//! make one picture.

use rayon::prelude::*;

use super::align::AlignError;
use super::small::{Cells, Small};
use super::{cover, focus, seams, tones};
use crate::doc::{Document, LayerId};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendMethod {
    /// Side by side, with seams between them.
    #[default]
    Panorama,
    /// On top of each other: the sharpest parts of each.
    Stack,
}

/// Blends `ids` (bottom first). `even` also changes their colors so that no
/// edge shows where they meet.
pub fn auto_blend(
    doc: &mut Document,
    ids: &[LayerId],
    method: BlendMethod,
    even: bool,
) -> Result<(), AlignError> {
    let cells = Cells::over(doc.canvas());
    let seen: Vec<(LayerId, Small)> = ids
        .par_iter()
        .filter_map(|&id| Some((id, Small::of(doc, id, &cells)?)))
        .filter(|(_, s)| s.solid.iter().any(|v| *v))
        .collect();
    if seen.len() < 2 || seen.len() > 250 {
        return Err(AlignError::TooFew);
    }
    let (ids, layers): (Vec<LayerId>, Vec<Small>) = seen.into_iter().unzip();
    let used = match method {
        BlendMethod::Panorama => seams::panorama(&layers, &cells),
        BlendMethod::Stack => focus::sharpest(&layers, &cells),
    };
    cover::mask(doc, &ids, &used, &cells);
    if even {
        let shifts = tones::even_out(&layers, &used, &cells);
        for (id, shift) in ids.iter().zip(&shifts) {
            if let (Some(layer), Some(shift)) = (doc.layer_mut(*id), shift) {
                cover::recolor(layer, shift, &cells);
            }
        }
    }
    Ok(())
}
