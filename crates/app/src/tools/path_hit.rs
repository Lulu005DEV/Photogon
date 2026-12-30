//! Finding what a click on a path lands on, and moving what is picked.

use kurbo::Shape;
use photogon_core::doc::{Anchor, PenPath, Point};

use super::path_pick::PickState;
use super::pen::Spot;
use crate::app::PhotogonApp;

pub(super) fn near(a: Point, b: Point, reach: f32) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= reach
}

/// A handle of a picked point under `at`.
pub(super) fn handle_at(
    path: &PenPath,
    spots: &[Spot],
    at: Point,
    reach: f32,
) -> Option<(Spot, bool)> {
    spots.iter().find_map(|&spot| {
        let a = path.subpaths.get(spot.0)?.anchors.get(spot.1)?;
        [(a.after, true), (a.before, false)]
            .into_iter()
            .find(|&(h, _)| h != a.point && near(h, at, reach))
            .map(|(_, after)| (spot, after))
    })
}

pub(super) fn anchor_at(path: &PenPath, at: Point, reach: f32) -> Option<Spot> {
    path.subpaths.iter().enumerate().find_map(|(s, sub)| {
        let i = sub.anchors.iter().position(|a| near(a.point, at, reach))?;
        Some((s, i))
    })
}

pub(super) fn anchor(path: &mut PenPath, spot: Spot) -> Option<&mut Anchor> {
    path.subpaths.get_mut(spot.0)?.anchors.get_mut(spot.1)
}

/// The subpath a click on its line or inside it picks.
pub(super) fn sub_at(path: &PenPath, at: Point, reach: f32) -> Option<usize> {
    if let Some((s, _)) = anchor_at(path, at, reach) {
        return Some(s);
    }
    if let Some(hit) = path.nearest(at, reach) {
        return Some(hit.sub);
    }
    let p = kurbo::Point::new(f64::from(at[0]), f64::from(at[1]));
    (0..path.subpaths.len()).rev().find(|&s| {
        let one = PenPath {
            name: String::new(),
            subpaths: vec![path.subpaths[s].clone()],
            ..PenPath::default()
        };
        path.subpaths[s].closed && photogon_core::vector::bez_of(&one.commands()).winding(p) != 0
    })
}

pub(super) fn current(
    app: &mut PhotogonApp,
) -> Option<(&mut super::pen::PenState, &mut crate::session::Tab)> {
    let tab = app.tabs.get_mut(app.current)?;
    Some((&mut app.tools.pen, tab))
}

/// Moves what is picked, starting from `start`, by the pointer's travel.
pub(super) fn shift(path: &mut PenPath, start: &PenPath, pick: &PickState, delta: Point) {
    let moved = |s: usize, i: usize| pick.spots.contains(&(s, i)) || pick.subs.contains(&s);
    for (s, sub) in start.subpaths.iter().enumerate() {
        for (i, a) in sub.anchors.iter().enumerate() {
            if moved(s, i)
                && let Some(target) = anchor(path, (s, i))
            {
                *target = *a;
                target.move_to([a.point[0] + delta[0], a.point[1] + delta[1]]);
            }
        }
    }
}

/// Arrow keys move what is picked; with Path Selection a whole shape too.
pub fn nudge(app: &mut PhotogonApp, dx: f32, dy: f32) {
    let whole = app.tools.current == super::Tool::PathSelect;
    if whole && super::shape_pick::nudge(app, (dx, dy)) {
        return;
    }
    let Some((pen, tab)) = current(app) else {
        return;
    };
    if pen.pick.subs.is_empty() && pen.pick.spots.is_empty() {
        return;
    }
    let place = pen.place(tab);
    let pick = &pen.pick;
    tab.edit("Move Path", |doc| {
        if let Some(mut path) = place.open(doc) {
            let start = path.clone();
            shift(&mut path, &start, pick, [dx, dy]);
        }
    });
}

/// Backspace or Delete: removes what is picked.
pub fn delete(app: &mut PhotogonApp) {
    let Some((pen, tab)) = current(app) else {
        return;
    };
    let place = pen.place(tab);
    let (mut subs, mut spots) = (pen.pick.subs.clone(), pen.pick.spots.clone());
    if subs.is_empty() && spots.is_empty() {
        return;
    }
    tab.edit("Delete Path Component", |doc| {
        let Some(mut path) = place.open(doc) else {
            return;
        };
        spots.sort_unstable_by(|a, b| b.cmp(a));
        for (s, i) in spots {
            if let Some(sub) = path.subpaths.get_mut(s)
                && i < sub.anchors.len()
            {
                sub.anchors.remove(i);
            }
        }
        subs.sort_unstable_by(|a, b| b.cmp(a));
        for s in subs {
            if s < path.subpaths.len() {
                path.subpaths.remove(s);
            }
        }
        path.subpaths.retain(|s| !s.anchors.is_empty());
        drop(path);
        super::pen::tidy(doc, place);
    });
    pen.pick.clear();
}
