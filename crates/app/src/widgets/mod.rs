//! The controls every panel and window shares: a slider and a drop-down list
//! with their names in front.

mod blend_menu;
mod busy;
mod combo;
mod drop_number;
mod first_field;
mod picture_tile;
mod rail;
mod slide;

pub use blend_menu::{blend_modes, notice, paint_modes, picture_mode};
pub use busy::{busy, busy_in};
pub use combo::ComboBox;
pub use drop_number::drop_number;
pub use first_field::{Keyboard, offer as offer_first, space_is_free};
pub use picture_tile::picture_tile;
pub use slide::Slider;

use egui::{Align, Layout, Response, Ui, vec2};

/// The width of the column of names in front of the controls of a window.
const NAMES: f32 = 104.0;

/// Room a slider and its number need beside a name.
const CONTROL: f32 = 170.0;

/// Draws `name`, in a column as wide as its neighbours' where the controls
/// stand under each other, or as wide as the name in a row.
fn name_first(ui: &mut Ui, name: &str, column: bool) -> Response {
    if !column {
        return ui.label(name);
    }
    let height = ui.spacing().interact_size.y;
    let label = egui::Label::new(name).extend();
    let start = ui.cursor().min.x;
    let response = ui
        .allocate_ui_with_layout(
            vec2(NAMES, height),
            Layout::left_to_right(Align::Center),
            |ui| ui.add(label),
        )
        .inner;
    let used = ui.cursor().min.x - start;
    ui.add_space((NAMES - used + ui.spacing().item_spacing.x).max(0.0));
    response
}

/// A sentence that explains something, behind a small mark: it shows while
/// the pointer is over it.
pub fn hint(ui: &mut Ui, text: &str) -> Response {
    let mark = egui::RichText::new("ℹ").color(crate::theme::text_dim());
    let response = ui.add(egui::Label::new(mark).sense(egui::Sense::hover()));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    response.on_hover_text(crate::settings::keys(text))
}
