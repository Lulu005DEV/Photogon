//! Cut, copy, clear and fill. Pasting is in `paste.rs`.

use egui::Context;
use photogon_core::paint::mask::fill_mask;
use photogon_core::select::fill_with::{Paint, Style, fill};
use photogon_core::select::{self, pixels};
use photogon_core::transform::crop;

use super::Command;
use super::paste::color_image;
use crate::app::PhotogonApp;
use crate::tools::luma;

impl PhotogonApp {
    /// Copies the selected pixels here and to the system clipboard.
    fn copy_selection(&mut self, ctx: &Context) -> bool {
        match self.tab().and_then(|t| pixels::copy(&t.doc)) {
            Some(clip) => {
                ctx.copy_image(color_image(&clip));
                self.clipboard = Some(clip);
                true
            }
            None => {
                self.notice("There are no pixels to copy here.");
                false
            }
        }
    }

    pub(super) fn run_edit_command(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        let (foreground, background) = (self.foreground, self.background);
        if matches!(command, C::Copy | C::Cut) && !self.copy_selection(ctx) {
            return;
        }
        let on_mask = self.tab().is_some_and(|t| t.mask_target().is_some());
        let color = match command {
            C::FillForeground | C::FillForegroundKeep => Some(foreground),
            C::FillBackground | C::FillBackgroundKeep => Some(background),
            _ => None,
        };
        if let Some(color) = color.filter(|_| !on_mask)
            && super::recolor_layer::recolor(self, color)
        {
            return;
        }
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let active = tab.doc.active;
        // Fill and Clear act on the mask while it is being edited.
        let masked = tab.mask_target();
        if let Some(id) = masked
            && matches!(
                command,
                C::FillForeground
                    | C::FillBackground
                    | C::FillForegroundKeep
                    | C::FillBackgroundKeep
                    | C::Clear
            )
        {
            let value = luma(match command {
                C::FillForeground | C::FillForegroundKeep => foreground,
                _ => background,
            });
            tab.edit("Fill", |doc| fill_mask(doc, id, value, 1.0));
            return;
        }
        if let Some(color) = color {
            let preserve = matches!(command, C::FillForegroundKeep | C::FillBackgroundKeep);
            self.record_fill(color, 1.0, Default::default(), preserve);
        }
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let blocked = match command {
            C::Cut | C::Clear => active.is_some_and(|id| {
                let label = if command == C::Cut {
                    "Cut Pixels"
                } else {
                    "Clear"
                };
                !tab.edit(label, |doc| pixels::clear(doc, id))
            }),
            C::FillForeground | C::FillBackground => active.is_some_and(|id| {
                let color = if command == C::FillForeground {
                    foreground
                } else {
                    background
                };
                !tab.edit("Fill", |doc| pixels::fill(doc, id, color))
            }),
            // Alt+Shift+Backspace and Ctrl+Shift+Backspace keep transparency.
            C::FillForegroundKeep | C::FillBackgroundKeep => active.is_some_and(|id| {
                let color = if command == C::FillForegroundKeep {
                    foreground
                } else {
                    background
                };
                let style = Style {
                    preserve: true,
                    ..Style::default()
                };
                !tab.edit("Fill", |doc| fill(doc, id, &Paint::Colour(color), style))
            }),
            C::CropToSelection => {
                if let Some(rect) = select::bounds(&tab.doc) {
                    tab.edit("Crop", |doc| {
                        select::deselect(doc);
                        crop(doc, rect, true)
                    });
                    // The zoom stays, and so does the picture on screen.
                    let from = egui::vec2(rect.x as f32, rect.y as f32);
                    let size = egui::vec2(rect.w as f32, rect.h as f32);
                    let inside = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                    let at = inside.clamp(tab.view.center - from);
                    tab.view.look_at = Some(((rect.w as u32, rect.h as u32), at));
                }
                false
            }
            _ => false,
        };
        if blocked {
            self.cannot_paint("command");
        }
    }
}
