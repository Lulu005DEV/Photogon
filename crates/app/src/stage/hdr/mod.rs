//! Merge to HDR Pro: several exposures of one scene as one picture that has
//! all of its light. The pictures along the bottom, the result in the middle.

mod side;
mod strip;
mod work;

use egui::{CentralPanel, Color32, Frame, Panel, Pos2, Rect, TextureHandle, Ui, pos2, vec2};
use photogon_core::filter::fx::{Fx, FxKind};
use photogon_core::stacking::{HdrMerge, Shot};
use photogon_core::{Depth, Document};

use super::{Easel, Next, foot};
use crate::app::PhotogonApp;
use crate::theme;
use crate::tools::Tool;

pub use work::load;

/// The merged picture, and a small copy of it as light (linear).
pub struct Merged {
    pub doc: Document,
    pub notes: Vec<String>,
    pub small: Vec<[f32; 4]>,
    pub size: (i32, i32),
}

pub struct Work {
    pub easel: Easel,
    pub shots: Vec<Shot>,
    /// Which of them are used.
    pub on: Vec<bool>,
    thumbs: Vec<TextureHandle>,
    pub how: HdrMerge,
    pub made: Option<Merged>,
    /// Another one has to be made; one is being made.
    pub stale: bool,
    pub running: bool,
    /// How many stops darker the preview is shown.
    pub white: f32,
    pub depth: Depth,
    /// How the light is squeezed into 16 or 8 bits.
    pub tone: Fx,
    /// Camera Raw opens afterwards.
    pub finish_raw: bool,
    look: Option<TextureHandle>,
    redraw: bool,
}

impl Work {
    fn new(shots: Vec<Shot>, align: bool) -> Self {
        Self {
            easel: Easel::default(),
            on: vec![true; shots.len()],
            shots,
            thumbs: Vec::new(),
            how: HdrMerge {
                align,
                ..HdrMerge::default()
            },
            made: None,
            stale: true,
            running: false,
            white: 0.0,
            depth: Depth::Float,
            tone: Fx::new(FxKind::HdrToning),
            finish_raw: false,
            look: None,
            redraw: true,
        }
    }

    pub fn used(&self) -> usize {
        self.on.iter().filter(|o| **o).count()
    }
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, w: &mut Work) -> Next {
    let ctx = ui.ctx().clone();
    let mut asked = foot::keys(&ctx, &mut w.easel, app.dialog.is_none());
    let hint = match &w.made {
        _ if w.used() < 2 => "Two pictures are needed at least.",
        _ if w.running || w.stale => "Merging…",
        Some(m) => m.notes.first().map_or("", String::as_str),
        None => "These pictures could not be merged.",
    };
    let hint = hint.to_owned();
    foot::show(
        ui,
        &mut w.easel,
        "Merge to HDR Pro",
        &hint,
        (false, false),
        &mut asked,
    );
    Panel::bottom("hdr-strip")
        .exact_size(118.0)
        .resizable(false)
        .show(ui, |ui| strip::show(ui, w));
    Panel::right("hdr-side")
        .exact_size(270.0)
        .resizable(false)
        .show(ui, |ui| side::controls(ui, w));
    CentralPanel::default()
        .frame(Frame::NONE.fill(theme::surround()))
        .show(ui, |ui| middle(app, ui, w));
    work::pump(app, &ctx, w);
    match asked.answer {
        Some(true) if w.made.is_none() || w.stale || w.running => Next::Keep,
        Some(true) => {
            work::finish(app, &ctx, w);
            Next::Close
        }
        Some(false) => Next::Close,
        None => Next::Keep,
    }
}

fn middle(app: &PhotogonApp, ui: &mut Ui, w: &mut Work) {
    if w.redraw
        && let Some(made) = &w.made
    {
        let image = work::look(made, w);
        work::put(ui, &mut w.look, "hdr-look", image);
        w.redraw = false;
    }
    let size = w.made.as_ref().map_or((100.0, 100.0), |m| {
        (m.doc.width as f32, m.doc.height as f32)
    });
    let prefs = &app.settings.view;
    let shown = w.easel.show(ui, prefs, size, Tool::Hand, "HDR preview");
    if let (Some(_), Some(t)) = (&w.made, &w.look) {
        let whole = shown.on_screen(Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1)));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        shown.painter.image(t.id(), whole, uv, Color32::WHITE);
    }
    if w.running || w.stale {
        super::busy(&shown.painter);
    }
}
