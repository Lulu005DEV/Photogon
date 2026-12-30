//! Which path the path tools work on: the one picked in the Paths panel, the
//! vector mask that was clicked in the Layers panel, or the outline of the
//! active shape layer.

use std::ops::{Deref, DerefMut};

use photogon_core::doc::PenPath;
use photogon_core::vector::{path_of_shape, path_ops};
use photogon_core::{Document, LayerId, LayerKind};

use super::pen::PenState;
pub use super::pen::Spot;
use super::text_line_path::{active_outline, set_text_line, text_line};
use crate::session::Tab;

/// The name a path has until it is saved.
pub const WORK: &str = "Work Path";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Saved(usize),
    Vector(LayerId),
    /// The outline of a shape layer.
    Shape(LayerId),
}

impl Place {
    pub fn read(self, doc: &Document) -> Option<PenPath> {
        match self {
            Self::Saved(i) => doc.paths.get(i).cloned(),
            Self::Vector(id) => doc.layer(id)?.vector_mask_path(),
            Self::Shape(id) => {
                let layer = doc.layer(id)?;
                let spec = match &layer.props.kind {
                    LayerKind::Shape(spec) => spec,
                    LayerKind::Text(spec) => return text_line(layer, spec),
                    _ => return None,
                };
                let name = format!("{} Shape Path", layer.props.name);
                Some(path_of_shape(spec, layer.props.offset, &name))
            }
        }
    }

    /// The path to change, in canvas coordinates. What was changed goes back
    /// into the document when the result is dropped.
    pub fn open(self, doc: &mut Document) -> Option<PathEdit<'_>> {
        let path = self.read(doc)?;
        Some(PathEdit {
            place: self,
            doc,
            path,
            touched: false,
        })
    }
}

pub struct PathEdit<'a> {
    place: Place,
    doc: &'a mut Document,
    path: PenPath,
    touched: bool,
}

impl Deref for PathEdit<'_> {
    type Target = PenPath;

    fn deref(&self) -> &PenPath {
        &self.path
    }
}

impl DerefMut for PathEdit<'_> {
    fn deref_mut(&mut self) -> &mut PenPath {
        self.touched = true;
        &mut self.path
    }
}

impl Drop for PathEdit<'_> {
    fn drop(&mut self) {
        if !self.touched {
            return;
        }
        let path = std::mem::take(&mut self.path);
        match self.place {
            Place::Saved(i) => {
                if let Some(saved) = self.doc.paths.get_mut(i) {
                    *saved = path;
                }
            }
            Place::Vector(id) => {
                if let Some(layer) = self.doc.layer_mut(id) {
                    layer.set_vector_mask_path(path);
                }
            }
            Place::Shape(id) => {
                if !set_text_line(self.doc, id, &path) {
                    path_ops::set_shape_path(self.doc, id, path);
                }
            }
        }
    }
}

/// The active layer, if it is a shape whose outline can be changed.
pub fn active_shape(tab: &Tab) -> Option<LayerId> {
    let layer = tab.doc.active_layer()?;
    let open = matches!(layer.props.kind, LayerKind::Shape(_)) && !layer.props.locks.pixels;
    open.then_some(layer.id)
}

/// Once a frame: a shape layer that is picked again shows its outline again.
pub fn sync(app: &mut crate::app::PhotogonApp) {
    let active = app.tab().and_then(|t| t.doc.active);
    let pen = &mut app.tools.pen;
    if pen.off_shape.is_some() && pen.off_shape != active {
        pen.off_shape = None;
    }
}

impl PenState {
    /// The shape layer whose outline is chosen, which it is as soon as the
    /// layer is, until another path is picked.
    pub fn shape_target(&self, tab: &Tab) -> Option<LayerId> {
        active_outline(tab).filter(|&id| self.off_shape != Some(id))
    }

    pub fn place(&self, tab: &Tab) -> Place {
        let last = tab.doc.paths.len().saturating_sub(1);
        if let Some(id) = tab.vector_target() {
            return Place::Vector(id);
        }
        match self.shape_target(tab) {
            Some(id) => Place::Shape(id),
            None => Place::Saved(self.path.min(last)),
        }
    }

    /// No path is chosen in the Paths panel.
    fn idle(&self, tab: &Tab) -> bool {
        self.unchosen && matches!(self.place(tab), Place::Saved(_))
    }

    /// The path being worked on.
    pub fn current(&self, tab: &Tab) -> Option<PenPath> {
        if self.idle(tab) {
            return None;
        }
        self.place(tab).read(&tab.doc)
    }

    pub fn open<'a>(&self, tab: &'a mut Tab) -> Option<PathEdit<'a>> {
        if self.idle(tab) {
            return None;
        }
        self.place(tab).open(&mut tab.doc)
    }

    /// Drawing starts beside the active shape, not on its outline.
    pub fn leave_shape(&mut self, tab: &Tab) {
        if tab.vector_target().is_none()
            && let Some(id) = self.shape_target(tab)
        {
            self.off_shape = Some(id);
            self.finish();
            self.unchosen = true;
        }
    }

    /// The same, with the Work Path made ready if no path is chosen. What an
    /// earlier Work Path held is replaced.
    pub fn open_or_new<'a>(&mut self, tab: &'a mut Tab) -> Option<PathEdit<'a>> {
        let saved = matches!(self.place(tab), Place::Saved(_));
        if saved && (self.unchosen || tab.doc.paths.is_empty()) {
            let fresh = PenPath {
                name: WORK.into(),
                work: true,
                ..PenPath::default()
            };
            match tab.doc.paths.iter().position(|p| p.work) {
                Some(i) => {
                    tab.doc.paths[i] = fresh;
                    self.path = i;
                }
                None => {
                    tab.doc.paths.push(fresh);
                    self.path = tab.doc.paths.len() - 1;
                }
            }
            self.unchosen = false;
        }
        self.shown_in = Some(tab.id);
        self.open(tab)
    }

    /// Picks a saved path, as a click in the Paths panel does.
    pub fn choose(&mut self, tab: &mut Tab, index: usize) {
        self.path = index;
        self.unchosen = false;
        self.shown_in = Some(tab.id);
        self.off_shape = active_outline(tab);
        tab.vector_of = None;
        self.finish();
    }

    /// The picked path, which is seen with every tool.
    pub fn shown(&self, tab: &Tab) -> Option<PenPath> {
        let here = self.shown_in == Some(tab.id) && !self.unchosen;
        let saved = here.then_some(Place::Saved(self.path));
        saved?.read(&tab.doc).filter(|p| !p.is_empty())
    }

    /// Picks no path at all.
    pub fn choose_none(&mut self, tab: &mut Tab) {
        self.unchosen = true;
        self.off_shape = active_outline(tab);
        tab.vector_of = None;
        self.finish();
    }
}
