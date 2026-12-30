//! Drawing the picture away from the window's own thread, one run at a time;
//! what was asked for last is what counts.

use std::sync::Arc;

use egui::{Context, pos2};
use photogon_core::IRect;
use photogon_core::develop::scopes::{self, Levels};
use photogon_core::develop::{Plan, Repaired, Source};

use super::canvas::panes;
pub use super::draw::Want;
pub(super) use super::draw::thumbnail;
use super::draw::{Drawn, draw, keep};
use super::session::{Kit, Session};
use crate::app::PhotogonApp;
use crate::canvas::on_screen::Colors;

/// The longer side of the picture that lies under a closer look.
const UNDER: f32 = 900.0;

struct Side {
    plan: Arc<Plan>,
    near: Drawn,
    whole: Option<Drawn>,
}

/// What the window needs now, from its view.
fn wanted(s: &Session, area: egui::Rect) -> Option<Want> {
    s.photo().ready()?;
    let (w, h) = s.size();
    let list = panes(area, s.compare, s.before);
    // All panes look at the same part of the picture.
    let mut seen = egui::Rect::NOTHING;
    for pane in &list {
        let view = crate::canvas::view::View {
            area: pane.view,
            ..s.view
        };
        for c in [
            pane.clip.left_top(),
            pane.clip.right_top(),
            pane.clip.left_bottom(),
            pane.clip.right_bottom(),
        ] {
            seen.extend_with(view.to_doc(c));
        }
    }
    let seen = seen.intersect(egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(w, h)));
    let scale = (s.view.zoom.min(1.0) * 200.0).ceil() / 200.0;
    let side = |v: f32| ((v * scale).round() as i32).max(1);
    let all = IRect::new(0, 0, side(w), side(h));
    let (x, y) = (
        (seen.min.x * scale).floor() as i32,
        (seen.min.y * scale).floor() as i32,
    );
    let rect = IRect::new(
        x,
        y,
        (seen.max.x * scale).ceil() as i32 - x,
        (seen.max.y * scale).ceil() as i32 - y,
    )
    .intersect(all);
    if rect.is_empty() {
        return None;
    }
    let after = list.iter().any(|p| !p.before).then(|| s.drawn(false));
    let before = list.iter().any(|p| p.before).then(|| s.drawn(true));
    let veil = (s.kit == Kit::Mask && s.mask.overlay && s.mask.shows())
        .then(|| s.photo().now.masks.get(s.mask.at?).cloned())
        .flatten();
    Some(Want {
        photo: s.at,
        looks: [after, before],
        scale,
        rect,
        clips: s.clips,
        veil,
    })
}

type Plans = [Option<Arc<Plan>>; 2];
type Answer = ([Option<Side>; 2], Repaired, Option<(Levels, Vec<u32>)>);

/// Works it all out. `quick` draws it smaller; `under` also draws the whole.
fn work(
    (source, colors): (&Arc<Source>, &Colors),
    want: &Want,
    old: &Plans,
    mut kept: Repaired,
    (quick, under): (bool, [bool; 2]),
) -> Answer {
    let mut scope = None;
    let sides = [0, 1].map(|i| {
        let d = want.looks[i].as_ref()?;
        let plan = match &old[i] {
            Some(p) if p.settings == *d => p.clone(),
            _ => Arc::new(Plan::new(source, d, &mut kept)),
        };
        if i == 0 || want.looks[0].is_none() {
            scope = Some((scopes::levels(&plan.small), scopes::vectors(&plan.small)));
        }
        let by = if quick { 0.5 } else { 1.0 };
        let r = want.rect;
        let half = |v: i32| (v as f32 * by) as i32;
        let part = IRect::new(half(r.x), half(r.y), half(r.w) + 1, half(r.h) + 1);
        let rect = if quick { part } else { r }.intersect(plan.area(want.scale * by));
        let near = draw((&plan, colors), rect, want.scale * by, want, i == 0);
        let whole = under[i].then(|| {
            let (w, h) = plan.size();
            let scale = (UNDER / w.max(h) as f32).min(1.0);
            draw((&plan, colors), plan.area(scale), scale, want, i == 0)
        });
        Some(Side { plan, near, whole })
    });
    (sides, kept, scope)
}

/// Asks for a new picture when something changed.
pub(super) fn pump(app: &mut PhotogonApp, ctx: &Context, area: egui::Rect) {
    let Some(s) = app.develop.as_mut().filter(|s| !s.running) else {
        return;
    };
    let Some(want) = wanted(s, area) else {
        return;
    };
    // While something is dragged a smaller picture comes sooner. The rest
    // follows once the button is up.
    let held = ctx.input(|i| i.pointer.any_down()) && !s.view_only(&want);
    if s.asked.as_ref() == Some(&want) && (!s.rough || held) {
        return;
    }
    let Some(source) = s.photo().ready().cloned() else {
        return;
    };
    let part =
        want.rect != IRect::new(0, 0, side_of(s.size().0, &want), side_of(s.size().1, &want));
    let under = [0, 1].map(|i| {
        let old = s.shots[i].whole.as_ref().map(|p| &p.of);
        part && !held && old != want.looks[i].as_ref()
    });
    (s.running, s.rough) = (true, held);
    s.asked = Some(want.clone());
    let old: Plans = [s.shots[0].plan.clone(), s.shots[1].plan.clone()];
    let kept = s.photo().kept.clone();
    let (again, colors) = (ctx.clone(), s.colors.clone());
    app.jobs.spawn(ctx, "Camera Raw", move || {
        let made = work((&source, &colors), &want, &old, kept, (held, under));
        Box::new(move |app: &mut PhotogonApp| {
            if let Some(s) = app.develop.as_mut() {
                s.running = false;
                if s.at == want.photo {
                    take(s, &again, &want, made);
                }
            }
        })
    });
}

fn side_of(v: f32, want: &Want) -> i32 {
    ((v * want.scale).round() as i32).max(1)
}

impl Session {
    /// Only the view changed since the last picture was asked for.
    fn view_only(&self, want: &Want) -> bool {
        self.asked
            .as_ref()
            .is_some_and(|a| (a.photo, &a.looks, &a.veil) == (want.photo, &want.looks, &want.veil))
    }
}

fn take(s: &mut Session, ctx: &Context, want: &Want, (sides, kept, scope): Answer) {
    s.photo_mut().kept = kept;
    if let Some((levels, vectors)) = scope {
        s.scopes.put(ctx, levels, &vectors);
    }
    for (i, side) in sides.into_iter().enumerate() {
        let (Some(side), Some(of)) = (side, &want.looks[i]) else {
            continue;
        };
        let shot = &mut s.shots[i];
        shot.plan = Some(side.plan);
        let near = keep(ctx, shot.near.take(), side.near, of);
        shot.near = Some(near);
        if let Some(whole) = side.whole {
            shot.whole = Some(keep(ctx, shot.whole.take(), whole, of));
        }
    }
    if s.photo().thumb.is_none()
        && let Some(plan) = &s.shots[0].plan
    {
        let thumb = thumbnail(ctx, &plan.small);
        s.photo_mut().thumb = Some(thumb);
    }
}
