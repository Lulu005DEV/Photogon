//! Following the settings of the window for an adjustment or filter with a
//! preview, and keeping or dropping the effect at the end.

use std::sync::Arc;

use egui::Context;
use photogon_core::filter::{self, Filter};
use photogon_core::{Document, IRect, LayerId, LayerKind};

use super::Outcome;
use super::effect::{Effect, EffectDialog};
use crate::app::PhotogonApp;

/// Keeps or drops the effect once that was chosen, and until then keeps the
/// preview up to date.
pub(super) fn finish(
    app: &mut PhotogonApp,
    ctx: &Context,
    d: &mut EffectDialog,
    choice: Option<bool>,
) -> Outcome {
    match choice {
        Some(true) => {
            let own = d.edits.is_none() && d.then.is_none();
            if let (Effect::Filter(f), true) = (&d.effect, own) {
                app.last_filter = Some((d.title, (*f).into()));
            }
            let title = d.then.map_or(d.title, |t| t.1);
            if own {
                app.record_effect(&d.effect, d.on_mask);
            }
            let run = d.work();
            // A number typed just now is not in the preview yet.
            if d.stale {
                app.commit_preview(ctx, title, run);
            } else {
                app.commit_result(ctx, title, run);
            }
            Outcome::Close
        }
        Some(false) => {
            app.cancel_preview();
            Outcome::Close
        }
        None => {
            keep_up(app, ctx, d);
            Outcome::Keep
        }
    }
}

/// Asks for a new preview when the settings changed: of what is in view
/// first, if that is much less than the picture, and of all of it once the
/// settings have been left alone for a moment.
fn keep_up(app: &mut PhotogonApp, ctx: &Context, d: &mut EffectDialog) {
    let now = ctx.input(|i| i.time);
    let work = d.work();
    let whole = Arc::new(move |doc: &mut Document| {
        work(doc);
    });
    if std::mem::take(&mut d.stale) {
        d.changed_at = now;
        let quick = match d.effect {
            Effect::Filter(f) if d.then.is_none() => quick_look(app, d).map(|q| (f, q)),
            _ => None,
        };
        d.partial = quick.is_some();
        match quick {
            Some((f, quick)) => {
                let run = move |doc: &mut Document| {
                    if let Some(id) = doc.active {
                        quick.run(doc, id, f);
                    }
                };
                app.update_preview(ctx, Arc::new(run));
            }
            None => app.update_preview_final(ctx, whole),
        }
        return;
    }
    if !d.partial {
        return;
    }
    let calm = now - d.changed_at > 0.5 && !ctx.input(|i| i.pointer.any_down());
    if calm && app.preview_rests() {
        d.partial = false;
        app.complete_preview(ctx, whole);
    } else {
        ctx.request_repaint_after(std::time::Duration::from_millis(150));
    }
}

/// What can be shown long before the whole picture is done.
#[derive(Clone, Copy)]
enum Quick {
    /// Only what is on screen, on the canvas and in the window's own preview.
    Seen(IRect),
    /// All of it as it is seen from afar, so many times smaller, but the
    /// window's own preview as it will be.
    Afar(i32, Option<IRect>),
}

impl Quick {
    fn run(self, doc: &mut Document, id: LayerId, f: Filter) {
        let (step, own) = match self {
            Self::Seen(only) => {
                filter::apply_within(doc, id, f, Some(only));
                return;
            }
            Self::Afar(step, own) => (step, own),
        };
        let exact = own.and_then(|own| {
            let mut doc = doc.clone();
            filter::apply_within(&mut doc, id, f, Some(own));
            Some((own, doc.layer(id)?.read_whole(own)))
        });
        if !filter::apply_reduced(doc, id, f, step) {
            filter::apply_to_layer(doc, id, f);
        }
        if let Some((own, pixels)) = exact
            && let Some(layer) = doc.layer_mut(id)
        {
            layer.write_whole(own, &pixels);
        }
    }
}

fn quick_look(app: &PhotogonApp, d: &EffectDialog) -> Option<Quick> {
    let base = &app.preview.as_ref()?.base;
    let raster = base
        .active_layer()
        .is_some_and(|l| matches!(l.props.kind, LayerKind::Raster));
    let canvas = base.canvas();
    if !raster || d.on_mask || canvas.area() <= 3_000_000 {
        return None;
    }
    let look = app.tab()?.view.look();
    let own = d.pane.seen().map(|r| r.intersect(canvas));
    let seen = look.seen.intersect(canvas);
    let all = own.map_or(seen, |own| seen.union(own));
    let much = |r: IRect| r.area() * 3 >= canvas.area() * 2;
    if look.level >= 1 && seen.area() > 3_000_000 {
        // The window's own preview may be fitted, and be all of it.
        let own = own.filter(|r| !r.is_empty() && r.area() < 1_500_000);
        return Some(Quick::Afar(1 << look.level, own));
    }
    (!much(all)).then_some(Quick::Seen(all))
}
