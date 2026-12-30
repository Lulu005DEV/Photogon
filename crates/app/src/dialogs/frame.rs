//! The standard shape of a dialog: heading, body, confirm and cancel.

use egui::{Context, Id, Key, Modal, ModalResponse, Modifiers, Rect, Ui};

use crate::widgets::Keyboard;

/// Whether a dialog stays open after this frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Keep,
    Close,
}

const BUTTON: egui::Vec2 = egui::vec2(80.0, 24.0);
const GAP: f32 = 14.0;

/// A heading, the body, and the standard confirm and cancel buttons at the
/// right of it.
/// Returns `Some(true)` on confirm and `Some(false)` on cancel or Escape.
pub fn frame(
    ctx: &Context,
    title: &str,
    confirm: &str,
    body: impl FnOnce(&mut Ui),
) -> Option<bool> {
    frame_sized(ctx, title, confirm, 320.0, body)
}

/// Like `frame`, with a chosen width for dialogs that hold a picture.
pub fn frame_sized(
    ctx: &Context,
    title: &str,
    confirm: &str,
    width: f32,
    body: impl FnOnce(&mut Ui),
) -> Option<bool> {
    let mut choice = None;
    let keyboard = Keyboard::start(ctx, title);
    let modal = Modal::new(Id::unique("dialog")).show(ctx, |ui| {
        ui.heading(title);
        ui.add_space(8.0);
        choice = beside(ui, width, confirm, body);
    });
    note_rect(ctx, modal.response.rect);
    keyboard.hold(ctx, None);
    // Enter accepts and Esc cancels.
    // While the Color Picker is over the dialog, Enter is the picker's.
    if !crate::color_picker::is_open(ctx)
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
    {
        choice = Some(true);
    }
    if given_up(&modal) {
        choice = Some(false);
    }
    choice
}

/// The body, `width` wide, with the confirm and cancel buttons in a column
/// at its right.
pub fn beside(ui: &mut Ui, width: f32, confirm: &str, body: impl FnOnce(&mut Ui)) -> Option<bool> {
    ui.set_width(width + GAP + BUTTON.x);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.set_width(width);
            body(ui);
        });
        ui.add_space(GAP);
        ui.vertical(|ui| choice(ui, confirm)).inner
    })
    .inner
}

/// A window that leaves the canvas free, for what is picked there. Enter
/// accepts and Escape cancels.
pub fn beside_canvas(
    ctx: &Context,
    title: &str,
    width: f32,
    body: impl FnOnce(&mut Ui),
) -> Option<bool> {
    let mut choice = None;
    let keyboard = Keyboard::start(ctx, title);
    let window = egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .default_pos(egui::pos2(90.0, 90.0))
        .show(ctx, |ui| choice = beside(ui, width, "OK", body));
    let layer = window.map(|w| w.response.layer_id);
    keyboard.answer(ctx, layer).or(choice)
}

/// The confirm button with Cancel under it. `Some` once one was pressed.
pub fn choice(ui: &mut Ui, confirm: &str) -> Option<bool> {
    let button = |text| egui::Button::new(text).min_size(BUTTON);
    let yes = ui.add(button(confirm)).clicked();
    let no = ui.add(button("Cancel")).clicked();
    (yes || no).then_some(yes)
}

/// Buttons in a row at the right end of a window's last line. The first one
/// drawn is the rightmost.
pub fn last_line<R>(ui: &mut Ui, buttons: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(10.0);
    let size = egui::vec2(ui.available_width(), BUTTON.y);
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, buttons).inner
}

/// A modal window with no confirm button of its own, for dialogs that hold
/// text boxes or run for a while: Enter does nothing here, so it cannot start
/// anything by accident. Returns true when Esc was pressed.
pub fn modal(ctx: &Context, width: f32, body: impl FnOnce(&mut Ui)) -> bool {
    let modal = Modal::new(Id::unique("dialog")).show(ctx, |ui| {
        ui.set_width(width);
        body(ui);
    });
    note_rect(ctx, modal.response.rect);
    given_up(&modal)
}

/// Whether Escape was pressed for this window. A click beside a window does
/// nothing, so what was set there is not lost by accident.
pub fn given_up<T>(modal: &ModalResponse<T>) -> bool {
    let escape = |i: &mut egui::InputState| i.consume_key(Modifiers::NONE, Key::Escape);
    let on_top = modal.is_top_modal && !modal.any_popup_open;
    modal.response.should_close() || (on_top && modal.response.ctx.input_mut(escape))
}

fn rect_key() -> Id {
    Id::unique("photogon-dialog-rect")
}

/// Remembers where the dialog is, for what is drawn over it.
pub fn note_rect(ctx: &Context, rect: Rect) {
    ctx.data_mut(|d| d.insert_temp(rect_key(), rect));
}

/// Where the dialog on screen is, if there is one.
pub fn dialog_rect(ctx: &Context) -> Option<Rect> {
    ctx.data(|d| d.get_temp(rect_key()))
}
