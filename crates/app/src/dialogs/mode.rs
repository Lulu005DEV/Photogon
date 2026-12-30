//! The options that Indexed, Bitmap and Duotone conversions ask for.

use crate::widgets::Slider;
use egui::{Context, Ui};
use photogon_core::mode::{BitmapMethod, ColorMode, Duotone, ModeRequest, PaletteKind};

use super::{Outcome, duotone, frame};
use crate::app::PhotogonApp;

pub enum ModeDialog {
    Indexed {
        colors: usize,
        kind: PaletteKind,
        dither: bool,
    },
    Bitmap {
        method: BitmapChoice,
        level: f32,
    },
    Duotone(Duotone),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BitmapChoice {
    Threshold,
    Pattern,
    Diffusion,
}

impl BitmapChoice {
    fn label(self) -> &'static str {
        match self {
            Self::Threshold => "50% threshold",
            Self::Pattern => "Pattern dither",
            Self::Diffusion => "Diffusion dither",
        }
    }
}

impl ModeDialog {
    pub fn indexed() -> Self {
        Self::Indexed {
            colors: 256,
            kind: PaletteKind::Adaptive,
            dither: true,
        }
    }

    pub fn bitmap() -> Self {
        Self::Bitmap {
            method: BitmapChoice::Diffusion,
            level: 0.5,
        }
    }

    /// Starts from the inks the document already has.
    pub fn duotone(current: &ColorMode) -> Self {
        match current {
            ColorMode::Duotone(d) => Self::Duotone(d.clone()),
            _ => Self::Duotone(Duotone::default()),
        }
    }

    fn title(&self) -> &'static str {
        match self {
            Self::Indexed { .. } => "Indexed color",
            Self::Bitmap { .. } => "Bitmap",
            Self::Duotone(_) => "Duotone options",
        }
    }

    fn request(&self) -> ModeRequest {
        match self {
            Self::Indexed {
                colors,
                kind,
                dither,
            } => ModeRequest::Indexed {
                colors: *colors,
                kind: *kind,
                dither: *dither,
            },
            Self::Bitmap { method, level } => ModeRequest::Bitmap(match method {
                BitmapChoice::Threshold => BitmapMethod::Threshold(*level),
                BitmapChoice::Pattern => BitmapMethod::Pattern,
                BitmapChoice::Diffusion => BitmapMethod::Diffusion,
            }),
            Self::Duotone(d) => ModeRequest::Duotone(d.clone()),
        }
    }

    fn body(&mut self, ui: &mut Ui) {
        match self {
            Self::Indexed {
                colors,
                kind,
                dither,
            } => {
                ui.weak(
                    "The layers are flattened and the picture is limited to a table of colors.",
                );
                crate::widgets::ComboBox::from_label("Palette")
                    .selected_text(kind.label())
                    .show_ui(ui, |ui| {
                        for k in PaletteKind::ALL {
                            ui.selectable_value(kind, k, k.label());
                        }
                    });
                if *kind != PaletteKind::Web {
                    ui.add(Slider::new(colors, 2..=256).text("Colors"));
                }
                ui.checkbox(dither, "Dither (diffusion)");
            }
            Self::Bitmap { method, level } => {
                ui.weak("The layers are flattened and the picture becomes black and white only.");
                crate::widgets::ComboBox::from_label("Method")
                    .selected_text(method.label())
                    .show_ui(ui, |ui| {
                        for m in [
                            BitmapChoice::Threshold,
                            BitmapChoice::Pattern,
                            BitmapChoice::Diffusion,
                        ] {
                            ui.selectable_value(method, m, m.label());
                        }
                    });
                if *method == BitmapChoice::Threshold {
                    ui.add(Slider::new(level, 0.05..=0.95).text("Threshold"));
                }
            }
            Self::Duotone(d) => duotone::body(ui, d),
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut ModeDialog) -> Outcome {
    match frame(ctx, dialog.title(), "OK", |ui| dialog.body(ui)) {
        Some(true) => {
            let request = dialog.request();
            app.convert_mode(ctx, request);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
