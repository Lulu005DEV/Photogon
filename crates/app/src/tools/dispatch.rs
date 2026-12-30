//! Sends canvas input to the active tool.

use egui::{Response, Ui};

use super::{
    Phase, Pointer, Tool, adjust_brush, crop, fill, gradient, input, lasso, lending, magnetic,
    moving, object, painting, path_pick, pen, pen_draw, pen_more, pen_points, quick, retouch,
    selecting, shape_handles, shape_pick, shaping, single_line, text,
};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::commands::pixels_first;
use crate::transforming;

/// The pointer pulled onto guides, the grid and the rest, if the tool snaps.
fn pull(app: &mut PhotogonApp, view: View, snaps: bool, pointer: Pointer) -> Pointer {
    match app.tabs.get(app.current) {
        Some(tab) => app
            .workspace
            .snap
            .pull(tab, &app.settings.guides, view, snaps, pointer),
        None => pointer,
    }
}

pub fn canvas_input(app: &mut PhotogonApp, ui: &Ui, response: &Response, view: View) {
    if !app.tools.pressed {
        app.workspace.snap.caught.clear();
    }
    app.tools.hover = response.hover_pos().map(|p| {
        let d = view.to_doc(p);
        (d.x, d.y)
    });
    if app.transform.is_some() {
        transforming::planes::keys(app, ui.ctx());
        for pointer in input::collect(ui, response, view, app.tools.pressed) {
            let pointer = pull(app, view, true, pointer);
            app.tools.pressed = pointer.phase != Phase::Release;
            transform(app, ui, view, pointer);
        }
        return;
    }
    if gradient::wants(app) {
        for pointer in input::collect(ui, response, view, app.tools.pressed) {
            let pointer = pull(app, view, true, pointer);
            app.tools.pressed = pointer.phase != Phase::Release;
            gradient::pointer(app, ui.ctx(), view, pointer);
        }
        gradient::refresh(app, ui.ctx());
        return;
    }
    // Do not edit a document while a background job is producing a new one.
    if app.jobs.is_busy() || app.preview.is_some() {
        if response.is_pointer_button_down_on()
            && let Some(held) = app.jobs.held()
        {
            app.notice(format!("Still at work: {}. Esc gives it up.", held.label));
        }
        return;
    }
    magnetic::hover(app);
    super::following::tick(app, ui);
    super::stylus::turn_over(app, ui.ctx());
    // Crop starts with a box around the whole image.
    if app.tools.current == Tool::Crop && app.tools.crop.is_none() && !app.tools.pressed {
        let size = app.tab().map(|t| (t.doc.width, t.doc.height));
        app.tools.crop = size.map(|(w, h)| crop::CropBox::full(w, h));
    }
    let snaps = crate::workspace::snap::snaps(app.tools.current);
    let space = ui.input(|i| i.key_down(egui::Key::Space));
    for pointer in input::collect(ui, response, view, app.tools.pressed) {
        let raw = (pointer.x, pointer.y);
        let last = std::mem::replace(&mut app.tools.last_at, raw);
        if space && pointer.phase == Phase::Drag {
            super::crop_view_move::carry(app, (raw.0 - last.0, raw.1 - last.1));
        }
        let pointer = pull(app, view, snaps, pointer);
        match pointer.phase {
            Phase::Press => {
                app.tools.pressed = true;
                app.tools.erasing = ui.input(|i| i.key_down(egui::Key::Backtick));
                app.tools.anchor = (pointer.x, pointer.y);
                if !pointer.alt && app.has_no_place() {
                    continue;
                }
            }
            Phase::Release => app.tools.pressed = false,
            Phase::Drag => {}
        }
        handle(app, ui, view, pointer);
    }
}

fn draws_paths(tool: Tool) -> bool {
    pen::uses_paths(tool) && !matches!(tool, Tool::PathSelect | Tool::DirectSelect)
}

fn handle(app: &mut PhotogonApp, ui: &Ui, view: View, pointer: Pointer) {
    if transforming::controls::grab(app, ui.ctx(), view, pointer) {
        return;
    }
    // A handle that was grabbed takes the rest of this frame's movement.
    if app.transform.is_some() {
        return transform(app, ui, view, pointer);
    }
    use_tool(app, ui, view, pointer);
}

/// The pointer on a transform box. A click that the box had no use for goes
/// on to the tool.
fn transform(app: &mut PhotogonApp, ui: &Ui, view: View, pointer: Pointer) {
    transforming::pointer(app, ui.ctx(), view, pointer);
    if let Some(press) = app.tools.handed_back.take() {
        app.tools.anchor = (press.x, press.y);
        app.tools.pressed = true;
        use_tool(app, ui, view, press);
        app.tools.pressed = false;
        let phase = Phase::Release;
        use_tool(app, ui, view, Pointer { phase, ..press });
    }
}

fn use_tool(app: &mut PhotogonApp, ui: &Ui, view: View, pointer: Pointer) {
    if lending::temporary_move(app, pointer) {
        return moving::pointer(app, pointer, true);
    }
    // Ctrl turns the Pen tools into Direct Selection for that drag.
    if pointer.phase == Phase::Press {
        app.tools.temp_direct = pointer.ctrl && draws_paths(app.tools.current);
    }
    if app.tools.temp_direct {
        app.tools.temp_direct = pointer.phase != Phase::Release;
        return path_pick::pointer(app, view, pointer, false);
    }
    if pointer.phase == Phase::Press
        && !pointer.alt
        && pixels_first::ask_tool(app, app.tools.current)
    {
        app.tools.pressed = false;
        return;
    }
    match app.tools.current {
        Tool::Brush | Tool::Pencil | Tool::Fill | Tool::Gradient if pointer.alt => {
            fill::eyedropper(app, pointer)
        }
        Tool::Brush
        | Tool::Pencil
        | Tool::Eraser
        | Tool::PatternStamp
        | Tool::BackgroundEraser
        | Tool::ColorReplace => painting::pointer(app, pointer),
        Tool::MagicEraser => super::erasers::magic(app, ui.ctx(), pointer),
        Tool::Blur | Tool::Sharpen | Tool::Smudge | Tool::Dodge | Tool::Burn | Tool::Sponge => {
            super::touch_up::pointer(app, pointer)
        }
        Tool::MixerBrush => super::mixing::pointer(app, pointer),
        Tool::HistoryBrush | Tool::ArtHistoryBrush => super::history_brush::pointer(app, pointer),
        Tool::Eyedropper => super::screen_sample::eyedropper(app, ui.ctx(), view.area, pointer),
        Tool::Fill => fill::bucket(app, ui.ctx(), pointer),
        Tool::Gradient => fill::mask_gradient(app, ui.ctx(), pointer),
        Tool::Move => moving::pointer(app, pointer, false),
        Tool::Crop => crop::pointer(app, ui.ctx(), view, pointer),
        Tool::PerspectiveCrop => super::perspective::pointer(app, view, pointer),
        Tool::ColorSampler => super::marking::sampler(app, view, pointer),
        Tool::Ruler => super::marking::ruler(app, view, pointer),
        Tool::Count => super::marking::count(app, view, pointer),
        Tool::Note => super::notes::pointer(app, view, pointer),
        Tool::Slice => super::slicing::draw_pointer(app, pointer),
        Tool::Frame => super::framing::pointer(app, pointer),
        Tool::Artboard => super::boarding::pointer(app, view, pointer),
        Tool::SliceSelect => super::slicing::select_pointer(app, view, pointer),
        Tool::RectSelect | Tool::EllipseSelect => selecting::drag(app, ui.ctx(), pointer),
        Tool::Lasso => lasso::freehand(app, ui.ctx(), pointer),
        Tool::PolyLasso => lasso::polygon(app, ui.ctx(), view, pointer),
        Tool::Wand => lasso::wand(app, ui.ctx(), pointer),
        Tool::SingleRow | Tool::SingleColumn => single_line::click(app, ui.ctx(), pointer),
        Tool::MagneticLasso => magnetic::pointer(app, ui.ctx(), view, pointer),
        Tool::QuickSelect | Tool::SelectionBrush => quick::brush(app, ui.ctx(), pointer),
        Tool::ObjectSelect => object::pointer(app, ui.ctx(), pointer),
        Tool::AdjustBrush => adjust_brush::pointer(app, pointer),
        Tool::Text | Tool::TypeMask | Tool::VerticalText | Tool::VerticalTypeMask => {
            text::pointer(app, pointer);
        }
        Tool::Rectangle
        | Tool::Ellipse
        | Tool::Triangle
        | Tool::Polygon
        | Tool::Line
        | Tool::CustomShape => {
            if !shape_handles::pointer(app, view, pointer) {
                shaping::pointer(app, pointer);
            }
        }
        Tool::Stamp | Tool::Heal => retouch::pointer(app, ui.ctx(), pointer),
        Tool::SpotHeal | Tool::Remove => super::spot::pointer(app, ui.ctx(), pointer),
        Tool::RedEye => super::red_eye::pointer(app, ui.ctx(), pointer),
        Tool::Patch | Tool::ContentMove => super::carry::pointer(app, ui.ctx(), pointer),
        Tool::Pen => pen_draw::pointer(app, view, pointer),
        Tool::FreeformPen => pen_more::freeform(app, view, pointer),
        Tool::CurvaturePen => pen_more::curvature(app, view, pointer),
        Tool::AddAnchor => pen_more::add_anchor(app, view, pointer),
        Tool::DeleteAnchor => pen_points::delete(app, view, pointer),
        Tool::ConvertPoint => pen_points::convert(app, view, pointer),
        Tool::PathSelect => {
            if !super::text_line::pointer(app, view, pointer)
                && !shape_pick::pointer(app, view, pointer)
            {
                path_pick::pointer(app, view, pointer, true);
            }
        }
        Tool::DirectSelect => path_pick::pointer(app, view, pointer, false),
        Tool::Hand | Tool::Zoom | Tool::RotateView => {}
    }
}
