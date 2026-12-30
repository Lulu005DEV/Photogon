//! Lets a menu command open a panel section.

use egui::{Context, Id};

fn key() -> Id {
    Id::NULL.with("reveal-panel")
}

/// Asks for the section with this title to be opened.
pub fn request(ctx: &Context, title: &str) {
    ctx.data_mut(|d| d.insert_temp(key(), title.to_owned()));
}

/// Whether the section with this title was asked for. True once.
pub fn wanted(ctx: &Context, title: &str) -> bool {
    let asked = ctx.data(|d| d.get_temp::<String>(key())).as_deref() == Some(title);
    if asked {
        ctx.data_mut(|d| d.remove::<String>(key()));
    }
    asked
}

/// The title of the section that was asked for, once.
pub fn take(ctx: &Context) -> Option<String> {
    let asked = ctx.data(|d| d.get_temp::<String>(key()));
    if asked.is_some() {
        ctx.data_mut(|d| d.remove::<String>(key()));
    }
    asked
}
