//! Vanishing Point: planes on the picture, and painting, cloning and laying
//! pictures along them. The engine is `photogon_core::vanish`.

mod brushes;
mod draw;
mod draw_float;
mod floats;
mod folds;
mod lifted;
mod marquee;
mod result;
mod side;
mod steps;

use egui::{CentralPanel, Frame, Panel, Ui, pos2};
use photogon_core::vanish::{Picture, Planes, Sheet};
use photogon_core::{IRect, LayerId, Pixels};
use result::{finish, show_result};
use steps::Moment;

use super::{Easel, Next, Stage, foot};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::theme;
use crate::tools::Tool as Any;
pub use brushes::BrushKit;
pub use folds::Held;
pub use marquee::MarqueeKit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kit {
    Edit,
    Create,
    Marquee,
    Stamp,
    Brush,
    Transform,
    Eyedropper,
    Hand,
    Zoom,
}

pub struct Work {
    tab: u64,
    layer: LayerId,
    canvas: IRect,
    /// How the picture lay before the window opened.
    was: View,
    pub easel: Easel,
    pub planes: Vec<Planes>,
    /// The same ready for use, or nothing where the corners make no plane.
    pub sheets: Vec<Option<Sheet>>,
    /// The layer in canvas pixels.
    pixels: Pixels,
    /// What all layers show, to copy from when the layer is empty.
    all: Option<Pixels>,
    pub kit: Kit,
    /// The chosen plane: which sheet, and which plane of it.
    pub chosen: Option<(usize, usize)>,
    /// The corners of a plane on its way, in canvas pixels.
    pub corners: Vec<(f64, f64)>,
    pub held: Option<Held>,
    /// Squares along the longer side of a plane.
    pub squares: f32,
    /// Degrees, for the next plane that is folded off.
    pub angle: f64,
    pub marquee: MarqueeKit,
    pub brush: BrushKit,
    pub note: &'static str,
    past: Vec<Moment>,
    ahead: Vec<Moment>,
    load: bool,
    /// Where the last stroke ended.
    last: Option<(usize, (f64, f64))>,
    /// The floating picture as a texture.
    shown_float: Option<(std::sync::Arc<Picture>, egui::TextureHandle)>,
}

pub fn begin(app: &mut PhotogonApp) {
    app.end_sessions();
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    tab.finish_gesture();
    let (doc, id, was) = (&tab.doc, tab.id, tab.view);
    let Some((layer, pixels)) = doc.active_layer().and_then(|l| {
        let own = l.props.offset == (0, 0);
        let pixels = if own {
            l.pixels.clone()
        } else {
            let area = l.pixel_bounds().intersect(doc.canvas());
            Pixels::from_rect(l.pixels.depth(), area, &l.read_canvas(area))
        };
        matches!(l.props.kind, photogon_core::LayerKind::Raster).then_some((l.id, pixels))
    }) else {
        return;
    };
    let canvas = doc.canvas();
    let empty = pixels.alpha_bounds().is_empty();
    let all = empty.then(|| {
        let px = photogon_core::composite::render(doc, canvas);
        Pixels::from_rect(doc.depth, canvas, &px)
    });
    let planes = doc.extras.planes.clone();
    let mut work = Work {
        tab: id,
        layer,
        canvas,
        was,
        easel: Easel::default(),
        kit: if planes.is_empty() {
            Kit::Create
        } else {
            Kit::Edit
        },
        planes,
        sheets: Vec::new(),
        pixels,
        all,
        chosen: None,
        corners: Vec::new(),
        held: None,
        squares: 8.0,
        angle: 90.0,
        marquee: MarqueeKit::default(),
        brush: BrushKit::new(canvas, app.foreground),
        note: "",
        past: Vec::new(),
        ahead: Vec::new(),
        load: false,
        last: None,
        shown_float: None,
    };
    work.fold();
    app.tools.reset();
    app.begin_preview();
    app.stage = Some(Stage::Plane(Box::new(work)));
}

impl Work {
    /// Works the sheets out again after the planes changed.
    pub fn fold(&mut self) {
        let size = (self.canvas.w as u32, self.canvas.h as u32);
        self.sheets = self.planes.iter().map(|p| Sheet::new(p, size)).collect();
    }

    /// Which sheet lies at a place of the picture, on top of the others.
    pub fn sheet_at(&self, x: f64, y: f64) -> Option<(usize, f64, f64)> {
        self.sheets.iter().enumerate().rev().find_map(|(i, s)| {
            let (_, u, v) = s.as_ref()?.find(x, y)?;
            Some((i, u, v))
        })
    }

    /// A place of the picture on sheet `i`, also beyond its planes.
    pub fn on_sheet(&self, i: usize, x: f64, y: f64) -> Option<(f64, f64)> {
        let sheet = self.sheets.get(i)?.as_ref()?;
        if let Some((_, u, v)) = sheet.find(x, y) {
            return Some((u, v));
        }
        // The plane whose middle is nearest goes on.
        let far = |p: &&photogon_core::vanish::Panel| {
            let [l, t, r, b] = p.area;
            let c = p.out((l + r) / 2.0, (t + b) / 2.0);
            c.map_or(f64::MAX, |c| (c.0 - x).hypot(c.1 - y))
        };
        let near = sheet.panels.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        near?.back(x, y)
    }
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, w: &mut Work) -> Next {
    let ctx = ui.ctx().clone();
    let mut asked = foot::keys(&ctx, &mut w.easel, app.dialog.is_none());
    for (key, held) in std::mem::take(&mut asked.keys) {
        w.key(key, held);
    }
    if app.dialog.is_none() && !ctx.egui_wants_keyboard_input() {
        floats::pasting(app, w, &ctx);
    }
    let hint = side::hint(w);
    let steps = (!w.past.is_empty(), !w.ahead.is_empty());
    foot::show(ui, &mut w.easel, "Vanishing Point", hint, steps, &mut asked);
    Panel::left("plane-tools")
        .exact_size(44.0)
        .resizable(false)
        .show(ui, |ui| side::tools(ui, w));
    Panel::right("plane-side")
        .exact_size(286.0)
        .resizable(false)
        .show(ui, |ui| side::controls(app, ui, w));
    CentralPanel::default()
        .frame(Frame::NONE.fill(theme::surround()))
        .show(ui, |ui| picture(app, ui, w));
    floats::loading(app, w);
    if asked.undo || asked.redo {
        w.step(asked.undo);
    }
    if asked.answer == Some(false) && (!w.corners.is_empty() || w.marquee.float.is_some()) {
        // Escape first drops what is on its way.
        w.corners.clear();
        w.marquee.float = None;
        asked.answer = None;
    }
    show_result(app, w);
    match asked.answer {
        Some(yes) => {
            finish(app, w, yes);
            Next::Close
        }
        None => Next::Keep,
    }
}

fn picture(app: &mut PhotogonApp, ui: &mut Ui, w: &mut Work) {
    let size = (w.canvas.w as f32, w.canvas.h as f32);
    let tool = match w.kit {
        Kit::Hand => Any::Hand,
        Kit::Zoom => Any::Zoom,
        _ => Any::Brush,
    };
    let prefs = &app.settings.view;
    let shown = w
        .easel
        .show(ui, prefs, size, tool, "Vanishing Point picture");
    if let Some(tab) = app.tab() {
        let count = (w.canvas.w as u32, w.canvas.h as u32);
        let look = (count, &[][..]);
        crate::canvas::picture::paint(&shown.painter, shown.view, &app.checker, &tab.cache, look);
    }
    for p in &shown.pointers {
        match w.kit {
            Kit::Create => folds::create(w, p),
            Kit::Edit => folds::edit(w, p),
            Kit::Marquee | Kit::Transform => marquee::pointer(w, p),
            Kit::Stamp | Kit::Brush => brushes::pointer(w, p),
            Kit::Eyedropper => {
                if let Some(c) = brushes::picked(w, p) {
                    app.foreground = c;
                }
            }
            Kit::Hand | Kit::Zoom => {}
        }
    }
    let over = shown.over.map(|p| {
        let d = shown.view.to_doc(p);
        pos2(d.x, d.y)
    });
    draw::all(w, ui, &shown, over);
}
