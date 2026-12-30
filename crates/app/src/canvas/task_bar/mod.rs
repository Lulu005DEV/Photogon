//! The Contextual Task Bar: a small bar over the picture with what is most
//! often done next. What it holds depends on what is at hand: a selection, a
//! mask, text, a shape, a crop, a layer, or only a picture. It makes no
//! suggestions of its own; every button does what a menu or a panel does.

mod finish;
mod parts;
mod place;

use egui::{Area, CursorIcon, Frame, Id, Order, Popup, Rect, Role, Sense, Ui, Vec2, WidgetInfo};
use egui::{pos2, vec2};
use photogon_core::LayerKind;

use super::view::View;
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::panels::dynamic_text;
use crate::theme;
use crate::tools::Tool;

pub use place::place;

/// What the bar is about, the most specific first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum About {
    Crop,
    Selection,
    Mask,
    Text,
    Shape,
    Layer,
    Picture,
}

/// Where the person has put the bar.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moved {
    /// How far it was dragged from its own place.
    pub by: Vec2,
    /// It stays where it is, whatever it is about.
    pub pinned: Option<egui::Pos2>,
}

/// A layer or a picture brings the bar only with tools that pick things: over
/// a brush it would be in the way.
fn picks(tool: Tool) -> bool {
    use Tool as T;
    matches!(
        tool,
        T::Move
            | T::RectSelect
            | T::EllipseSelect
            | T::Lasso
            | T::PolyLasso
            | T::MagneticLasso
            | T::ObjectSelect
            | T::QuickSelect
            | T::Wand
    )
}

fn draws(tool: Tool) -> bool {
    use Tool as T;
    matches!(
        tool,
        T::Rectangle | T::Ellipse | T::Triangle | T::Polygon | T::Line | T::CustomShape
    ) || matches!(tool, T::PathSelect | T::DirectSelect)
}

/// What the bar would be about now.
pub fn about(app: &PhotogonApp) -> Option<About> {
    let tab = app.tab()?;
    let tool = app.tools.current;
    if tool == Tool::Crop {
        return app.tools.crop.is_some().then_some(About::Crop);
    }
    if photogon_core::select::bounds(&tab.doc).is_some() {
        return Some(About::Selection);
    }
    let layer = tab.doc.active_layer();
    if tab.mask_target().is_some() && tab.mask_of == tab.doc.active {
        return Some(About::Mask);
    }
    let types = matches!(tool, Tool::Text | Tool::VerticalText);
    match layer.map(|l| &l.props.kind) {
        Some(LayerKind::Text(_)) if types || picks(tool) => {
            dynamic_text::target(app).map(|_| About::Text)
        }
        Some(LayerKind::Shape(_)) if draws(tool) || picks(tool) => Some(About::Shape),
        _ if !picks(tool) => None,
        Some(LayerKind::Text(_) | LayerKind::Shape(_)) => None,
        Some(_) if layer.is_some_and(|l| !l.is_background()) => Some(About::Layer),
        _ => Some(About::Picture),
    }
}

/// What the bar should lie under, on the screen; `None` for the picture.
fn subject(app: &PhotogonApp, view: View, about: About) -> Option<Rect> {
    let tab = app.tab()?;
    let b = match about {
        About::Selection => photogon_core::select::bounds(&tab.doc)?,
        About::Text | About::Shape => tab.doc.active_layer()?.pixel_bounds(),
        About::Crop | About::Mask | About::Layer | About::Picture => return None,
    };
    let corner = |x: i32, y: i32| view.to_screen(pos2(x as f32, y as f32));
    (!b.is_empty()).then(|| Rect::from_two_pos(corner(b.x, b.y), corner(b.right(), b.bottom())))
}

pub fn show(app: &mut PhotogonApp, ui: &Ui, view: View, area: Rect) {
    if app.transform.is_some() {
        return finish::show(app, ui, view, area);
    }
    if !app.settings.look.task_bar
        || app.tools.pressed
        || app.jobs.is_busy()
        || app.workspace.compare.is_some()
        || app.preview.is_some()
        || app.dialog.is_some()
    {
        return;
    }
    let Some(about) = about(app) else { return };
    let size_id = Id::NULL.with(("task-bar-size", about));
    let ctx = ui.ctx().clone();
    let size: Vec2 = ctx
        .data(|d| d.get_temp(size_id))
        .unwrap_or(vec2(320.0, 40.0));
    let own = match subject(app, view, about) {
        // Below the handles and the place where the selection is turned.
        Some(rect) => place(rect.expand(8.0), size, area),
        None => {
            let (w, h) = app.tab().map_or((0, 0), |t| (t.doc.width, t.doc.height));
            let far = view.to_screen(pos2(w as f32, h as f32));
            let near = view.to_screen(pos2(0.0, 0.0));
            place::under_picture(Rect::from_two_pos(near, far), size, area)
        }
    };
    let moved = app.workspace.task_bar;
    let at = place::inside(moved.pinned.unwrap_or(own + moved.by), size, area);
    let shown = Area::new(Id::NULL.with("task-bar"))
        .order(Order::Middle)
        .fixed_pos(at)
        .constrain(false)
        .show(&ctx, |ui| {
            let frame = Frame::popup(ui.style()).inner_margin(vec2(4.0, 4.0));
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    grip(app, ui, at);
                    parts::show(app, ui, about);
                    menu(app, ui, at);
                });
            });
        });
    let now = shown.response.rect.size();
    if (now - size).length() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(size_id, now));
        ctx.request_repaint();
    }
}

/// The dots at the left: drag the bar by them.
fn grip(app: &mut PhotogonApp, ui: &mut Ui, at: egui::Pos2) {
    let (rect, response) = ui.allocate_exact_size(vec2(10.0, 26.0), Sense::drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Move the task bar"));
    for a in [-6.0, -2.0, 2.0, 6.0] {
        for b in [-1.7, 1.7] {
            let dot = rect.center() + vec2(b, a);
            ui.painter().circle_filled(dot, 0.9, theme::text_dim());
        }
    }
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    let moved = &mut app.workspace.task_bar;
    if response.dragged() {
        moved.by += response.drag_delta();
        moved.pinned = moved.pinned.map(|_| at + response.drag_delta());
    }
}

fn menu(app: &mut PhotogonApp, ui: &mut Ui, at: egui::Pos2) {
    let button = icons::button(ui, Icon::More, "More options", false, 26.0);
    Popup::menu(&button).show(|ui| {
        if ui.button("Hide Bar").clicked() {
            app.settings.look.task_bar = false;
            app.notice("Window > Contextual Task Bar, or a right click beside the picture, brings the bar back.");
            ui.close();
        }
        let moved = &mut app.workspace.task_bar;
        if ui.button("Reset Bar Position").clicked() {
            *moved = Moved::default();
            ui.close();
        }
        let mut pinned = moved.pinned.is_some();
        if ui.checkbox(&mut pinned, "Pin Bar Position").clicked() {
            moved.pinned = pinned.then_some(at);
            ui.close();
        }
    });
}
