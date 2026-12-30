//! The Color Picker's window.

use std::sync::Arc;

use super::state::{self, Open};
use egui::{
    Color32, Context, CursorIcon, Id, Key, LayerId, Modal, Modifiers, Order, PointerButton,
    Response, Sense, Ui, WidgetInfo, pos2, vec2,
};
use photogon_core::cms::{PrintColors, Profile, ProofSetup, default_proof};
use photogon_core::mode::ColorMode;

use super::{field, numbers, signs, typed};
use crate::app::PhotogonApp;
use crate::panels::recent_colors;
use crate::theme;

/// Draws the picker if it is open. Called last, so it is over every dialog.
pub fn show(app: &mut PhotogonApp, ctx: &Context) {
    let Some(mut open) = state::load(ctx) else {
        return;
    };
    if open.finished(ctx) {
        close(app, ctx, open.interrupts);
        return;
    }
    if !open.begun {
        open.begun = true;
        open.interrupts = app.tab().is_some_and(|t| t.gesture_start().is_some());
        open.print = print_colors(app);
        let doc = app.tab().map(|t| &t.doc);
        open.press = doc
            .filter(|d| d.info.mode == ColorMode::Cmyk)
            .and_then(|d| typed::press_of(Some(d)));
    }
    let screen = ctx.content_rect();
    let size = vec2(630.0, 412.0);
    let at = open.kept.at.unwrap_or_else(|| {
        // Beside the middle, so a dialog it was opened from can be seen.
        pos2(
            screen.center().x - size.x / 2.0,
            screen.center().y - size.y / 2.0,
        )
    });
    let most = (screen.max - size).max(screen.min);
    let at = at.clamp(screen.min, most);
    let area = Modal::default_area(Id::unique("color-picker"))
        .anchor(egui::Align2::LEFT_TOP, at - screen.min);
    // A dialog that was just clicked would otherwise lie over it.
    if !open.listing {
        ctx.move_to_top(LayerId::new(Order::Foreground, Id::unique("color-picker")));
    }
    let mut choice = None;
    let modal = Modal::new(Id::unique("color-picker"))
        .area(area)
        .backdrop_color(Color32::TRANSPARENT)
        .show(ctx, |ui| {
            title(ui, &mut open, at);
            ui.add_space(6.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    let inner = ui.horizontal_top(|ui| {
                        field::square(ui, &mut open);
                        field::slider(ui, &mut open);
                    });
                    ui.set_max_width(inner.response.rect.width());
                    let recent = &app.settings.recent_colors;
                    if let Some(c) = recent_colors::rows(ui, recent, 2) {
                        open.take(c);
                    }
                });
                ui.vertical(|ui| choice = right_side(app, ui, &mut open));
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .checkbox(&mut open.kept.web_only, "Only Web Colors")
                    .changed()
                    && open.kept.web_only
                {
                    open.touch();
                }
                ui.weak("Click the picture to take a color from it.");
            });
        });
    sample(app, ctx, &modal.backdrop_response, &mut open);
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
        choice = Some(true);
    }
    if modal.is_top_modal && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        choice = Some(false);
    }
    match choice {
        Some(true) => {
            let color = open.shade.color();
            if color != open.old {
                recent_colors::remember(&mut app.settings.recent_colors, color);
            }
            open.closing = true;
        }
        Some(false) => {
            // The document goes back to how it was before the first color.
            if !open.interrupts
                && let Some(tab) = app.tab_mut()
            {
                tab.cancel_gesture();
            }
            open.undo();
            open.closing = true;
        }
        None => {}
    }
    if open.closing {
        ctx.request_repaint();
    }
    state::store(ctx, Some(open));
}

/// Everything done while it was open becomes one step in the History, or part
/// of what was half done before it.
fn close(app: &mut PhotogonApp, ctx: &Context, interrupts: bool) {
    state::store(ctx, None);
    if !interrupts
        && app.tools.text.is_none()
        && let Some(tab) = app.tab_mut()
    {
        tab.finish_gesture();
    }
}

fn print_colors(app: &PhotogonApp) -> Option<Arc<PrintColors>> {
    let (profile, proof) = match app.tab() {
        Some(tab) if tab.doc.info.mode == ColorMode::Cmyk => {
            let own = tab.doc.press_profile();
            let proof = default_proof();
            let profile = own.unwrap_or(proof.profile);
            (Profile::srgb(), ProofSetup { profile, ..proof })
        }
        Some(tab) => (tab.doc.profile(), tab.proof.proof.clone()),
        None => (Profile::srgb(), default_proof()),
    };
    PrintColors::new(&profile, &proof).ok().map(Arc::new)
}

/// The heading, which also drags the window about.
fn title(ui: &mut Ui, open: &mut Open, at: egui::Pos2) {
    let size = vec2(ui.available_width().min(596.0), 22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::drag());
    let text = format!("Color Picker ({})", open.title);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, &text));
    let font = egui::TextStyle::Heading.resolve(ui.style());
    let left = egui::Align2::LEFT_CENTER;
    ui.painter()
        .text(rect.left_center(), left, text, font, theme::text());
    if response.dragged() {
        open.kept.at = Some(at + response.drag_delta());
    }
}

/// The swatches with their warnings, the buttons, and the numbers under them.
fn right_side(app: &mut PhotogonApp, ui: &mut Ui, open: &mut Open) -> Option<bool> {
    let mut choice = None;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| signs::swatches(ui, open));
        ui.vertical(|ui| {
            ui.set_width(34.0);
            signs::warnings(ui, open);
        });
        ui.vertical(|ui| {
            let wide = vec2(126.0, 24.0);
            if ui.add_sized(wide, egui::Button::new("OK")).clicked() {
                choice = Some(true);
            }
            if ui.add_sized(wide, egui::Button::new("Cancel")).clicked() {
                choice = Some(false);
            }
            let add = egui::Button::new("Add to Swatches");
            if ui.add_sized(wide, add).clicked() {
                let c = open.shade.color();
                let saved = app.swatches.add([c[0], c[1], c[2], 255], "");
                open.note = saved.unwrap_or_else(|| "Added to Swatches.".into());
            }
            if !open.note.is_empty() {
                ui.weak(&open.note);
            }
        });
    });
    ui.add_space(8.0);
    numbers::show(ui, open);
    choice
}

/// Clicking or dragging on the picture takes the color there.
fn sample(app: &PhotogonApp, ctx: &Context, behind: &Response, open: &mut Open) {
    let Some(at) = ctx.input(|i| i.pointer.latest_pos()) else {
        return;
    };
    let over_dialog =
        app.dialog.is_some() && crate::dialogs::dialog_rect(ctx).is_some_and(|r| r.contains(at));
    let Some(tab) = app
        .tab()
        .filter(|t| !over_dialog && t.view.area.contains(at))
    else {
        return;
    };
    if behind.hovered() || behind.is_pointer_button_down_on() {
        ctx.set_cursor_icon(CursorIcon::Crosshair);
    }
    let taking = behind.is_pointer_button_down_on() || behind.clicked_by(PointerButton::Primary);
    if !taking {
        return;
    }
    let p = tab.view.to_doc(at);
    let o = &app.tools.options;
    let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
    if let Some(c) = typed::sampled(&tab.doc, (x, y), o.sample_size, o.sample_scope) {
        open.take(c);
    }
}
