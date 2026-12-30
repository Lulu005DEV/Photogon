//! Works out which canvas tiles need redrawing between two document states.

use std::collections::BTreeMap;

use crate::cms::ViewAids;
use crate::doc::mask_soft::reach as reach_of;
use crate::doc::{Document, Layer, LayerKind};
use crate::geom::IRect;
use crate::tile::{TileCoord, tiles_in};

/// A tile and the part of it that may differ, in canvas space.
pub type Part = (TileCoord, IRect);

/// Every tile of the canvas, whole.
fn everything(doc: &Document) -> Vec<Part> {
    tiles_in(doc.canvas()).map(|c| (c, c.rect())).collect()
}

/// Tiles whose composite may differ. `old = None` means nothing is drawn yet.
pub fn dirty_tiles(old: Option<&Document>, new: &Document) -> Vec<TileCoord> {
    dirty_parts(old, new).into_iter().map(|p| p.0).collect()
}

fn dirty_parts(old: Option<&Document>, new: &Document) -> Vec<Part> {
    let all = || everything(new);
    let Some(old) = old else {
        return all();
    };
    if (old.width, old.height) != (new.width, new.height)
        || old.info.mode != new.info.mode
        || old.is_light() != new.is_light()
        || old.root != new.root
        || old.layers.len() != new.layers.len()
    {
        return all();
    }
    // Visible channels are drawn over everything, so any change redraws all.
    let shown = |d: &Document| {
        d.channels()
            .iter()
            .filter(|c| c.visible)
            .cloned()
            .collect::<Vec<_>>()
    };
    if shown(old) != shown(new) {
        return all();
    }
    let mut dirty = BTreeMap::new();
    let around = super::reach(new).max(super::reach(old));
    for layer in new.layers() {
        let Some(before) = old.layer(layer.id) else {
            return all();
        };
        // These affect pixels beyond their own.
        let global = matches!(
            layer.props.kind,
            LayerKind::Group { .. } | LayerKind::Adjustment(_) | LayerKind::Fill(_)
        );
        let mask_moved = match (&before.mask, &layer.mask) {
            (None, None) => false,
            (Some(a), Some(b)) => a.fill() != b.fill(),
            _ => true,
        };
        let feather = |l: &Layer| {
            let vector = l.props.vector_mask.as_ref().map_or(0.0, |v| v.feather);
            reach_of(l.props.mask_feather.max(vector))
        };
        let reach = before
            .props
            .effects
            .margin()
            .max(layer.props.effects.margin())
            .max(feather(before))
            .max(feather(layer));
        let mut touch = |rect: IRect| mark(&mut dirty, rect.inflate(reach + around), new.canvas());
        if !alike(before, layer) || mask_moved {
            // So does a style that fills the layer.
            let fills = |l: &Layer| !l.props.advanced.transparency_shapes;
            if global || fills(before) || fills(layer) {
                return all();
            }
            touch(extent(before));
            touch(extent(layer));
        } else {
            let (dx, dy) = layer.props.offset;
            for coord in layer.pixels.changed_tiles(&before.pixels) {
                let part = layer.pixels.changed_within(&before.pixels, coord);
                touch(part.translate(dx, dy));
            }
            if let (Some(a), Some(b)) = (&before.mask, &layer.mask) {
                for coord in b.changed_tiles(a) {
                    touch(coord.rect().translate(dx, dy));
                }
            }
        }
    }
    dirty.into_iter().collect()
}

/// `dirty_tiles`, plus what the Quick Mask and mask overlays of a window draw:
/// tiles where the selection changed, or everything when the overlaid layer's
/// mask or settings changed.
pub fn dirty_tiles_for(old: Option<&Document>, new: &Document, aids: &ViewAids) -> Vec<TileCoord> {
    let parts = dirty_parts_for(old, new, aids);
    parts.into_iter().map(|p| p.0).collect()
}

/// `dirty_tiles_for` with the part of each tile that may differ.
pub fn dirty_parts_for(old: Option<&Document>, new: &Document, aids: &ViewAids) -> Vec<Part> {
    let mut tiles = dirty_parts(old, new);
    let Some(old) = old else {
        return tiles;
    };
    let all = || everything(new);
    if aids.quick_mask {
        match (&old.selection, &new.selection) {
            (None, None) => {}
            (Some(a), Some(b)) => {
                let changed = a.changed_tiles(b).into_iter();
                tiles.extend(changed.map(|c| (c, c.rect())));
            }
            _ => return all(),
        }
    }
    for id in [aids.mask_overlay, aids.mask_alone].into_iter().flatten() {
        let (before, after) = (old.layer(id), new.layer(id));
        let same = match (before, after) {
            (Some(a), Some(b)) => {
                a.props == b.props
                    && match (&a.mask, &b.mask) {
                        (Some(x), Some(y)) => x.same_as(y),
                        (None, None) => true,
                        _ => false,
                    }
            }
            (None, None) => true,
            _ => false,
        };
        if !same {
            return all();
        }
    }
    let mut each = BTreeMap::new();
    for (coord, part) in tiles {
        join(&mut each, coord, part);
    }
    each.into_iter().collect()
}

/// Whether two states of a layer are drawn alike as far as their settings go.
/// Of a smart object only the pixels count, not how they were made.
fn alike(a: &Layer, b: &Layer) -> bool {
    if a.props == b.props {
        return true;
    }
    let smart = |l: &Layer| matches!(l.props.kind, LayerKind::Smart(_));
    if !smart(a) || !smart(b) {
        return false;
    }
    let mut props = a.props.clone();
    props.kind = b.props.kind.clone();
    props == b.props
}

/// Coarse canvas-space area a layer's pixels can cover.
fn extent(layer: &Layer) -> IRect {
    let (dx, dy) = layer.props.offset;
    layer.pixels.tile_bounds().translate(dx, dy)
}

fn mark(all: &mut BTreeMap<TileCoord, IRect>, rect: IRect, canvas: IRect) {
    let rect = rect.intersect(canvas);
    for coord in tiles_in(rect) {
        join(all, coord, rect.intersect(coord.rect()));
    }
}

fn join(all: &mut BTreeMap<TileCoord, IRect>, coord: TileCoord, part: IRect) {
    let known = all.entry(coord).or_insert(IRect::EMPTY);
    *known = known.union(part);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::WHITE;

    #[test]
    fn painting_one_pixel_dirties_one_tile() {
        let old = Document::new(1000, 600, Some(WHITE));
        let mut new = old.clone();
        assert!(dirty_tiles(Some(&old), &new).is_empty());
        if let Some(layer) = new.active_layer_mut() {
            layer.pixels.set(700, 300, [0.1, 0.2, 0.3, 1.0]);
        }
        assert_eq!(
            dirty_tiles(Some(&old), &new),
            vec![TileCoord { x: 2, y: 1 }]
        );
        assert_eq!(dirty_tiles(None, &new).len(), 12);
        let none = ViewAids::default();
        assert_eq!(
            dirty_parts_for(Some(&old), &new, &none)[0].1,
            IRect::new(700, 300, 1, 1),
            "and only one pixel of it"
        );
    }
}
