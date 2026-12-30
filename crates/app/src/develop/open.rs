//! Opening the window for a layer or for raw files, and reading those one
//! after the other.

use std::path::PathBuf;
use std::sync::Arc;

use egui::Context;
use photogon_core::develop::{self, Develop, Plan, Repaired, Source, layer_source};
use photogon_core::doc::SmartWork;
use photogon_core::io::raw;
use photogon_core::{LayerId, LayerKind};

use super::session::{Goal, Photo, Session};
use super::work::thumbnail;
use crate::app::PhotogonApp;

/// Opens the filter on the active layer, or the settings of a smart filter
/// that is there already.
pub fn begin_filter(app: &mut PhotogonApp, ctx: &Context, edits: Option<usize>) {
    app.end_sessions();
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.finish_gesture();
    let Some(layer) = tab.doc.active else {
        return;
    };
    let now = edits.and_then(|i| settings(tab, layer, i));
    if edits.is_some() && now.is_none() {
        return;
    }
    let goal = Goal::Layer {
        tab: tab.id,
        layer,
        edits,
    };
    let (name, colors) = (tab.name.clone(), tab.colors());
    let photo = Photo::new(name, None, Develop::default(), now.unwrap_or_default());
    let mut doc = tab.doc.clone();
    app.tools.reset();
    let mut session = Session::new(goal, vec![photo]);
    session.colors = colors;
    app.develop = Some(Box::new(session));
    app.jobs.spawn(ctx, "Camera Raw Filter", move || {
        // What the filters after this one do is not shown.
        if let Some(i) = edits {
            doc.edit_smart_filters(layer, |list| list.truncate(i));
        }
        let made = layer_source(&doc, layer);
        Box::new(move |app: &mut PhotogonApp| match made {
            Some((source, _)) => {
                if let Some(s) = app.develop.as_mut().filter(|s| !s.is_raw()) {
                    s.photo_mut().source = Ok(Some(Arc::new(source)));
                }
            }
            None => {
                app.develop = None;
                app.notice("This layer is empty, so there is nothing to change.");
            }
        })
    });
}

fn settings(tab: &crate::session::Tab, id: LayerId, i: usize) -> Option<Develop> {
    match &tab.doc.layer(id)?.props.kind {
        LayerKind::Smart(spec) => match &spec.filters.get(i)?.work {
            SmartWork::Develop(d) => Some(d.camera_raw.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// Opens raw files in the window. More of them join the ones it has.
pub fn begin_raws(app: &mut PhotogonApp, paths: Vec<PathBuf>) {
    let photos: Vec<Photo> = paths
        .into_iter()
        .map(|path| {
            let kept = develop::beside(&path);
            let start = Develop::raw();
            let now = kept.unwrap_or_else(|| start.clone());
            let name = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            let mut photo = Photo::new(name, Some(path.clone()), start, now);
            photo.snapshots = develop::snapshots_beside(&path);
            photo
        })
        .collect();
    if photos.is_empty() {
        return;
    }
    if let Some(s) = app.develop.as_mut().filter(|s| s.is_raw()) {
        s.photos.extend(photos);
        s.strip = true;
        return;
    }
    app.end_sessions();
    app.tools.reset();
    app.develop = Some(Box::new(Session::new(Goal::Raw, photos)));
}

/// How many read files are kept in memory besides the one in front.
const KEPT: usize = 2;

/// Reads the next file that is needed: the one in front first, then those
/// that have no small picture yet.
pub(super) fn pump(app: &mut PhotogonApp, ctx: &Context) {
    let Some(s) = app.develop.as_mut().filter(|s| s.is_raw() && !s.reading) else {
        return;
    };
    let waits = |p: &Photo| matches!(p.source, Ok(None));
    let next = if waits(s.photo()) {
        Some(s.at)
    } else {
        (0..s.photos.len()).find(|i| waits(&s.photos[*i]) && s.photos[*i].thumb.is_none())
    };
    let Some(i) = next else {
        return;
    };
    let Some(path) = s.photos[i].path.clone() else {
        return;
    };
    s.reading = true;
    let settings = s.photos[i].now.clone();
    let label = format!("Reading {}", s.photos[i].name);
    let again = ctx.clone();
    app.jobs.spawn(ctx, label, move || {
        let made = raw::read(&path, true).map(|photo| {
            let source = Arc::new(photo.source);
            let small = Plan::new(&source, &settings, &mut Repaired::default()).small;
            (source, photo.notes, small)
        });
        Box::new(move |app: &mut PhotogonApp| {
            let Some(s) = app.develop.as_mut().filter(|s| s.is_raw()) else {
                return;
            };
            s.reading = false;
            let Some(at) = s.photos.iter().position(|p| p.path.as_ref() == Some(&path)) else {
                return;
            };
            let p = &mut s.photos[at];
            match made {
                Ok((source, notes, small)) => {
                    p.source = Ok(Some(source));
                    p.notes = notes;
                    p.thumb = Some(thumbnail(&again, &small));
                }
                Err(e) => p.source = Err(e.to_string()),
            }
            s.forget(at);
        })
    });
}

impl Session {
    /// Lets go of files read before, so that memory does not fill up. They
    /// are read again when they come to the front.
    fn forget(&mut self, newest: usize) {
        let keep = [self.at, newest];
        let mut spare = KEPT;
        for i in (0..self.photos.len()).rev() {
            if keep.contains(&i) || self.photos[i].ready().is_none() {
                continue;
            }
            if spare > 1 {
                spare -= 1;
            } else {
                self.photos[i].source = Ok(None);
                self.photos[i].kept = Repaired::default();
            }
        }
    }

    pub(super) fn source_of(&self, i: usize) -> Option<Arc<Source>> {
        self.photos.get(i)?.ready().cloned()
    }
}
