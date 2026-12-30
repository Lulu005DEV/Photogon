//! Linking, aligning and distributing layers.

use super::{Document, LayerId};
use crate::geom::IRect;

/// Which edge or centre of the chosen layers to line up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    HCenter,
    Right,
    Top,
    VCenter,
    Bottom,
}

/// How to space three or more layers evenly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distribute {
    HCenters,
    VCenters,
    HSpacing,
    VSpacing,
}

impl Document {
    /// Where a layer's pixels are, including everything inside a group.
    pub fn content_bounds(&self, id: LayerId) -> IRect {
        self.subtree(id)
            .iter()
            .filter_map(|&i| self.layer(i))
            .map(|l| self.own_bounds(l))
            .filter(|b| !b.is_empty())
            .fold(IRect::EMPTY, |a, b| a.union(b))
    }

    /// Layers with something to line up, and whether each may be moved.
    fn measured(&self, ids: &[LayerId]) -> Vec<(LayerId, IRect, bool)> {
        ids.iter()
            .filter_map(|&id| {
                let bounds = self.content_bounds(id);
                let free = !self.layer(id)?.locks().position;
                (!bounds.is_empty()).then_some((id, bounds, free))
            })
            .collect()
    }

    /// Moves layers so they share an edge or centre. With `reference` the
    /// layers line up with that rectangle, otherwise with their joint bounds.
    /// Returns whether anything moved.
    pub fn align_layers(&mut self, ids: &[LayerId], how: Align, reference: Option<IRect>) -> bool {
        let items = self.measured(ids);
        let Some(first) = items.first().map(|i| i.1) else {
            return false;
        };
        let target = reference.unwrap_or_else(|| items.iter().fold(first, |a, i| a.union(i.1)));
        let mut moved = false;
        for (id, b, free) in items {
            let (dx, dy) = match how {
                Align::Left => (target.x - b.x, 0),
                Align::HCenter => (centre(target.x, target.w) - centre(b.x, b.w), 0),
                Align::Right => (target.right() - b.right(), 0),
                Align::Top => (0, target.y - b.y),
                Align::VCenter => (0, centre(target.y, target.h) - centre(b.y, b.h)),
                Align::Bottom => (0, target.bottom() - b.bottom()),
            };
            if free && (dx, dy) != (0, 0) {
                self.translate_layer(id, dx, dy);
                moved = true;
            }
        }
        moved
    }

    /// Spaces three or more layers evenly between the two outermost ones.
    pub fn distribute_layers(&mut self, ids: &[LayerId], how: Distribute) -> bool {
        let mut items = self.measured(ids);
        if items.len() < 3 {
            return false;
        }
        let horizontal = matches!(how, Distribute::HCenters | Distribute::HSpacing);
        let span = |b: &IRect| if horizontal { (b.x, b.w) } else { (b.y, b.h) };
        items.sort_by_key(|i| span(&i.1).0 + span(&i.1).1 / 2);
        let n = items.len() as i32;
        let (first, last) = (span(&items[0].1), span(&items[items.len() - 1].1));
        let spacing = matches!(how, Distribute::HSpacing | Distribute::VSpacing);
        let mut cursor = first.0 + first.1;
        let gap = if spacing {
            let total: i32 = items.iter().map(|i| span(&i.1).1).sum();
            (last.0 + last.1 - first.0 - total) / (n - 1)
        } else {
            0
        };
        let (c0, c1) = (centre(first.0, first.1), centre(last.0, last.1));
        let mut moved = false;
        for (index, (id, b, free)) in items.iter().enumerate().skip(1).take(items.len() - 2) {
            let (start, size) = span(b);
            let delta = if spacing {
                let want = cursor + gap;
                cursor = want + size;
                want - start
            } else {
                c0 + (c1 - c0) * index as i32 / (n - 1) - centre(start, size)
            };
            if *free && delta != 0 {
                let (dx, dy) = if horizontal { (delta, 0) } else { (0, delta) };
                self.translate_layer(*id, dx, dy);
                moved = true;
            }
        }
        moved
    }

    /// Gives these layers one shared link number.
    pub fn link_layers(&mut self, ids: &[LayerId]) -> bool {
        if ids.len() < 2 {
            return false;
        }
        let next = self.layers().map(|l| l.props.link).max().unwrap_or(0) + 1;
        for &id in ids {
            if let Some(layer) = self.layer_mut(id) {
                layer.props.link = next;
            }
        }
        true
    }

    pub fn unlink_layers(&mut self, ids: &[LayerId]) -> bool {
        let mut changed = false;
        for &id in ids {
            if let Some(layer) = self.layer_mut(id).filter(|l| l.props.link != 0) {
                layer.props.link = 0;
                changed = true;
            }
        }
        changed
    }

    /// `ids` plus every layer linked to any of them, without repeats.
    pub fn with_links(&self, ids: &[LayerId]) -> Vec<LayerId> {
        let numbers: Vec<u32> = ids
            .iter()
            .filter_map(|&id| self.layer(id))
            .map(|l| l.props.link)
            .filter(|&n| n != 0)
            .collect();
        let mut out: Vec<LayerId> = ids.to_vec();
        for layer in self.layers() {
            if numbers.contains(&layer.props.link) && !out.contains(&layer.id) {
                out.push(layer.id);
            }
        }
        out
    }
}

fn centre(start: i32, size: i32) -> i32 {
    start + size / 2
}
