//! Liquify: strokes that bend the active layer, seen at once at any zoom. On
//! a smart object it is a smart filter that can be opened again.

mod backdrop;
mod picture;
mod side;
mod side_masks;
mod steps;
mod strokes;

use egui::{CentralPanel, Context, Frame, Panel, TextureHandle, Ui};
use photogon_core::doc::SmartWork;
use photogon_core::filter::liquify::{Hold, Mesh, Preview, Tool};
use photogon_core::{Document, LayerId, LayerKind};

use super::{Easel, Next, Stage, foot};
use crate::app::PhotogonApp;
use crate::canvas::on_screen::Colors;
use crate::theme;
pub use backdrop::{Backdrop, Behind};
pub use side::Kit;

/// The longest side of the picture as it is shown.
const SIDE: usize = 8192;

/// What the window shows of the picture.
pub struct Look {
    pub picture: bool,
    pub mesh: bool,
    /// 0 to 2: small, medium and large squares.
    pub cells: usize,
    pub mask: bool,
}

pub struct Work {
    tab: u64,
    layer: LayerId,
    /// The smart filter whose strokes these are.
    edits: Option<usize>,
    /// The document as it was, for the backdrop and the masks.
    doc: Document,
    colors: Colors,
    pub mesh: Mesh,
    past: Vec<Mesh>,
    ahead: Vec<Mesh>,
    pub kit: Kit,
    /// Canvas pixels, and percents.
    pub size: f32,
    pub density: f32,
    pub pressure: f32,
    pub rate: f32,
    pub pin: bool,
    /// A pen changes the pressure.
    pub pen: bool,
    pub look: Look,
    pub backdrop: Backdrop,
    pub easel: Easel,
    source: Option<TextureHandle>,
    last: Option<(f32, f32)>,
    /// Where the last stroke ended.
    ended: Option<(f32, f32)>,
    /// Buttons that open a file dialog.
    load: bool,
    save: bool,
    /// The amount in the Reconstruct box, while it is open.
    back: Option<(f32, Mesh)>,
}

/// Opens the window on the active layer, or on a smart filter's strokes.
pub fn begin(app: &mut PhotogonApp, ctx: &Context, edits: Option<usize>) {
    app.end_sessions();
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.finish_gesture();
    let (id, doc, colors) = (tab.id, tab.doc.clone(), tab.colors());
    let Some(layer) = doc.active else {
        return;
    };
    app.tools.reset();
    let most = ctx.input(|i| i.max_texture_side).min(SIDE);
    let ctx2 = ctx.clone();
    app.jobs.spawn(ctx, "Liquify", move || {
        let ready = prepare(id, (doc, colors), layer, edits, most);
        Box::new(move |app: &mut PhotogonApp| {
            if app.tab().is_none_or(|t| t.id != id) {
                return;
            }
            let Some((mut work, image)) = ready else {
                return app.notice("This layer is empty, so there is nothing to change.");
            };
            let options = egui::TextureOptions::LINEAR;
            work.source = Some(ctx2.load_texture("liquify", image, options));
            app.stage = Some(Stage::Liquify(Box::new(work)));
        })
    });
}

fn prepare(
    tab: u64,
    (doc, colors): (Document, Colors),
    layer: LayerId,
    edits: Option<usize>,
    most: usize,
) -> Option<(Work, egui::ColorImage)> {
    let canvas = doc.canvas();
    let mut shown = doc.clone();
    let mut mesh = Mesh::new(canvas.w, canvas.h);
    if let Some(i) = edits {
        let LayerKind::Smart(spec) = &doc.layer(layer)?.props.kind else {
            return None;
        };
        let SmartWork::Liquify(old) = &spec.filters.get(i)?.work else {
            return None;
        };
        mesh = old.liquify.clone();
        shown.edit_smart_filters(layer, |list| list.truncate(i));
    } else if let Some(s) = &doc.selection {
        // What is not selected holds still.
        let at = |x: f32, y: f32| f32::from(s.get(x as i32, y as i32)) / 255.0;
        mesh.freeze(Hold::Replace, |x, y| 1.0 - at(x, y));
    }
    if shown.layer(layer)?.pixel_bounds().is_empty() {
        return None;
    }
    let preview = Preview::new(&shown, layer, most)?;
    let image = picture::texture(&preview, &colors);
    let work = Work {
        tab,
        layer,
        edits,
        doc,
        colors,
        mesh,
        past: Vec::new(),
        ahead: Vec::new(),
        kit: Kit::Tool(Tool::ForwardWarp),
        size: (canvas.w.max(canvas.h) as f32 / 8.0).max(20.0).round(),
        density: 50.0,
        pressure: 100.0,
        rate: 80.0,
        pin: true,
        pen: true,
        look: Look {
            picture: true,
            mesh: false,
            cells: 1,
            mask: true,
        },
        backdrop: Backdrop::default(),
        easel: Easel::default(),
        source: None,
        last: None,
        ended: None,
        load: false,
        save: false,
        back: None,
    };
    Some((work, image))
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, w: &mut Work) -> Next {
    let ctx = ui.ctx().clone();
    let mut asked = foot::keys(&ctx, &mut w.easel, app.dialog.is_none());
    for (key, held) in std::mem::take(&mut asked.keys) {
        w.key(key, held);
    }
    let steps = (!w.past.is_empty(), !w.ahead.is_empty());
    let hint = "Alt changes over: Pucker to Bloat, Twirl and Push Left to the other way, \
                Freeze to Thaw. [ and ] change the size.";
    foot::show(ui, &mut w.easel, "Liquify", hint, steps, &mut asked);
    Panel::left("liquify-tools")
        .exact_size(44.0)
        .resizable(false)
        .show(ui, |ui| side::tools(ui, w));
    Panel::right("liquify-side")
        .exact_size(290.0)
        .resizable(false)
        .show(ui, |ui| side::controls(ui, w));
    CentralPanel::default()
        .frame(Frame::NONE.fill(theme::surround()))
        .show(ui, |ui| picture::show(app, ui, w));
    side::files(app, w);
    if asked.undo || asked.redo {
        w.step(asked.undo);
    }
    match asked.answer {
        Some(true) => {
            finish(app, &ctx, w);
            Next::Close
        }
        Some(false) => Next::Close,
        None => Next::Keep,
    }
}

fn finish(app: &mut PhotogonApp, ctx: &Context, w: &Work) {
    if app.tab().is_none_or(|t| t.id != w.tab) {
        return;
    }
    let (layer, work) = (w.layer, SmartWork::from(w.mesh.clone()));
    match w.edits {
        Some(i) => app.edit_job(ctx, "Liquify", move |doc| {
            doc.edit_smart_filters(layer, |list| {
                if let Some(f) = list.get_mut(i) {
                    f.work = work;
                }
            })
        }),
        None if w.mesh.is_identity() => {}
        None => {
            app.last_filter = Some(("Liquify", work.clone()));
            app.edit_job(ctx, "Liquify", move |doc| doc.apply_work(layer, &work));
        }
    }
}
