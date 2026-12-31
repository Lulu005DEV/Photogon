//! Free Transform: a box with handles around the layers or the selection,
//! and the modes that bend it: Skew, Distort, Perspective, Warp, Puppet
//! Warp and Perspective Warp.

mod again;
mod bar;
mod bar_parts;
mod begin;
mod bend;
pub mod carve;
pub mod controls;
pub mod cursor;
mod drag;
mod finish;
mod geometry;
mod menu;
mod mode;
pub mod path;
pub mod planes;
mod planes_bar;
mod pose;
mod smart;
mod view;
mod warp;

pub use again::run as again;
pub use bar::{bar, finish_buttons};
pub use bar_parts::TransformOptions;
pub use begin::{begin, begin_with};
pub use bend::dragged_quad;
pub use drag::{Grip, HANDLES, pointer};
pub use finish::{has_choice, on_screen, settle, take_picture};
pub use geometry::{Base, Params};
pub use menu::menu;
pub use mode::{Mode, Only};
pub use pose::Turn;
pub use view::overlay;

use std::sync::Arc;

use egui::{Context, Pos2, Vec2};
use photogon_core::doc::{FramePart, TextWarp};
use photogon_core::transform::{
    Carving, Deform, Facets, Lattice, Pin, Quality, free_transform_all, scale_content,
    transform_bounds, transform_selection,
};
use photogon_core::{Document, IRect, LayerId, select};

use crate::app::PhotogonApp;
use crate::tools::Pointer;

pub struct Session {
    /// The layers that move together, bottom first.
    pub layers: Vec<LayerId>,
    /// Only the outline of the selection moves.
    pub outline: bool,
    pub bounds: IRect,
    /// What Free began with, and what it did to it.
    pub base: Base,
    pub params: Params,
    /// `params` as they were when Free began with the picture as it is.
    pub first: Params,
    /// A smart object keeps its size, turn and bend, so its box is that of
    /// its contents, and this is how they lay on the canvas.
    pub own: Option<smart::Own>,
    /// What of a frame is transformed.
    pub part: FramePart,
    /// The part of the canvas the layers took up.
    pub area: IRect,
    pub mode: Mode,
    pub only: Only,
    /// The reference point that turning and Alt-scaling keep still, from
    /// -1 to 1 across the box.
    pub pivot: Vec2,
    pub method: Quality,
    /// Where the corners are, once Skew, Distort or Perspective has them.
    pub quad: [Pos2; 4],
    /// The surface of Warp, the named shape it has, and a cut that waits for
    /// a click.
    pub grid: Lattice,
    pub shape: Option<TextWarp>,
    pub cut: Option<warp::Cut>,
    pub pins: Vec<Pin>,
    pub pin: Option<usize>,
    /// Perspective Warp: the planes, the one that was clicked last, and
    /// whether they are still being marked.
    pub facets: Facets,
    pub plane: Option<usize>,
    pub laying_out: bool,
    /// Content-Aware Scale: the box carves the picture.
    pub carve: Option<Carving>,
    /// Points of a path are changed, not layers.
    pub path: Option<path::Points>,
    /// Something other than the box was changed.
    pub touched: bool,
    /// The layer was only just placed: Cancel takes it away again.
    pub placing: bool,
    pub drag: Option<drag::Drag>,
    /// It began by taking hold of a handle, which is still held.
    pub grabbed: Option<Grabbed>,
}

/// A handle was taken hold of. If no drag follows, the press was meant for
/// the tool where there is one here.
#[derive(Clone, Copy, Debug)]
pub struct Grabbed(pub Option<Pointer>);

/// Cells along each side of a mesh made for the preview and the result.
const CELLS: usize = 24;
/// A multiple of every even grid, so that patches meet between cells.
const WARP_CELLS: usize = 60;
const PUPPET_CELLS: usize = 32;

impl Session {
    fn quad_f64(&self) -> photogon_core::transform::Quad {
        self.quad.map(|p| (f64::from(p.x), f64::from(p.y)))
    }

    /// What the result will do to the pixels, or None while the corners
    /// cross each other.
    pub fn deform(&self) -> Option<Deform> {
        if self.own.is_some() {
            return self.way();
        }
        self.deform_box()
    }

    fn deform_box(&self) -> Option<Deform> {
        use photogon_core::transform as t;
        let identity = Some(Deform::Affine(kurbo::Affine::IDENTITY));
        match self.mode {
            Mode::Free => match &self.base {
                Base::Plain => Some(Deform::Affine(self.map())),
                Base::Corners(_) => {
                    let quad = self.corners().map(|p| (f64::from(p.x), f64::from(p.y)));
                    t::quad_mesh(self.bounds, &quad, CELLS).map(Deform::from)
                }
                Base::Surface(grid) => {
                    let grid = grid.moved(self.map());
                    grid.mesh(self.bounds, WARP_CELLS).map(Deform::from)
                }
            },
            Mode::Skew | Mode::Distort | Mode::Perspective => {
                t::quad_mesh(self.bounds, &self.quad_f64(), CELLS).map(Deform::from)
            }
            Mode::Warp => self.grid.mesh(self.bounds, WARP_CELLS).map(Deform::from),
            Mode::Puppet if self.pins.is_empty() => identity,
            Mode::Puppet => t::puppet_mesh(self.bounds, &self.pins, PUPPET_CELLS).map(Deform::from),
            Mode::PerspectiveWarp if self.laying_out => identity,
            Mode::PerspectiveWarp => self.facets.mesh(self.bounds).map(Deform::from),
        }
    }

    pub fn unchanged(&self) -> bool {
        match self.mode {
            Mode::Free => self.free_unchanged(),
            _ => !self.touched,
        }
    }
}

fn operation(
    app: &PhotogonApp,
    quality: Quality,
) -> Option<impl Fn(&mut Document) -> bool + use<>> {
    let session = app.transform.as_ref()?;
    let deform = session.deform()?;
    let (layers, outline) = (session.layers.clone(), session.outline);
    let placed = session.placed();
    let part = session.part;
    let path = session.path.clone();
    let carve = session.carve.map(|how| (session.target(), how));
    let fonts = app.fonts.clone();
    Some(move |doc: &mut Document| {
        if let Some(path) = &path {
            path.change(doc, &deform)
        } else if let (Some((to, how)), [id]) = (carve, &layers[..]) {
            scale_content(doc, *id, to, &how, quality == Quality::Preview)
        } else if outline {
            transform_selection(doc, deform.clone(), quality)
        } else if let (Some((map, bend)), [id]) = (&placed, &layers[..]) {
            doc.put_smart(*id, map.as_coeffs(), bend.clone(), part)
        } else if let (FramePart::Frame, [id]) = (part, &layers[..]) {
            let done = doc.map_frame(*id, &deform);
            doc.settle_frame(*id);
            done
        } else {
            free_transform_all(doc, &layers, deform.clone(), quality, &mut fonts.library())
        }
    })
}

/// Recomputes the preview after the box changed.
pub fn refresh(app: &mut PhotogonApp, ctx: &Context) {
    if let Some(op) = operation(app, Quality::Preview) {
        app.update_preview(
            ctx,
            Arc::new(move |doc| {
                op(doc);
            }),
        );
    }
}

pub fn apply(app: &mut PhotogonApp, ctx: &Context) {
    let Some(session) = &app.transform else {
        return;
    };
    let (unchanged, outline) = (session.unchanged(), session.outline);
    let step = match (&session.path, session.carve) {
        (Some(path), _) => path.step(),
        (_, Some(_)) => "Content-Aware Scale",
        _ => session.mode.step(),
    };
    // Again repeats what was done to whole layers or to the selection.
    let plain = session.path.is_none() && session.carve.is_none();
    let done = session
        .deform()
        .filter(|_| !unchanged && plain)
        .map(|d| (d, outline));
    let Some(op) = operation(app, session.method) else {
        app.status = "The corners cross each other. Move them apart to apply.".into();
        return;
    };
    app.transform = None;
    if let (Some((Deform::Affine(map), false)), false) = (&done, unchanged) {
        let edit = photogon_core::automate::Edit::Transform(map.as_coeffs());
        app.record(photogon_core::automate::Step::Edit(Box::new(edit)));
    }
    if done.is_some() {
        again::remember(app, done);
    }
    if unchanged {
        app.cancel_preview();
    } else if outline {
        app.commit_preview(ctx, "Transform Selection", op);
    } else {
        app.commit_preview(ctx, step, op);
    }
}

pub fn cancel(app: &mut PhotogonApp) {
    let placing = app.transform.take().is_some_and(|s| s.placing);
    app.cancel_preview();
    if placing && let Some(tab) = app.tab_mut() {
        tab.undo();
    }
}
