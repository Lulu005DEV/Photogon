//! Working out which edits lead from one state of a document to the next, so
//! that a recording can hold them.

use super::packed::Packed;
use super::step::Fonts;
use super::{Act, Change, Edit};
use crate::doc::{Document, Layer, LayerId, LayerKind};

/// More layers than this changed at once is not something to repeat.
const MANY: usize = 12;

/// The edits that a step of the history called `label` stands for. `None` if
/// they cannot all be written down.
pub fn derive(
    before: &Document,
    after: &Document,
    label: &str,
    fonts: &Fonts,
) -> Option<Vec<Edit>> {
    if (before.width, before.height) != (after.width, after.height)
        || before.depth != after.depth
        || before.channels() != after.channels()
        || before.paths != after.paths
    {
        return None;
    }
    let edits = found(before, after, label)?;
    // They are only kept if they do lead there.
    let mut tried = before.clone();
    for edit in &edits {
        edit.run(&mut tried, fonts).ok()?;
    }
    alike(&tried, after).then_some(edits)
}

fn name_of(doc: &Document, id: LayerId) -> Option<String> {
    doc.layer(id).map(|l| l.props.name.clone())
}

fn found(before: &Document, after: &Document, label: &str) -> Option<Vec<Edit>> {
    let gone: Vec<LayerId> = missing(before, after);
    let new: Vec<LayerId> = missing(after, before);
    let mut out = Vec::new();
    if let Some(act) = Act::named(label) {
        match act {
            // Each layer that went, by name.
            Act::Delete => {
                for id in gone.iter().filter(|&&id| {
                    let parent = before.parent_of(id);
                    parent.is_none_or(|p| !gone.contains(&p))
                }) {
                    out.push(Edit::Pick(name_of(before, *id)?));
                    out.push(Edit::Act(Act::Delete));
                }
                pick_after(after, &mut out);
                return (out.len() <= 2 * MANY).then_some(out);
            }
            // With several layers picked it takes them all.
            Act::Duplicate | Act::Group if new.len() > 1 => return None,
            _ => return Some(vec![Edit::Act(act)]),
        }
    }
    if !gone.is_empty() {
        return None;
    }
    selection(before, after, &mut out)?;
    match new[..] {
        [] => changes(before, after, &mut out)?,
        [id] => new_layer(after, id, &mut out)?,
        _ => return None,
    }
    (!out.is_empty()).then_some(out)
}

/// The layers of `a` that `b` does not have.
fn missing(a: &Document, b: &Document) -> Vec<LayerId> {
    let rows = a.all_rows().into_iter().map(|r| r.id);
    rows.filter(|&id| b.layer(id).is_none()).collect()
}

/// The layer that is active afterwards, where that is not the one an edit
/// leaves active.
fn pick_after(after: &Document, out: &mut Vec<Edit>) {
    if let Some(name) = after.active.and_then(|id| name_of(after, id)) {
        out.push(Edit::Pick(name));
    }
}

fn selection(before: &Document, after: &Document, out: &mut Vec<Edit>) -> Option<()> {
    let same = match (&before.selection, &after.selection) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same_as(b),
        _ => false,
    };
    if same {
        return Some(());
    }
    out.push(match &after.selection {
        None => Edit::Act(Act::Deselect),
        Some(plane) => Edit::Select(Packed::of(plane)?),
    });
    Some(())
}

/// Text, shapes, fills, adjustments and empty layers can be made again;
/// pixels that came from somewhere cannot.
fn new_layer(after: &Document, id: LayerId, out: &mut Vec<Edit>) -> Option<()> {
    let layer = after.layer(id)?;
    let known = match layer.props.kind {
        LayerKind::Raster => layer.pixel_bounds().is_empty(),
        LayerKind::Smart(_) | LayerKind::Group { .. } => false,
        _ => true,
    };
    if !known || layer.props.artboard.is_some() {
        return None;
    }
    let mask = match &layer.mask {
        None => None,
        Some(m) if m.tile_count() == 0 && m.fill() == 255 => None,
        Some(m) if m.fill() == 0 => {
            let (dx, dy) = layer.props.offset;
            Some(Packed::of(&crate::transform::shift_plane(m, dx, dy))?)
        }
        Some(_) => return None,
    };
    let mut props = layer.props.clone();
    props.link = 0;
    out.push(Edit::NewLayer(Box::new(props), mask));
    let plain = layer.mask.is_some()
        && out
            .last()
            .is_some_and(|e| matches!(e, Edit::NewLayer(_, None)));
    if plain {
        out.push(Edit::Act(Act::AddMask));
    }
    Some(())
}

fn changes(before: &Document, after: &Document, out: &mut Vec<Edit>) -> Option<()> {
    let mut at = before.active;
    let mut count = 0;
    for new in after.layers() {
        let old = before.layer(new.id)?;
        if let Some(change) = changed(old, new)? {
            count += 1;
            if at != Some(new.id) {
                out.push(Edit::Pick(old.props.name.clone()));
                at = Some(new.id);
            }
            out.push(Edit::Change(Box::new(change)));
        }
    }
    order(before, after, &mut at, out)?;
    (count <= MANY).then_some(())
}

/// `None` when the layer changed in a way that is not written down.
fn changed(old: &Layer, new: &Layer) -> Option<Option<Change>> {
    let mask = match (&old.mask, &new.mask) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same_as(b),
        _ => false,
    };
    if !mask {
        return None;
    }
    if old.props == new.props {
        let still = old.pixels.same_as(&new.pixels);
        return still.then_some(None);
    }
    if let (LayerKind::Group { .. }, LayerKind::Group { children, .. }) =
        (&old.props.kind, &new.props.kind)
    {
        // What is in it is a matter of the order.
        let mut like = old.props.clone();
        if let LayerKind::Group { children: c, .. } = &mut like.kind {
            c.clone_from(children);
        }
        let change = Change::between(&like, &new.props)?;
        return Some((change != Change::default()).then_some(change));
    }
    let pixels = old.pixels.same_as(&new.pixels);
    let described = old.props.kind != new.props.kind;
    if !pixels && !described {
        return None;
    }
    Change::between(&old.props, &new.props).map(Some)
}

/// One layer that went up or down in its own list.
fn order(
    before: &Document,
    after: &Document,
    at: &mut Option<LayerId>,
    out: &mut Vec<Edit>,
) -> Option<()> {
    let mut lists = vec![None];
    lists.extend(after.layers().filter(|l| l.is_group()).map(|l| Some(l.id)));
    for parent in lists {
        let (a, b) = (before.siblings(parent), after.siblings(parent));
        if a == b {
            continue;
        }
        let same = a.len() == b.len() && a.iter().all(|i| b.contains(i));
        let moved = after.active.filter(|id| a.contains(id) && same)?;
        let place = |list: &[LayerId]| list.iter().position(|&i| i == moved);
        let by = place(b)? as i32 - place(a)? as i32;
        if *at != Some(moved) {
            out.push(Edit::Pick(name_of(before, moved)?));
            *at = Some(moved);
        }
        out.push(Edit::Order(by));
    }
    Some(())
}

/// Whether two documents have the same layers, as far as their settings go,
/// and as much selected.
fn alike(a: &Document, b: &Document) -> bool {
    let (rows, others) = (a.all_rows(), b.all_rows());
    let bounds = |d: &Document| d.selection.as_ref().map(crate::tile::Plane::content_bounds);
    rows.len() == others.len()
        && bounds(a) == bounds(b)
        && rows.iter().zip(&others).all(|(x, y)| {
            let (Some(x), Some(y)) = (a.layer(x.id), b.layer(y.id)) else {
                return false;
            };
            let kinds = match (&x.props.kind, &y.props.kind) {
                (LayerKind::Group { .. }, LayerKind::Group { .. })
                | (LayerKind::Smart(_), LayerKind::Smart(_)) => true,
                (p, q) => p == q,
            };
            kinds
                && x.props.name == y.props.name
                && x.props.visible == y.props.visible
                && (x.props.opacity - y.props.opacity).abs() < 1e-4
                && x.props.blend == y.props.blend
                && x.mask.is_some() == y.mask.is_some()
                && x.pixel_bounds() == y.pixel_bounds()
        })
}
