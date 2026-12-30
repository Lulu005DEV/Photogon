//! The picture in the middle, before and after beside each other, and what
//! the pointer does there.

use egui::{Color32, CursorIcon, FontId, Pos2, Rect, Sense, Ui, pos2, vec2};
use photogon_core::develop::scopes::Levels;

use super::session::{Compare, Kit, Part, Pick, Session};
use super::{crop_drag, mask_canvas, mask_draw, picks, repairs};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::canvas::{navigate, turned};
use crate::theme;
use crate::tools::{Tool, input};

pub(super) struct Pane {
    pub clip: Rect,
    /// The area the picture is laid out in.
    pub view: Rect,
    pub before: bool,
}

/// How the area is divided.
pub(super) fn panes(area: Rect, compare: Compare, before: bool) -> Vec<Pane> {
    let one = |clip, view, before| Pane { clip, view, before };
    let c = area.center();
    let across = [
        Rect::from_min_max(area.min, pos2(c.x - 1.0, area.max.y)),
        Rect::from_min_max(pos2(c.x + 1.0, area.min.y), area.max),
    ];
    let down = [
        Rect::from_min_max(area.min, pos2(area.max.x, c.y - 1.0)),
        Rect::from_min_max(pos2(area.min.x, c.y + 1.0), area.max),
    ];
    match compare {
        Compare::Off => vec![one(area, area, before)],
        Compare::Beside => vec![
            one(across[1], across[1], false),
            one(across[0], across[0], true),
        ],
        Compare::Above => vec![one(down[1], down[1], false), one(down[0], down[0], true)],
        Compare::SplitAcross => vec![one(across[1], area, false), one(across[0], area, true)],
        Compare::SplitDown => vec![one(down[1], area, false), one(down[0], area, true)],
    }
}

fn paint(painter: &egui::Painter, view: View, p: &Part) {
    let at = |x: i32, y: i32| view.to_screen(pos2(x as f32 / p.scale, y as f32 / p.scale));
    let r = p.rect;
    let corners = [
        at(r.x, r.y),
        at(r.x + r.w, r.y),
        at(r.x + r.w, r.y + r.h),
        at(r.x, r.y + r.h),
    ];
    let uv = [
        pos2(0.0, 0.0),
        pos2(1.0, 0.0),
        pos2(1.0, 1.0),
        pos2(0.0, 1.0),
    ];
    turned::textured(painter, p.texture.id(), corners, uv);
}

/// The area the picture has, in points.
pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui) -> Rect {
    let area = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(area, Sense::click_and_drag());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Camera Raw picture"));
    let Some(s) = app.develop.as_mut() else {
        return area;
    };
    let list = panes(area, s.compare, s.before);
    let resized = s.view.area.size() != list[0].view.size();
    s.view.area = list[0].view;
    s.view.pixels_per_point = ui.ctx().pixels_per_point();
    if s.photo().ready().is_none() {
        waiting(s, ui, area);
        return area;
    }
    let size = s.size();
    if s.fitted && (resized || s.laid_out != size) {
        s.fit();
    }
    s.laid_out = size;
    let tool = hand(s);
    let was = (s.view.zoom, s.view.center);
    let prefs = (&app.settings.view, s.pressed, false);
    let whole = (size.0 as u32, size.1 as u32);
    navigate::apply(ui, &response, &mut s.view, tool, whole, prefs, true);
    if (s.view.zoom, s.view.center) != was {
        s.fitted = false;
    }
    for pane in &list {
        let painter = ui.painter_at(pane.clip);
        let view = View {
            area: pane.view,
            ..s.view
        };
        crate::canvas::picture::squares(&painter, view, &app.checker, whole, &[]);
        let shot = &s.shots[usize::from(pane.before)];
        if let Some(p) = &shot.whole {
            paint(&painter, view, p);
        }
        if let Some(p) = &shot.near {
            paint(&painter, view, p);
        }
        if s.compare != Compare::Off || pane.before {
            tag(
                &painter,
                pane.clip,
                if pane.before { "Before" } else { "After" },
            );
        }
    }
    let busy = navigate::is_panning(ui, tool, s.pressed) || tool == Tool::Zoom;
    let over = response.hover_pos();
    s.under = over.and_then(|p| color_at(s, p));
    let painter = ui.painter_at(list[0].clip);
    if s.before && s.compare == Compare::Off {
        return area;
    }
    let view = s.view;
    let free = over.filter(|p| !busy && list[0].clip.contains(*p));
    decorate(s, ui, &painter, view, free);
    if busy {
        return area;
    }
    for p in input::collect(ui, &response, view, s.pressed) {
        s.pressed = p.phase != input::Phase::Release;
        match (s.pick, s.kit) {
            (Some(pick), _) => picks::pointer(s, pick, p),
            (_, Kit::Crop) => crop_drag::pointer(s, p),
            (_, Kit::Heal | Kit::RedEye) => repairs::pointer(s, p),
            (_, Kit::Mask) => mask_canvas::pointer(s, p),
            _ => {}
        }
    }
    area
}

fn hand(s: &Session) -> Tool {
    match (s.pick, s.kit) {
        (Some(_), _) => Tool::Eyedropper,
        (_, Kit::Zoom) => Tool::Zoom,
        (_, Kit::Edit | Kit::Hand | Kit::Presets | Kit::Snapshots) => Tool::Hand,
        _ => Tool::Brush,
    }
}

fn decorate(s: &Session, ui: &Ui, painter: &egui::Painter, view: View, over: Option<Pos2>) {
    if over.is_some() && (s.pick.is_some() || s.kit == Kit::Mask) {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
    match (s.pick, s.kit) {
        (Some(pick), _) => {
            if pick == Pick::Guide {
                picks::guides(s, painter, view);
            }
        }
        (_, Kit::Crop) => crop_drag::draw(s, ui, painter, view, over),
        (_, Kit::Heal | Kit::RedEye) => repairs::draw(s, painter, view, over),
        (_, Kit::Mask) => mask_draw::draw(s, painter, view, over),
        _ => {}
    }
}

fn tag(painter: &egui::Painter, clip: Rect, text: &str) {
    let at = clip.left_top() + vec2(10.0, 8.0);
    let galley = painter.layout_no_wrap(text.into(), FontId::proportional(12.0), Color32::WHITE);
    let back = Rect::from_min_size(at, galley.size()).expand(4.0);
    painter.rect_filled(back, 3.0, Color32::from_black_alpha(150));
    painter.galley(at, galley, Color32::WHITE);
}

fn waiting(s: &Session, ui: &mut Ui, area: Rect) {
    let text = match &s.photo().source {
        Err(why) => why.clone(),
        Ok(_) => format!("Reading {}…", s.photo().name),
    };
    let font = FontId::proportional(14.0);
    ui.painter().text(
        area.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        theme::text_dim(),
    );
}

/// The finished color under the pointer.
fn color_at(s: &Session, at: Pos2) -> Option<[f32; 3]> {
    let p = s.shots[0].near.as_ref()?;
    let d = s.view.to_doc(at);
    let (x, y) = (
        (d.x * p.scale).floor() as i32 - p.rect.x,
        (d.y * p.scale).floor() as i32 - p.rect.y,
    );
    let inside = x >= 0 && y >= 0 && (x as usize) < p.block.w && (y as usize) < p.block.h;
    let px = inside.then(|| p.block.px[y as usize * p.block.w + x as usize])?;
    Some([px[0], px[1], px[2]])
}

/// Counts for the graph behind the curve.
pub(super) fn counts(l: &Levels, channel: usize) -> [u32; 256] {
    std::array::from_fn(|i| match channel {
        0 => l[0][i] + l[1][i] + l[2][i],
        n => l[n - 1][i],
    })
}
