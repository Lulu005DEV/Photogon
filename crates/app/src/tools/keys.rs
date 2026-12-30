//! Keys that act on the current tool rather than choosing one.

use egui::Key;
use photogon_core::color::{BLACK, WHITE};

use super::{
    Tool, crop, crop_guides, extra_keys, gradient, gradient_fill, habits, lasso, magnetic, moving,
    path_hit, pen,
};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::transforming;
use crate::workspace::screen::ScreenMode;

pub fn handle_key(app: &mut PhotogonApp, ctx: &egui::Context, key: Key, shift: bool) {
    if super::brush_picker::escape(app, key) {
        return;
    }
    // An open menu or list has these two for itself.
    if matches!(key, Key::Escape | Key::Enter) && egui::Popup::is_any_open(ctx) {
        return;
    }
    if app.transform.is_some() {
        // Tools stay locked until the transform is applied or cancelled.
        match key {
            Key::Enter => transforming::apply(app, ctx),
            Key::Escape => transforming::cancel(app),
            _ => {}
        }
        return;
    }
    if app.gradient.is_some() && gradient::key(app, key) {
        return;
    }
    match key {
        Key::D => {
            app.foreground = BLACK;
            app.background = WHITE;
        }
        Key::X => std::mem::swap(&mut app.foreground, &mut app.background),
        Key::OpenBracket | Key::CloseBracket | Key::OpenCurlyBracket | Key::CloseCurlyBracket => {
            habits::bracket(app, key, shift);
        }
        Key::O if app.tools.current == Tool::Crop && app.tools.crop.is_some() => {
            crop_guides::next(&mut app.tools.options.crop, shift);
        }
        Key::Enter | Key::Escape if super::marked::waits(app) => {
            super::marked::settle(app, ctx, key == Key::Enter);
        }
        Key::Enter if app.tools.current == Tool::Crop => crop::apply(app, ctx),
        Key::Enter if app.tools.current == Tool::PerspectiveCrop => {
            super::perspective::apply(app, ctx);
        }
        Key::Enter if app.tools.current == Tool::PolyLasso => lasso::close_path(app, ctx),
        Key::Enter if app.tools.current == Tool::MagneticLasso => magnetic::finish(app, ctx),
        Key::Escape if app.tools.current == Tool::MagneticLasso => magnetic::cancel(app),
        Key::Backspace | Key::Delete if app.tools.current == Tool::MagneticLasso => {
            magnetic::undo_anchor(app);
        }
        Key::Backspace | Key::Delete if gradient_fill::owns_delete(app) => {
            gradient_fill::delete_stop(app);
        }
        Key::Backspace | Key::Delete if app.tools.current == Tool::SliceSelect => {
            super::slicing::delete(app);
        }
        Key::Enter | Key::Escape if pen::uses_paths(app.tools.current) => app.tools.pen.finish(),
        Key::Backspace | Key::Delete
            if matches!(app.tools.current, Tool::PathSelect | Tool::DirectSelect) =>
        {
            path_hit::delete(app);
        }
        Key::Backspace | Key::Delete if pen::uses_paths(app.tools.current) => {
            pen::remove_anchor(app);
        }
        Key::Escape if app.tools.current == Tool::RotateView && is_turned(app) => {
            if let Some(tab) = app.tab_mut() {
                tab.view.reset_rotation();
            }
        }
        Key::Escape => {
            let pending = app.tools.crop.is_some()
                || app.tools.corners.is_some()
                || !app.tools.points.is_empty();
            // With nothing to cancel, Escape leaves full screen.
            if !pending && app.workspace.screen.mode.is_full_screen() {
                app.set_screen_mode(ctx, ScreenMode::Standard);
            }
            app.tools.crop = None;
            app.tools.corners = None;
            app.tools.points.clear();
        }
        // The delete key of a Mac says Backspace.
        Key::Backspace if cfg!(target_os = "macos") && app.tools.points.is_empty() => {
            let both = [Command::Clear, Command::DeleteLayer];
            if let Some(command) = both.into_iter().find(|c| c.enabled(app)) {
                app.run(ctx, command);
            }
        }
        Key::Backspace => {
            app.tools.points.pop();
        }
        Key::ArrowLeft => arrow(app, -1, 0, shift),
        Key::ArrowRight => arrow(app, 1, 0, shift),
        Key::ArrowUp => arrow(app, 0, -1, shift),
        Key::ArrowDown => arrow(app, 0, 1, shift),
        _ if !shift && extra_keys::tool_for(&app.settings, key).is_some() => {
            if let Some(tool) = extra_keys::tool_for(&app.settings, key) {
                app.tools.select(tool);
            }
        }
        _ if habits::number(app, key, shift, ctx.input(|i| i.time)) => {}
        _ if super::more_keys::brushes(app, key, shift) => {}
        _ => app.tools.press(key, shift),
    }
}

/// Arrows move the layer with Move, or the outline with a selection tool.
fn arrow(app: &mut PhotogonApp, dx: i32, dy: i32, large: bool) {
    let step = if large { 10 } else { 1 };
    match app.tools.current {
        Tool::Move => moving::nudge(app, dx * step, dy * step),
        Tool::PathSelect | Tool::DirectSelect => {
            path_hit::nudge(app, (dx * step) as f32, (dy * step) as f32);
        }
        Tool::RectSelect
        | Tool::EllipseSelect
        | Tool::Lasso
        | Tool::PolyLasso
        | Tool::Wand
        | Tool::SingleRow
        | Tool::SingleColumn
        | Tool::QuickSelect
        | Tool::SelectionBrush
        | Tool::Patch
        | Tool::ContentMove
        | Tool::ObjectSelect => {
            lasso::nudge(app, dx * step, dy * step);
        }
        _ => {}
    }
}

fn is_turned(app: &PhotogonApp) -> bool {
    app.tab().is_some_and(|t| t.view.angle != 0.0)
}
