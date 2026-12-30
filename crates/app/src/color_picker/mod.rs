//! The Color Picker: one dialog behind every color box in the app.

mod dialog;
mod field;
mod numbers;
mod shade;
mod signs;
mod state;
mod swatch;
pub mod typed;

pub use dialog::show;
pub use state::{deliver, is_open, open, open_for_new};
pub use swatch::{color_box, fill as paint_color, popup, rgb_box, solid_box, unit_box};
