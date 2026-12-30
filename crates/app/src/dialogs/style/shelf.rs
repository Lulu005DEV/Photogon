//! The contours you keep, handed to the pages of the style window and back.

use egui::{Context, Id};
use photogon_core::io::contours::Named;

/// What the contour editor wants done outside of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Load,
    /// All that are kept, to a file.
    Save,
}

#[derive(Clone, Default)]
pub struct Shelf {
    pub kept: Vec<Named>,
    pub ask: Option<Ask>,
}

fn key() -> Id {
    Id::unique("photogon-contour-shelf")
}

impl Shelf {
    pub fn put(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(key(), self));
    }

    pub fn of(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp(key())).unwrap_or_default()
    }

    /// Keeps a contour, in place of one with the same name.
    pub fn keep(&mut self, new: Named) {
        self.kept.retain(|c| c.0 != new.0);
        self.kept.push(new);
        self.kept.sort_by_key(|c| c.0.to_lowercase());
    }
}
