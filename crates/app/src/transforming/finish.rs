//! What the small bar by the box asks for: where it goes, whether the
//! picture comes along or only the outline, and leaving by another tool.

use egui::{Context, Pos2, Rect, pos2};
use photogon_core::LayerKind;
use photogon_core::doc::FramePart;

use super::begin::begin_around;
use super::{Base, Mode, Session, apply, cancel, refresh};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// The box as it is now, on the screen.
pub fn on_screen(app: &PhotogonApp, view: View) -> Option<Rect> {
    let s = app.transform.as_ref()?;
    let b = s.bounds;
    let whole = [
        pos2(b.x as f32, b.y as f32),
        pos2(b.right() as f32, b.y as f32),
        pos2(b.right() as f32, b.bottom() as f32),
        pos2(b.x as f32, b.bottom() as f32),
    ];
    let corners: [Pos2; 4] = match s.mode {
        Mode::Free => {
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| s.point(x, y))
        }
        Mode::Skew | Mode::Distort | Mode::Perspective => s.quad,
        _ => whole,
    };
    Some(Rect::from_points(&corners.map(|p| view.to_screen(p))))
}

/// Whether the selection can be transformed both ways: with the picture in
/// it, or as an outline. Layers other than pixels always go as a whole.
pub fn has_choice(app: &PhotogonApp) -> bool {
    let plain = |s: &Session| {
        s.mode == Mode::Free
            && matches!(s.base, Base::Plain)
            && s.own.is_none()
            && s.path.is_none()
            && s.carve.is_none()
            && s.part == FramePart::Both
            && !s.placing
    };
    app.transform.as_ref().is_some_and(plain)
        && app.tab().is_some_and(|t| t.doc.selection.is_some())
        && only_pixels(app)
}

/// Whether the picked layers are all pixels, of which a part can change.
pub(super) fn only_pixels(app: &PhotogonApp) -> bool {
    let Some(tab) = app.tab() else {
        return false;
    };
    let targets = tab.linked_targets();
    let pixels = |id| {
        let layer = tab.doc.layer(id);
        layer.is_some_and(|l| matches!(l.props.kind, LayerKind::Raster))
            && tab.doc.can_transform(id)
    };
    !targets.is_empty() && targets.into_iter().all(pixels)
}

/// Goes on with only the outline, or with the picture in it, and keeps what
/// was done to the box so far.
pub fn take_picture(app: &mut PhotogonApp, ctx: &Context, picture: bool) {
    if !has_choice(app) || app.transform.as_ref().is_some_and(|s| s.outline != picture) {
        return;
    }
    let Some(old) = app.transform.take() else {
        return;
    };
    app.tools.options.transform.with_picture = picture;
    app.cancel_preview();
    begin_around(app, Mode::Free, !picture, true);
    if app.transform.is_none() {
        // No pixels of the layer are inside the selection.
        app.status = "This layer has nothing inside the selection.".into();
        begin_around(app, Mode::Free, true, true);
    }
    if let Some(s) = &mut app.transform {
        let middle = s.params.center;
        let to = old.map() * kurbo::Point::new(f64::from(middle.x), f64::from(middle.y));
        s.params = old.params;
        s.params.center = pos2(to.x as f32, to.y as f32);
        s.pivot = old.pivot;
        s.method = old.method;
    }
    refresh(app, ctx);
}

/// A press on a handle that ended where it began leaves nothing behind, and
/// the tool gets the click if it was for the tool.
pub(super) fn let_go(app: &mut PhotogonApp) {
    let Some(s) = &mut app.transform else {
        return;
    };
    let Some(grabbed) = s.grabbed.take() else {
        return;
    };
    if s.unchanged() {
        cancel(app);
        app.tools.handed_back = grabbed.0;
    }
}

/// Another tool was chosen: that says OK. False if the box cannot be applied
/// as it is, and stays.
pub fn settle(app: &mut PhotogonApp, ctx: &Context) -> bool {
    apply(app, ctx);
    app.transform.is_none()
}
