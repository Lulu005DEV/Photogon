//! The color theme and the highlight. The theme is one for the whole program,
//! so this stands alone in its own test program.

#![allow(clippy::unwrap_used)]

mod common;

use common::{click, frames, with_document};
use egui_kittest::kittest::Queryable;
use photogon::dialogs::PrefsPage;
use photogon::theme::{self, Highlight, Shade};

#[test]
fn the_theme_and_the_highlight_change_at_once() {
    let mut h = with_document(100, 80);
    h.state_mut().open_preferences(PrefsPage::Interface);
    frames(&mut h);
    let dark = theme::panel();
    h.get_by_label("Lightest theme").click();
    frames(&mut h);
    assert_eq!(h.state().settings.look.theme, Shade::Lightest);
    assert!(theme::panel().r() > dark.r() + 100, "the panels are light");
    assert!(!h.ctx.global_style().visuals.dark_mode);
    // Orange, as in the icon, is what it begins with.
    assert_eq!(h.state().settings.look.highlight, Highlight::Ember);
    let before = theme::accent();
    h.get_by_label("Highlight Color").click();
    frames(&mut h);
    h.get_by_label("Blue").click();
    frames(&mut h);
    assert_eq!(h.state().settings.look.highlight, Highlight::Blue);
    assert_ne!(theme::accent(), before);
    click(&mut h, "Cancel");
    assert_eq!(h.state().settings.look.theme, Shade::Dark);
    assert_eq!(theme::panel(), dark, "Cancel puts the look back, too");
}
