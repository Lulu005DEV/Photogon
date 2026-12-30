//! What the buttons at the bottom do.

use std::path::Path;
use std::sync::Arc;

use egui::Context;
use photogon_core::develop::{self, Develop, Plan, Repaired, Source};
use photogon_core::doc::{ChannelKind, SmartWork};
use photogon_core::io::raw;
use photogon_core::{Document, IRect, Plane};

use super::Answer;
use super::session::{Goal, Session};
use crate::app::PhotogonApp;

pub(super) fn finish(app: &mut PhotogonApp, ctx: &Context, answer: Answer) {
    let Some(mut s) = app.develop.take() else {
        return;
    };
    s.photo_mut().settle();
    match (answer, &s.goal) {
        (Answer::Cancel, _) => {}
        (Answer::Apply, Goal::Layer { tab, layer, edits }) => {
            let now = s.photo().now.clone();
            apply(app, ctx, (*tab, *layer, *edits), now);
        }
        (Answer::Done, _) => keep(app, &s),
        (Answer::Open { masks }, _) => {
            keep(app, &s);
            for i in s.taken() {
                open(app, ctx, &s, i, masks);
            }
        }
        _ => {}
    }
}

fn apply(
    app: &mut PhotogonApp,
    ctx: &Context,
    (tab, layer, edits): (u64, photogon_core::LayerId, Option<usize>),
    d: Develop,
) {
    if app.tab().is_none_or(|t| t.id != tab) {
        return;
    }
    if let Some(i) = edits {
        app.edit_job(ctx, "Camera Raw Filter", move |doc| {
            doc.edit_smart_filters(layer, |list| {
                if let Some(f) = list.get_mut(i) {
                    f.work = SmartWork::from(d);
                }
            })
        });
        return;
    }
    let work = SmartWork::from(d);
    app.record_work(&work);
    app.last_filter = Some(("Camera Raw Filter", work.clone()));
    app.edit_job(ctx, "Camera Raw Filter", move |doc| {
        doc.apply_work(layer, &work)
    });
}

/// Writes the settings beside the raw files whose settings are not the ones
/// they began with, or that have such a file already.
fn keep(app: &mut PhotogonApp, s: &Session) {
    let mut failed = Vec::new();
    for p in &s.photos {
        let Some(path) = &p.path else {
            continue;
        };
        let there = develop::path_beside(path).exists();
        if p.source.is_err() || !(p.touched() || there || !p.snapshots.is_empty()) {
            continue;
        }
        if let Err(e) = develop::save_beside(path, &p.now, &p.snapshots) {
            failed.push(format!("{}: {e}", p.name));
        }
    }
    app.warn("Could not write the settings beside the file", failed);
}

fn open(app: &mut PhotogonApp, ctx: &Context, s: &Session, i: usize, masks: bool) {
    let p = &s.photos[i];
    let Some(path) = p.path.clone().filter(|_| p.source.is_ok()) else {
        return;
    };
    let (source, d, name) = (s.source_of(i), p.now.clone(), p.name.clone());
    app.asked += 1;
    let order = app.asked;
    app.jobs.spawn(ctx, format!("Opening {name}"), move || {
        let made = document(source, &path, &d, masks);
        Box::new(move |app: &mut PhotogonApp| match made {
            Ok((doc, notes)) => {
                app.remember_file(&path);
                app.add_tab_in_order((doc, name, None), order);
                if let Some(tab) = app.tabs.iter_mut().find(|t| t.asked == Some(order)) {
                    tab.source = Some((path, Default::default()));
                }
                app.warn("Opened with some changes", notes);
            }
            Err(why) => app.warn("Could not open the file", vec![why]),
        })
    });
}

type Made = Result<(Document, Vec<String>), String>;

fn document(source: Option<Arc<Source>>, path: &Path, d: &Develop, masks: bool) -> Made {
    let mut notes = Vec::new();
    let source = match source {
        Some(s) => s,
        None => {
            let photo = raw::read(path, true).map_err(|e| e.to_string())?;
            notes = photo.notes;
            Arc::new(photo.source)
        }
    };
    let name = path.file_stem();
    let name = name.map_or_else(|| "Layer 1".into(), |s| s.to_string_lossy().into_owned());
    let mut doc = raw::document(&source, d, false, &name).map_err(|e| e.to_string())?;
    if masks && !d.masks.is_empty() {
        let plan = Plan::new(&source, d, &mut Repaired::default());
        let area = plan.area(1.0);
        for m in &d.masks {
            let mut plane = Plane::new(0);
            plane.write_rect(IRect::new(0, 0, area.w, area.h), &plan.veil(m, area, 1.0));
            doc.add_channel(Some(m.name.clone()), ChannelKind::Alpha, plane);
        }
    }
    Ok((doc, notes))
}
