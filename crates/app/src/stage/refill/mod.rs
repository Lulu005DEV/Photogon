//! Content-Aware Fill: the picture with the area that is copied from in
//! green, a preview beside it, and the settings.

mod picture;
mod side;
mod steps;
mod work;

use egui::{CentralPanel, Frame, Panel, TextureHandle, Ui};
use photogon_ai::Model;
use photogon_core::paint::{FillTo, Refill, Refilled};
use photogon_core::{Document, IRect, LayerId, Plane};
use steps::Moment;

use super::{Easel, Next, Stage, foot};
use crate::app::PhotogonApp;
use crate::canvas::on_screen::Colors;
use crate::canvas::view::View;
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kit {
    Sample,
    Lasso,
    Hand,
    Zoom,
}

/// Where pieces may come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Area {
    /// About as much round the selection as it is large.
    #[default]
    Auto,
    Rectangular,
    /// Only what is painted.
    Custom,
}

pub struct Work {
    tab: u64,
    layer: LayerId,
    canvas: IRect,
    was: View,
    doc: Document,
    colors: Colors,
    pub easel: Easel,
    pub right: Easel,
    /// What is filled, and what pieces may come from.
    pub hole: Plane<u8>,
    pub sample: Plane<u8>,
    pub area: Area,
    pub how: Refill,
    /// A trained model fills, instead of pieces of the photo. `None` when
    /// there is no model.
    pub by_model: Option<bool>,
    pub to: FillTo,
    pub kit: Kit,
    /// The brush in canvas pixels; it takes away instead of adding.
    pub size: f32,
    pub taking: bool,
    /// Shows the sampling area, or what is left out, this strong.
    pub overlay: bool,
    pub excluded: bool,
    pub strength: f32,
    pub result: Option<Refilled>,
    /// It has to be worked out again; it is being worked out.
    stale: bool,
    running: bool,
    note: &'static str,
    past: Vec<Moment>,
    ahead: Vec<Moment>,
    lasso: Vec<egui::Pos2>,
    /// The edge of what is filled.
    edge: Vec<[egui::Pos2; 2]>,
    last: Option<egui::Pos2>,
    veil: Option<TextureHandle>,
    redraw: bool,
    base: Option<TextureHandle>,
    patch: Option<TextureHandle>,
}

pub fn begin(app: &mut PhotogonApp) {
    app.end_sessions();
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.finish_gesture();
    let (doc, was, id) = (tab.doc.clone(), tab.view, tab.id);
    let colors = tab.colors();
    let (Some(layer), Some(hole)) = (doc.active, doc.selection.clone()) else {
        app.notice("Select what is to be filled first.");
        return;
    };
    let canvas = doc.canvas();
    if hole.content_bounds().is_empty() {
        return;
    }
    let mut work = Work {
        tab: id,
        layer,
        canvas,
        was,
        colors,
        easel: Easel::default(),
        right: Easel::default(),
        sample: Plane::new(0),
        area: Area::Auto,
        how: Refill::default(),
        by_model: None,
        to: FillTo::NewLayer,
        kit: Kit::Sample,
        size: (canvas.w.max(canvas.h) as f32 / 16.0).max(10.0).round(),
        taking: true,
        overlay: true,
        excluded: false,
        strength: 50.0,
        result: None,
        stale: true,
        running: false,
        note: "",
        past: Vec::new(),
        ahead: Vec::new(),
        lasso: Vec::new(),
        edge: Vec::new(),
        last: None,
        veil: None,
        redraw: true,
        base: None,
        patch: None,
        hole,
        doc,
    };
    let by_model = app.tools.options.touch.fill_by_model;
    work.by_model = app.model(Model::Fill).map(|_| by_model);
    work.reset_area();
    app.tools.reset();
    app.begin_preview();
    if let Some(tab) = app.tab_mut() {
        // The marching ants are in the way here; the hole has an outline.
        tab.doc.selection = None;
    }
    app.stage = Some(Stage::Refill(Box::new(work)));
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, w: &mut Work) -> Next {
    let ctx = ui.ctx().clone();
    let mut asked = foot::keys(&ctx, &mut w.easel, app.dialog.is_none());
    for (key, held) in std::mem::take(&mut asked.keys) {
        w.key(key, held);
    }
    let steps = (!w.past.is_empty(), !w.ahead.is_empty());
    let hint = if w.note.is_empty() && w.by_model == Some(true) {
        "The model fills by what it sees around the hole."
    } else if w.note.is_empty() {
        "Paint where pieces may not come from. Alt changes over for one stroke."
    } else {
        w.note
    };
    foot::show(
        ui,
        &mut w.easel,
        "Content-Aware Fill",
        hint,
        steps,
        &mut asked,
    );
    Panel::left("refill-tools")
        .exact_size(44.0)
        .resizable(false)
        .show(ui, |ui| side::tools(ui, w));
    let mut apply = false;
    Panel::right("refill-side")
        .exact_size(270.0)
        .resizable(false)
        .show(ui, |ui| apply = side::controls(ui, w));
    let half = ui.available_width() * 0.45;
    Panel::right("refill-preview")
        .default_size(half)
        .show(ui, |ui| picture::preview(app, ui, w));
    CentralPanel::default()
        .frame(Frame::NONE.fill(theme::surround()))
        .show(ui, |ui| picture::source(app, ui, w));
    if asked.undo || asked.redo {
        w.step(asked.undo);
    }
    work::pump(app, &ctx, w);
    if let Some(tab) = app.tab_mut().filter(|t| t.id == w.tab) {
        tab.view = View {
            fit_pending: false,
            ..w.easel.view
        };
    }
    if apply {
        work::apply(app, w);
    }
    match asked.answer {
        Some(yes) => {
            work::finish(app, &ctx, w, yes);
            Next::Close
        }
        None => Next::Keep,
    }
}
