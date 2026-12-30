//! Which record of a PSD is about which layer, and small repairs to layers
//! that were just read.

use ag_psd::psd::Layer as PsdLayer;

use super::raw::{Raw, RawLayer};
use crate::adjust::{Adjustment, LevelsChannel, straight_curves};
use crate::doc::{Layer, LayerKind};
use crate::geom::IRect;
use crate::tile::{InkPx, Pixels};

/// The records that stand for a layer or a group, in the order `ag-psd`'s
/// tree comes to them when each group's layers are counted before the group.
pub fn order(raw: &Raw) -> Vec<usize> {
    (0..raw.layers.len())
        .filter(|&i| !raw.layers[i].ends_group())
        .collect()
}

/// How many layers and groups lie in a layer.
pub fn within(layer: &PsdLayer) -> usize {
    let own = layer.children.iter().flatten();
    own.map(|c| 1 + within(c)).sum()
}

pub fn same_place(source: &PsdLayer, record: &RawLayer) -> bool {
    let own = [source.top, source.left, source.bottom, source.right];
    let own = own.map(|v| v.unwrap_or(0.0) as i32);
    let [top, left, bottom, right] = record.rect;
    // `patch::readable` empties a box that ends before it begins.
    let real = if bottom < top || right < left {
        [top, left, top, left]
    } else {
        record.rect
    };
    source.children.is_some() || own == real
}

/// Whether two pictures are more than rounding apart in many places.
pub fn differ(a: &Pixels, b: &Pixels, area: IRect) -> bool {
    let (a, b) = (a.read_inks(area), b.read_inks(area));
    let far = |(a, b): &(&InkPx, &InkPx)| (0..5).any(|k| (a[k] - b[k]).abs() > 0.03);
    a.iter().zip(&b).filter(far).count() * 50 > a.len()
}

/// In a grayscale file the curve of the gray channel is stored where red's
/// is in a colour one.
pub fn one_channel(layer: &mut Layer) {
    let LayerKind::Adjustment(a) = &mut layer.props.kind else {
        return;
    };
    match a.as_mut() {
        Adjustment::Levels(all) => {
            let gray = all[1];
            *all = [LevelsChannel::default(); 5];
            all[0] = gray;
        }
        Adjustment::Curves(all) => {
            let gray = std::mem::take(&mut all[1]);
            *all = straight_curves();
            all[0] = gray;
        }
        _ => {}
    }
}
