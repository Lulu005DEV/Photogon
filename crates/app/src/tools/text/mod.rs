//! The Type tools: typing straight onto the canvas with a caret, a
//! selection and paragraph boxes.

mod auto_name;
pub mod format;
mod format_lines;
mod frame;
mod hit;
mod keys;
mod on_path;
mod quotes;
mod session;
pub mod shortcuts;
mod start;
mod undo;
mod view;

pub use hit::{text_at, to_canvas};
pub use keys::insert as insert_text;
pub use on_path::over_path;
use session::refresh_layout;
pub use session::{cancel_text, editor, finish_text, spec_of, update_text};
use start::begin;
pub use start::{edit_text_layer, insert_placeholder};
pub use view::draw;

use std::ops::Range;

use photogon_core::doc::{CharStyle, TextSpec};
use photogon_core::text::Layout;
use photogon_core::{Layer, LayerId, LayerKind};

use super::{Phase, Pointer};
use crate::app::PhotogonApp;

/// Where the top of a line is above its baseline, as a fraction of the size.
const ASCENT: f32 = 0.85;
/// A drag shorter than this (in screen-independent pixels) is a click.
const DRAG: f32 = 4.0;

#[derive(Clone)]
enum Drag {
    Select,
    /// Resizing or turning the paragraph box.
    Frame(Box<frame::Reshape>),
    /// Making a paragraph box from this corner.
    Box((f32, f32)),
}

pub struct TextSession {
    pub layer: LayerId,
    tab: u64,
    /// The caret, and the other end of the selection, in characters.
    pub caret: usize,
    pub anchor: usize,
    /// Settings the next typed characters take (a toggle with no selection).
    pub pending: CharStyle,
    goal: Option<f32>,
    drag: Option<Drag>,
    /// Type Mask: the text becomes a selection when it is finished.
    pub mask: bool,
    layout: Option<(TextSpec, Layout)>,
    /// What Ctrl+Z takes back while typing.
    steps: undo::Steps,
}

impl TextSession {
    fn new(layer: LayerId, tab: u64, caret: usize, mask: bool) -> Self {
        Self {
            layer,
            tab,
            caret,
            anchor: caret,
            pending: CharStyle::default(),
            goal: None,
            drag: None,
            mask,
            layout: None,
            steps: undo::Steps::default(),
        }
    }

    pub fn selection(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    pub fn layout(&self) -> Option<&Layout> {
        self.layout.as_ref().map(|(_, l)| l)
    }

    fn put(&mut self, caret: usize, extend: bool) {
        self.caret = caret;
        if !extend {
            self.anchor = caret;
            self.pending = CharStyle::default();
        }
    }
}

/// The text layer being edited and its description.
fn editing(app: &PhotogonApp) -> Option<(LayerId, &Layer, &TextSpec)> {
    let id = app.tools.text.as_ref()?.layer;
    let layer = app.tab()?.doc.layer(id)?;
    match &layer.props.kind {
        LayerKind::Text(spec) => Some((id, layer, spec)),
        _ => None,
    }
}

pub fn pointer(app: &mut PhotogonApp, p: Pointer) {
    match p.phase {
        Phase::Press => press(app, p),
        _ => drag(app, p),
    }
}

/// The character boundary under a canvas point of the text being edited.
fn index_under(app: &mut PhotogonApp, x: f32, y: f32) -> Option<usize> {
    refresh_layout(app);
    let (_, layer, spec) = editing(app)?;
    let layout = app.tools.text.as_ref()?.layout()?;
    let (lx, ly) = hit::to_place(layer, spec, layout, x, y);
    Some(layout.index_at(lx, ly))
}

fn inside_editor(app: &PhotogonApp, x: f32, y: f32) -> bool {
    let Some((_, layer, spec)) = editing(app) else {
        return false;
    };
    let Some(layout) = app.tools.text.as_ref().and_then(TextSession::layout) else {
        return false;
    };
    let (lx, ly) = hit::to_place(layer, spec, layout, x, y);
    let a = layout.frame(spec);
    let reach = 6.0 / spec.transform[0].hypot(spec.transform[1]).max(0.01) as f32;
    (a.x0 - reach..=a.x1 + reach).contains(&lx) && (a.y0 - reach..=a.y1 + reach).contains(&ly)
}

fn press(app: &mut PhotogonApp, p: Pointer) {
    refresh_layout(app);
    if let Some(held) = frame::hold(app, egui::pos2(p.x, p.y)) {
        if let Some(s) = app.tools.text.as_mut() {
            s.drag = Some(Drag::Frame(Box::new(held)));
        }
        return;
    }
    if inside_editor(app, p.x, p.y) {
        let Some(index) = index_under(app, p.x, p.y) else {
            return;
        };
        let word = editing(app).map(|(_, _, s)| s.word_at(index));
        let Some(session) = app.tools.text.as_mut() else {
            return;
        };
        session.put(index, p.shift);
        if let (true, Some(w)) = (p.double, word) {
            (session.anchor, session.caret) = (w.start, w.end);
        }
        session.goal = None;
        session.drag = Some(Drag::Select);
        return;
    }
    // A click outside only finishes the text; the next one starts new text.
    if app.tools.text.is_some() {
        finish_text(app);
        return;
    }
    begin(app, p);
}

fn drag(app: &mut PhotogonApp, p: Pointer) {
    let Some(mode) = app.tools.text.as_ref().and_then(|s| s.drag.clone()) else {
        return;
    };
    match mode {
        Drag::Select => {
            if let Some(index) = index_under(app, p.x, p.y)
                && let Some(s) = app.tools.text.as_mut()
            {
                s.caret = index;
                s.goal = None;
            }
        }
        Drag::Frame(held) => {
            if let Some(id) = app.tools.text.as_ref().map(|s| s.layer) {
                frame::drag(app, id, &held, egui::pos2(p.x, p.y), p.shift);
            }
        }
        Drag::Box(from) => {
            let (dx, dy) = ((p.x - from.0).abs(), (p.y - from.1).abs());
            if dx.max(dy) >= DRAG
                && let Some((id, layer, spec)) = editing(app)
            {
                let (ox, oy) = layer.props.offset;
                let size = f64::from(spec.size);
                let left = f64::from(p.x.min(from.0)) - f64::from(ox);
                let top = f64::from(p.y.min(from.1)) - f64::from(oy);
                let width = f64::from(dx.max(20.0));
                update_text(app, id, |s| {
                    s.box_width = Some(width as f32);
                    let rise = s.size * ASCENT;
                    // Always room for one line.
                    s.box_span = Some([-rise, dy.max(s.size * 1.1) - rise]);
                    s.transform[4] = left;
                    s.transform[5] = top + size * f64::from(ASCENT);
                });
            }
        }
    }
    if p.phase != Phase::Release {
        return;
    }
    let held = app.tools.text.as_mut().and_then(|s| s.drag.take());
    if let Some(Drag::Box(_)) = held {
        start::fill_new(app);
        // Neither the box nor its first words are steps of their own.
        if let Some(s) = app.tools.text.as_mut() {
            s.steps = undo::Steps::default();
        }
    }
}
