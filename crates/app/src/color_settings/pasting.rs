//! Pasting into a picture with another profile: the same colors, or the same
//! numbers.

use egui::Context;
use photogon_core::mode::ColorMode;
use photogon_core::select::pixels::Clip;

use super::Policy;
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::dialogs::{Dialog, Outcome, frame_sized};

/// The question of Ask When Pasting, for a Paste command that waits for it.
pub struct PasteQuestion {
    command: Command,
    /// Keep the numbers and let the colors change.
    numbers: bool,
}

impl PhotogonApp {
    /// The clip with the colors or the numbers it should have in the picture
    /// in front. `None` while that is being asked.
    pub(crate) fn clip_for_picture(&mut self, command: Command, clip: Clip) -> Option<Clip> {
        let answer = self.paste_numbers.take();
        let doc = &self.tab()?.doc;
        if !clip.differs(doc) {
            return Some(clip);
        }
        let set = &self.settings.color;
        let which = match doc.info.mode {
            ColorMode::Cmyk => 1,
            ColorMode::Gray => 2,
            _ => 0,
        };
        // Inks are only turned into others when that is asked for.
        let usual = match set.policies[which] {
            Policy::Off => true,
            Policy::Preserve => which == 1,
            Policy::Convert => false,
        };
        if answer.is_none() && set.ask_paste {
            self.dialog = Some(Dialog::PasteQuestion(Box::new(PasteQuestion {
                command,
                numbers: usual,
            })));
            return None;
        }
        Some(clip.for_profile_of(doc, answer.unwrap_or(usual)))
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, question: &mut PasteQuestion) -> Outcome {
    let done = frame_sized(ctx, "Paste Profile Mismatch", "OK", 400.0, |ui| {
        ui.label("What you copied has another color profile than this picture.");
        ui.add_space(6.0);
        let numbers = &mut question.numbers;
        ui.radio_value(numbers, false, "Convert (the colors look the same)");
        ui.radio_value(numbers, true, "Don't convert (the numbers stay the same)");
    });
    match done {
        Some(true) => {
            app.paste_numbers = Some(question.numbers);
            app.run(ctx, question.command);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
