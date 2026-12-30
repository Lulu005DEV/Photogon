//! Starting a transform.

use super::smart::Own;
use super::*;

pub fn begin(app: &mut PhotogonApp) {
    begin_with(app, Mode::Free, false);
}

/// Starts a transform of the picked layers (or, with `outline`, of the
/// selection's outline) in the given mode.
pub fn begin_with(app: &mut PhotogonApp, mode: Mode, outline: bool) {
    begin_around(app, mode, outline, false);
}

/// The same. With `selection` the box is that of the whole selection, not
/// only of the pixels in it.
pub(super) fn begin_around(app: &mut PhotogonApp, mode: Mode, outline: bool, selection: bool) {
    let points = path::Points::of(app).filter(|_| !outline);
    let box_of_path = points
        .as_ref()
        .and_then(|p| p.bounds(&app.tab()?.doc))
        .map(|b| (Vec::new(), b));
    let found = box_of_path.or_else(|| {
        let t = app.tab()?;
        if outline {
            return Some((Vec::new(), select::bounds(&t.doc)?));
        }
        let movable = |id: &LayerId| t.doc.can_transform(*id);
        let layers: Vec<LayerId> = t.linked_targets().into_iter().filter(movable).collect();
        let area = layers
            .iter()
            .filter_map(|&id| transform_bounds(&t.doc, id))
            .reduce(|a, b| a.union(b))?;
        Some((layers, area))
    });
    let Some((layers, bounds)) = found else {
        app.status = if outline {
            "There is no selection to transform.".into()
        } else {
            "There is nothing on this layer to transform.".into()
        };
        return;
    };
    let points = points.filter(|_| layers.is_empty());
    let framed = app.tab().and_then(|t| t.part_to_change(&layers));
    let part = framed.map_or(FramePart::Both, |f| f.1);
    // A frame as a whole, or its outline, has the box of the outline.
    let look_inside = framed.is_none() || part == FramePart::Content;
    let own = app
        .tab()
        .filter(|_| look_inside)
        .and_then(|t| Own::of(&t.doc, &layers));
    let bounds = match (framed, &own) {
        (Some((id, part)), None) => app
            .tab()
            .and_then(|t| t.doc.part_box(id, part))
            .unwrap_or(bounds),
        _ => bounds,
    };
    let whole = app
        .tab()
        .filter(|_| selection && framed.is_none() && own.is_none());
    let bounds = whole.and_then(|t| select::bounds(&t.doc)).unwrap_or(bounds);
    let (area, bounds) = (bounds, own.as_ref().map_or(bounds, |o| o.size));
    if !app.begin_preview() {
        return;
    }
    let mut session = Session {
        layers,
        outline,
        bounds,
        base: own.as_ref().map_or(Base::Plain, Own::base),
        params: Params::default(),
        first: Params::default(),
        own,
        area,
        part,
        mode: Mode::Free,
        only: Only::Anything,
        pivot: Vec2::ZERO,
        method: Quality::Automatic,
        quad: [Pos2::ZERO; 4],
        grid: Lattice::even(bounds),
        shape: None,
        cut: None,
        pins: Vec::new(),
        pin: None,
        facets: Facets::default(),
        plane: None,
        carve: None,
        path: None,
        laying_out: true,
        touched: false,
        placing: false,
        drag: None,
        grabbed: None,
    };
    session.params = match &session.own {
        Some(own) => Params::of(own.map, session.origin_center()),
        None => Params {
            center: session.origin_center(),
            ..Params::default()
        },
    };
    session.first = session.params;
    session.path = points;
    session.change_mode(mode);
    app.transform = Some(session);
}
