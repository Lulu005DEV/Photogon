//! Colour Sampler, Ruler and Count: marks on the picture that measure it.
//! They are saved in the project and never change the pixels.

use photogon_core::doc::{MAX_SAMPLERS, Ruler};

use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::session::Tab;

/// What a drag has hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Grab {
    Sampler(usize),
    /// An end of the ruler: true for the far end.
    RulerEnd(bool),
    NewRuler,
    Note(u32),
}

/// The mark being dragged, the note being edited and its unsaved text.
#[derive(Debug, Default)]
pub struct Marking {
    pub(super) grab: Option<Grab>,
    pub note: Option<u32>,
    pub draft: Option<(u32, String)>,
}

impl Marking {
    /// Forgets a drag in progress, as when another tool is chosen.
    pub fn cancel(&mut self) {
        self.grab = None;
    }
}

fn pixel_of(p: Pointer) -> (i32, i32) {
    (p.x.floor() as i32, p.y.floor() as i32)
}

pub(super) fn reach(view: View) -> f32 {
    (8.0 / view.scale()).max(2.0)
}

/// The nearest of `points` to `at` within `reach`.
pub(super) fn nearest(points: &[(f32, f32)], at: (f32, f32), reach: f32) -> Option<usize> {
    let far = |q: &(f32, f32)| (q.0 - at.0).hypot(q.1 - at.1);
    let best = points
        .iter()
        .enumerate()
        .min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
    (far(best.1) <= reach).then_some(best.0)
}

/// Pixel positions as the points they are drawn at (the pixel's centre).
pub(super) fn centres(points: &[(i32, i32)]) -> Vec<(f32, f32)> {
    points
        .iter()
        .map(|p| (p.0 as f32 + 0.5, p.1 as f32 + 0.5))
        .collect()
}

pub(super) fn inside(tab: &Tab, at: (i32, i32)) -> bool {
    at.0 >= 0 && at.1 >= 0 && (at.0 as u32) < tab.doc.width && (at.1 as u32) < tab.doc.height
}

fn keep_inside(tab: &Tab, p: (f32, f32)) -> (f32, f32) {
    (
        p.0.clamp(0.0, tab.doc.width as f32),
        p.1.clamp(0.0, tab.doc.height as f32),
    )
}

/// Colour Sampler: click pins a point, drag moves it, Alt-click removes it.
pub fn sampler(app: &mut PhotogonApp, view: View, p: Pointer) {
    let (near_in, grab) = (reach(view), app.tools.marking.grab);
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let at = pixel_of(p);
    let marks = &tab.doc.extras.marks;
    let near = nearest(&centres(&marks.samplers), (p.x, p.y), near_in);
    let (mut grab, mut status) = (grab, None);
    match (p.phase, near) {
        (Phase::Press, Some(i)) if p.alt => {
            tab.edit("Remove Sampler", |doc| doc.extras.marks.samplers.remove(i));
        }
        (Phase::Press, Some(i)) => grab = Some(Grab::Sampler(i)),
        (Phase::Press, None) if !inside(tab, at) => {}
        (Phase::Press, None) if marks.samplers.len() >= MAX_SAMPLERS => {
            status = Some("All four color samplers are in use. Alt-click one to remove it.");
        }
        (Phase::Press, None) => {
            tab.edit("Color Sampler", |doc| doc.extras.marks.add_sampler(at));
        }
        (Phase::Drag | Phase::Release, _) => {
            if let Some(Grab::Sampler(i)) = grab {
                let to = (
                    at.0.clamp(0, tab.doc.width as i32 - 1),
                    at.1.clamp(0, tab.doc.height as i32 - 1),
                );
                if marks.samplers.get(i).is_some_and(|&was| was != to) {
                    tab.begin_gesture("Move Sampler");
                    tab.doc.extras.marks.samplers[i] = to;
                }
            }
        }
    }
    app.tools.marking.grab = grab;
    finish(app, p);
    if let Some(text) = status {
        app.status = text.into();
    }
}

/// Ends a drag on release.
fn finish(app: &mut PhotogonApp, p: Pointer) {
    if p.phase == Phase::Release {
        app.tools.marking.grab = None;
        if let Some(tab) = app.tab_mut() {
            tab.finish_gesture();
        }
    }
}

/// Ruler: drag a line; drag an end to change it. Shift keeps 45-degree steps.
pub fn ruler(app: &mut PhotogonApp, view: View, p: Pointer) {
    let (anchor, near_in) = (app.tools.anchor, reach(view));
    let mut grab = app.tools.marking.grab;
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let was = tab.doc.extras.marks.ruler;
    if p.phase == Phase::Press {
        let ends: Vec<(f32, f32)> = was.map(|r| vec![r.from, r.to]).unwrap_or_default();
        grab = Some(match nearest(&ends, (p.x, p.y), near_in) {
            Some(i) => Grab::RulerEnd(i == 1),
            None => Grab::NewRuler,
        });
    }
    let to = keep_inside(tab, (p.x, p.y));
    // The fixed end, and the end that follows the pointer.
    let ends = match (grab, was) {
        (Some(Grab::NewRuler), _) => Some((anchor, to)),
        (Some(Grab::RulerEnd(true)), Some(r)) => Some((r.from, to)),
        (Some(Grab::RulerEnd(false)), Some(r)) => Some((r.to, to)),
        _ => None,
    };
    if let (Some((fixed, free)), false) = (ends, p.phase == Phase::Press) {
        let free = if p.shift {
            Ruler::snapped(fixed, free)
        } else {
            free
        };
        let new = match grab {
            Some(Grab::RulerEnd(false)) => Ruler {
                from: free,
                to: fixed,
            },
            _ => Ruler {
                from: fixed,
                to: free,
            },
        };
        if new.length() >= 1.0 && was != Some(new) {
            tab.begin_gesture("Ruler");
            tab.doc.extras.marks.ruler = Some(new);
        }
    }
    app.tools.marking.grab = grab;
    finish(app, p);
}

/// Count: click adds a numbered point, Alt-click removes the nearest.
pub fn count(app: &mut PhotogonApp, view: View, p: Pointer) {
    if p.phase != Phase::Press {
        return;
    }
    let near_in = reach(view);
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let at = pixel_of(p);
    let near = nearest(&centres(&tab.doc.extras.marks.counts), (p.x, p.y), near_in);
    match (p.alt, near) {
        (true, Some(i)) => {
            tab.edit("Remove Count", |doc| doc.extras.marks.counts.remove(i));
        }
        (false, _) if inside(tab, at) => {
            tab.edit("Count", |doc| doc.extras.marks.counts.push(at));
        }
        _ => return,
    }
    let total = app.tab().map_or(0, |t| t.doc.extras.marks.counts.len());
    app.status = format!("Count: {total}");
}
