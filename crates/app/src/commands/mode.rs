//! Image > Mode: bit depth, and the colour mode of the document.

use photogon_core::filter::Filter;
use photogon_core::filter::fx::FxKind;
use photogon_core::mode::{ColorMode, ModeRequest};
use photogon_core::{Depth, Document};

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, Effect, EffectDialog, MergeFirst, ModeDialog, merge_all};

/// The depth a Mode command converts to.
pub fn depth_of(command: Command) -> Option<Depth> {
    match command {
        Command::ModeEight => Some(Depth::Eight),
        Command::ModeSixteen => Some(Depth::Sixteen),
        Command::ModeFloat => Some(Depth::Float),
        _ => None,
    }
}

/// The name of the step in the history.
fn depth_label(depth: Depth) -> &'static str {
    match depth {
        Depth::Eight => "Convert to 8 Bits/Channel",
        Depth::Sixteen => "Convert to 16 Bits/Channel",
        Depth::Float => "Convert to 32 Bits/Channel",
    }
}

impl PhotogonApp {
    pub(super) fn run_mode_command(&mut self, ctx: &egui::Context, command: Command) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        if command == Command::LinearLight {
            tab.edit(command.label(), |doc| doc.become_light());
            self.status = "Layers now mix as light does, and highlights are not clipped".into();
            return;
        }
        let depth = depth_of(command);
        if depth.is_some_and(|d| d != tab.doc.depth) {
            self.ask_or_change(ctx, command);
        }
    }

    /// With several layers it first asks whether to merge them.
    fn ask_or_change(&mut self, ctx: &egui::Context, command: Command) {
        if self.tab().is_some_and(|t| t.doc.layer_count() > 1) {
            self.dialog = Some(Dialog::MergeFirst(MergeFirst(command)));
        } else {
            self.change_mode(ctx, command, false);
        }
    }

    /// Changes the bit depth or the color mode.
    pub fn change_mode(&mut self, ctx: &egui::Context, command: Command, merge: bool) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let Some(depth) = depth_of(command) else {
            if let Some((label, request)) = direct_request(command) {
                self.convert_mode_as(ctx, label, request, merge);
            }
            return;
        };
        let from = tab.doc.depth;
        if from == Depth::Float && (merge || tab.doc.layer_count() == 1) {
            return self.tone_down(depth);
        }
        tab.edit(depth_label(depth), |doc| {
            if merge {
                merge_all(doc);
            }
            doc.set_depth(depth);
        });
        if from == Depth::Float {
            self.status = format!(
                "Converted to {} bits. What was brighter than white is white now.",
                depth.bits()
            );
        }
    }

    /// Fewer bits cannot hold all the light of a 32-bit picture: HDR Toning
    /// says what becomes of it.
    fn tone_down(&mut self, depth: Depth) {
        if !self.begin_preview() {
            return;
        }
        let fx = super::fx::new_fx(FxKind::HdrToning, self.foreground, self.background);
        let effect = Effect::Filter(Filter::Fx(fx));
        let mut dialog = EffectDialog::new("HDR Toning", effect, None);
        dialog.then = Some((depth, depth_label(depth)));
        dialog.flat = self.preview.as_ref().map(|p| {
            let mut flat = p.base.clone();
            merge_all(&mut flat);
            Box::new(flat)
        });
        self.dialog = Some(Dialog::Effect(Box::new(dialog)));
    }
}

/// The request a colour-mode command makes directly, without a dialog.
fn direct_request(command: Command) -> Option<(&'static str, ModeRequest)> {
    Some(match command {
        Command::ModeRgb => ("Convert to RGB Color", ModeRequest::Rgb),
        Command::ModeGray => ("Convert to Grayscale", ModeRequest::Gray),
        Command::ModeLab => ("Convert to Lab Color", ModeRequest::Lab),
        Command::ModeCmyk => ("Convert to CMYK Color", ModeRequest::Cmyk),
        Command::ModeMultichannel => ("Convert to Multichannel", ModeRequest::Multichannel),
        _ => return None,
    })
}

/// Whether a picture can go straight to this mode. Bitmap and Duotone are
/// made from Grayscale, and a table of colors from 8 bits of gray or RGB.
pub fn reachable(command: Command, doc: &Document) -> bool {
    let (mode, eight) = (&doc.info.mode, doc.depth == Depth::Eight);
    let other = mode_of(command).is_none_or(|to| !mode.same_kind(&to));
    match command {
        Command::ModeBitmap | Command::ModeDuotone if matches!(mode, ColorMode::Duotone(_)) => true,
        Command::ModeBitmap => matches!(mode, ColorMode::Gray),
        Command::ModeDuotone => eight && matches!(mode, ColorMode::Gray),
        Command::ModeIndexed => eight && matches!(mode, ColorMode::Gray | ColorMode::Rgb),
        // Two values are gray before they are anything else.
        _ if matches!(mode, ColorMode::Bitmap) => command == Command::ModeGray,
        _ => other,
    }
}

/// The mode a command converts to, for greying out the current one.
pub fn mode_of(command: Command) -> Option<ColorMode> {
    Some(match command {
        Command::ModeRgb => ColorMode::Rgb,
        Command::ModeGray => ColorMode::Gray,
        Command::ModeBitmap => ColorMode::Bitmap,
        Command::ModeLab => ColorMode::Lab,
        Command::ModeCmyk => ColorMode::Cmyk,
        Command::ModeMultichannel => ColorMode::Multichannel,
        _ => return None,
    })
}

impl PhotogonApp {
    pub(super) fn run_color_mode_command(&mut self, ctx: &egui::Context, command: Command) {
        if let Some((label, request)) = direct_request(command) {
            // Multichannel has no layers, so they are merged in any case.
            if request == ModeRequest::Multichannel {
                self.convert_mode_as(ctx, label, request, false);
            } else {
                self.ask_or_change(ctx, command);
            }
            return;
        }
        let Some(tab) = self.tab() else {
            return;
        };
        let dialog = match command {
            Command::ModeIndexed => ModeDialog::indexed(),
            Command::ModeBitmap => ModeDialog::bitmap(),
            _ => ModeDialog::duotone(&tab.doc.info.mode),
        };
        self.dialog = Some(Dialog::Mode(dialog));
    }

    /// Converts the document as one undo step, off the UI thread.
    pub fn convert_mode(&mut self, ctx: &egui::Context, request: ModeRequest) {
        let label = match request {
            ModeRequest::Indexed { .. } => "Convert to Indexed Color",
            ModeRequest::Bitmap(_) => "Convert to Bitmap",
            _ => "Convert to Duotone",
        };
        self.convert_mode_as(ctx, label, request, false);
    }

    fn convert_mode_as(
        &mut self,
        ctx: &egui::Context,
        label: &'static str,
        request: ModeRequest,
        merge: bool,
    ) {
        self.edit_job_notes(ctx, label, move |doc| {
            if merge {
                merge_all(doc);
            }
            match doc.convert_mode(&request) {
                Ok(notes) => Some(notes),
                Err(error) => Some(vec![error.to_string()]),
            }
        });
    }
}

impl PhotogonApp {
    /// Keeps the painting colours valid for the document's colour mode (gray
    /// in Grayscale, a table colour in Indexed, and so on).
    pub fn conform_colours(&mut self) {
        let Some(tab) = self.tabs.get(self.current) else {
            return;
        };
        let mode = &tab.doc.info.mode;
        if matches!(mode, ColorMode::Rgb | ColorMode::Lab | ColorMode::Cmyk) {
            return;
        }
        let (fg, bg) = (mode.conform(self.foreground), mode.conform(self.background));
        if fg != self.foreground {
            self.foreground = fg;
        }
        if bg != self.background {
            self.background = bg;
        }
    }
}
