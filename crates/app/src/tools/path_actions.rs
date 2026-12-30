//! What the Paths panel and the path tools' options bar do with a path.

use photogon_core::doc::PenPath;
use photogon_core::select::{SelectOp, trace};
use photogon_core::vector::pen as ops;

use super::path_place::{Place, WORK};
pub use super::path_stroke::stroke;
use crate::app::PhotogonApp;

pub(super) const NEEDS_PIXELS: &str = "Filling and stroking need a visible pixel layer.";

/// What a path is stroked with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeWith {
    Pencil,
    Brush,
    Eraser,
    /// A plain line of even width.
    Line,
}

impl StrokeWith {
    pub const ALL: [Self; 4] = [Self::Pencil, Self::Brush, Self::Eraser, Self::Line];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pencil => "Pencil",
            Self::Brush => "Brush",
            Self::Eraser => "Eraser",
            Self::Line => "Even line",
        }
    }
}

/// The path being worked on, if it has anything to draw.
pub fn current(app: &PhotogonApp) -> Option<PenPath> {
    let path = app.tab().and_then(|t| app.tools.pen.current(t))?;
    (!path.is_empty()).then_some(path)
}

pub fn save(app: &mut PhotogonApp, index: usize, name: &str) {
    let name = name.trim().to_owned();
    if name.is_empty() {
        return;
    }
    if let Some(tab) = app.tab_mut() {
        tab.edit("Save Path", |doc| {
            if let Some(p) = doc.paths.get_mut(index) {
                (p.name, p.work) = (name, false);
            }
        });
    }
}

/// Makes one saved path the clipping path, or none.
pub fn set_clipping(app: &mut PhotogonApp, index: Option<usize>, flatness: f32) {
    if let Some(tab) = app.tab_mut() {
        tab.edit("Clipping Path", |doc| {
            for (i, path) in doc.paths.iter_mut().enumerate() {
                path.clipping = (Some(i) == index).then_some(flatness);
            }
        });
    }
}

/// The first "Path N" that is free.
pub fn next_name(app: &PhotogonApp) -> String {
    let taken = |n: &String| {
        app.tab()
            .is_some_and(|t| t.doc.paths.iter().any(|p| &p.name == n))
    };
    (1..)
        .map(|n| format!("Path {n}"))
        .find(|n| !taken(n))
        .unwrap_or_default()
}

pub fn select(app: &mut PhotogonApp, path: &PenPath, op: SelectOp, feather: f32, smooth: bool) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    tab.edit("Path to Selection", |doc| {
        ops::to_selection_with(doc, path, op, feather, smooth)
    });
}

/// Make Work Path: the outline of the selection.
pub fn from_selection(app: &mut PhotogonApp, tolerance: f32) {
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let Some(selection) = &tab.doc.selection else {
        app.status = "Make a selection first.".into();
        return;
    };
    let mut path = trace::to_path(selection, WORK, f64::from(tolerance));
    path.work = true;
    let mut index = 0;
    tab.edit("Selection to Path", |doc| {
        photogon_core::select::deselect(doc);
        match doc.paths.iter().position(|p| p.work) {
            Some(i) => {
                doc.paths[i] = path;
                index = i;
            }
            None => {
                doc.paths.push(path);
                index = doc.paths.len() - 1;
            }
        }
    });
    pen.choose(tab, index);
}

/// Fills the path with the foreground color on the active layer.
pub fn fill(app: &mut PhotogonApp) {
    let (Some(path), color) = (current(app), app.foreground) else {
        return;
    };
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let done = tab.edit("Fill Path", |doc| {
        doc.active
            .is_some_and(|id| ops::fill(doc, id, &path, color, 1.0))
    });
    if !done {
        app.status = NEEDS_PIXELS.into();
    }
}

/// Gives the active layer a vector mask of the path.
pub fn mask(app: &mut PhotogonApp, path: &PenPath) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let done = tab.edit("Add Vector Mask", |doc| {
        doc.active
            .is_some_and(|id| doc.add_vector_mask(id, false, Some(path)))
    });
    if !done {
        app.status = "This layer has a vector mask already.".into();
    }
}

/// Adds an empty path and chooses it.
pub fn add(app: &mut PhotogonApp) {
    let name = next_name(app);
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.edit("New Path", |doc| {
        doc.paths.push(PenPath {
            name,
            ..PenPath::default()
        });
    });
    pen.choose(tab, tab.doc.paths.len() - 1);
}

pub fn duplicate(app: &mut PhotogonApp) {
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let Some(mut copy) = pen.current(tab) else {
        return;
    };
    copy.name = format!("{} copy", copy.name);
    copy.work = false;
    tab.edit("Duplicate Path", |doc| doc.paths.push(copy));
    pen.choose(tab, tab.doc.paths.len() - 1);
}

/// Deletes the chosen path. The outline of a shape layer goes with its layer.
pub fn delete(app: &mut PhotogonApp) {
    let pen = &mut app.tools.pen;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if pen.unchosen && matches!(pen.place(tab), Place::Saved(_)) {
        return;
    }
    match pen.place(tab) {
        Place::Vector(id) => tab.edit("Delete Vector Mask", |doc| {
            if let Some(l) = doc.layer_mut(id) {
                l.props.vector_mask = None;
            }
        }),
        Place::Shape(id) => {
            tab.edit("Delete Layer", |doc| doc.remove(id));
        }
        Place::Saved(index) => {
            tab.edit("Delete Path", |doc| {
                if index < doc.paths.len() {
                    doc.paths.remove(index);
                }
            });
            pen.path = index.saturating_sub(1);
            pen.unchosen = true;
        }
    }
    pen.finish();
}
