//! Path Selection and Direct Selection: pick whole subpaths or single
//! points of the current path and move them.

use egui::{Pos2, pos2};
use photogon_core::doc::{PenPath, Point};

use super::path_hit::{anchor, anchor_at, current, handle_at, shift, sub_at};
use super::pen::Spot;
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// Screen distance within which a click grabs a point or a segment.
const REACH: f32 = 8.0;

pub(super) enum Drag {
    /// Everything picked moves with the pointer.
    Move {
        start: PenPath,
        from: Point,
    },
    Handle {
        start: PenPath,
        spot: Spot,
        after: bool,
    },
    Marquee {
        add: bool,
    },
}

/// What the picking tools remember between events.
#[derive(Default)]
pub struct PickState {
    /// Points picked with Direct Selection.
    pub spots: Vec<Spot>,
    /// Subpaths picked with Path Selection.
    pub subs: Vec<usize>,
    /// The box being dragged out, in document pixels.
    pub marquee: Option<(Pos2, Pos2)>,
    pub(super) drag: Option<Drag>,
}

impl PickState {
    pub fn clear(&mut self) {
        self.spots.clear();
        self.subs.clear();
        self.marquee = None;
        self.drag = None;
    }

    /// Whether a point is shown as picked.
    pub fn has(&self, spot: Spot) -> bool {
        self.spots.contains(&spot) || self.subs.contains(&spot.0)
    }
}

pub fn pointer(app: &mut PhotogonApp, view: View, p: Pointer, whole: bool) {
    let at = [p.x, p.y];
    let reach = REACH / view.scale();
    let Some((pen, tab)) = current(app) else {
        return;
    };
    if p.phase == Phase::Press {
        tab.finish_gesture();
        tab.begin_gesture(if whole { "Move Path" } else { "Drag Path" });
        let Some(mut path) = pen.open(tab) else {
            return;
        };
        press(&mut path, &mut pen.pick, at, reach, p, whole);
        return;
    }
    let Some(mut edit) = pen.open(tab) else {
        return;
    };
    let path = &mut *edit;
    match &pen.pick.drag {
        Some(Drag::Move { start, from }) => {
            let start = start.clone();
            let delta = [at[0] - from[0], at[1] - from[1]];
            shift(path, &start, &pen.pick, delta);
        }
        Some(Drag::Handle { start, spot, after }) => {
            let (start, spot, after) = (start.clone(), *spot, *after);
            *path = start;
            if let Some(a) = anchor(path, spot) {
                match (after, p.alt) {
                    (true, true) => a.after = at,
                    (false, true) => a.before = at,
                    (true, false) => a.pull(at),
                    (false, false) => a.pull([2.0 * a.point[0] - at[0], 2.0 * a.point[1] - at[1]]),
                }
            }
        }
        Some(Drag::Marquee { .. }) => {
            if let Some((from, to)) = &mut pen.pick.marquee {
                let _ = from;
                *to = pos2(at[0], at[1]);
            }
        }
        None => {}
    }
    if p.phase == Phase::Release {
        if let (Some(Drag::Marquee { add }), Some((a, b))) = (&pen.pick.drag, pen.pick.marquee) {
            let area = egui::Rect::from_two_pos(a, b);
            let inside: Vec<Spot> = path
                .subpaths
                .iter()
                .enumerate()
                .flat_map(|(s, sub)| {
                    sub.anchors
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| area.contains(pos2(a.point[0], a.point[1])))
                        .map(move |(i, _)| (s, i))
                })
                .collect();
            if !*add {
                pen.pick.spots.clear();
            }
            for spot in inside {
                if !pen.pick.spots.contains(&spot) {
                    pen.pick.spots.push(spot);
                }
            }
        }
        pen.pick.drag = None;
        pen.pick.marquee = None;
        drop(edit);
        super::text_line_path::redraw(app);
        if let Some(tab) = app.tab_mut() {
            tab.finish_gesture();
        }
        return;
    }
    drop(edit);
    super::text_line_path::redraw(app);
}

fn press(path: &mut PenPath, pick: &mut PickState, at: Point, reach: f32, p: Pointer, whole: bool) {
    if whole {
        pick.spots.clear();
        let Some(sub) = sub_at(path, at, reach) else {
            if !p.shift {
                pick.subs.clear();
            }
            return;
        };
        if p.shift && pick.subs.contains(&sub) {
            pick.subs.retain(|&s| s != sub);
            return;
        }
        if !p.shift && !pick.subs.contains(&sub) {
            pick.subs.clear();
        }
        if !pick.subs.contains(&sub) {
            pick.subs.push(sub);
        }
        if p.alt {
            // Alt-drag copies what is picked and moves the copies.
            let copies: Vec<_> = pick
                .subs
                .iter()
                .map(|&s| path.subpaths[s].clone())
                .collect();
            let first = path.subpaths.len();
            path.subpaths.extend(copies);
            pick.subs = (first..path.subpaths.len()).collect();
        }
        pick.drag = Some(Drag::Move {
            start: path.clone(),
            from: at,
        });
        return;
    }
    pick.subs.clear();
    if let Some((spot, after)) = handle_at(path, &pick.spots, at, reach) {
        pick.drag = Some(Drag::Handle {
            start: path.clone(),
            spot,
            after,
        });
        return;
    }
    let hit = anchor_at(path, at, reach).map(|s| vec![s]).or_else(|| {
        // A segment picks the two points at its ends.
        let near = path.nearest(at, reach)?;
        let (a, b) = path.subpaths[near.sub].ends(near.segment)?;
        Some(vec![(near.sub, a), (near.sub, b)])
    });
    match hit {
        Some(spots) => {
            if p.shift && spots.iter().all(|s| pick.spots.contains(s)) {
                pick.spots.retain(|s| !spots.contains(s));
                return;
            }
            if !p.shift && !spots.iter().all(|s| pick.spots.contains(s)) {
                pick.spots.clear();
            }
            for s in spots {
                if !pick.spots.contains(&s) {
                    pick.spots.push(s);
                }
            }
            pick.drag = Some(Drag::Move {
                start: path.clone(),
                from: at,
            });
        }
        None => {
            if !p.shift {
                pick.spots.clear();
            }
            let start = pos2(at[0], at[1]);
            pick.marquee = Some((start, start));
            pick.drag = Some(Drag::Marquee { add: p.shift });
        }
    }
}
