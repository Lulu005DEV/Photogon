//! Edit > Fill… (Shift+F5, Shift+Backspace), as in Photoshop: what to fill
//! the selection with, in which blend mode and how strongly.

use crate::widgets::Slider;
use egui::{ComboBox, Context, Ui};
use photogon_ai::Model;
use photogon_core::Rgba8;
use photogon_core::blend::BlendMode;
use photogon_core::paint::Onto;
use photogon_core::paint::mask::fill_mask;
use photogon_core::select::fill_with::{Paint, Style, fill};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::color_picker::color_box;
use crate::tools::spot::remove;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Contents {
    Foreground,
    Background,
    Colour,
    ContentAware,
    Pattern,
    History,
    Black,
    Gray,
    White,
}

impl Contents {
    const ALL: [(Self, &'static str); 9] = [
        (Self::Foreground, "Foreground Color"),
        (Self::Background, "Background Color"),
        (Self::Colour, "Color…"),
        (Self::ContentAware, "Content-Aware (basic)"),
        (Self::Pattern, "Pattern"),
        (Self::History, "History"),
        (Self::Black, "Black"),
        (Self::Gray, "50% Gray"),
        (Self::White, "White"),
    ];

    fn label(self) -> &'static str {
        Self::ALL.iter().find(|c| c.0 == self).map_or("", |c| c.1)
    }
}

pub struct FillDialog {
    pub contents: Contents,
    /// For "Color…".
    pub colour: Rgba8,
    pub mode: BlendMode,
    pub percent: f32,
    pub preserve: bool,
}

impl Default for FillDialog {
    fn default() -> Self {
        Self {
            contents: Contents::Foreground,
            colour: [0, 0, 0, 255],
            mode: BlendMode::Normal,
            percent: 100.0,
            preserve: false,
        }
    }
}

/// The Mode and Opacity rows Fill and Stroke share.
pub fn blending(ui: &mut Ui, salt: &str, mode: &mut BlendMode, percent: &mut f32) {
    ui.horizontal(|ui| {
        ui.label("Mode");
        ComboBox::from_id_salt(salt)
            .selected_text(mode.label())
            .show_ui(ui, |ui| {
                crate::widgets::blend_modes(ui, mode, false);
            });
    });
    ui.horizontal(|ui| {
        let label = ui.label("Opacity");
        let slider = Slider::new(percent, 0.0..=100.0)
            .suffix("%")
            .fixed_decimals(0);
        ui.add(slider).labelled_by(label.id);
    });
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut FillDialog) -> Outcome {
    let choice = frame(ctx, "Fill", "OK", |ui| {
        ui.horizontal(|ui| {
            ui.label("Contents");
            ComboBox::from_id_salt("fill-contents")
                .selected_text(d.contents.label())
                .height(320.0)
                .show_ui(ui, |ui| {
                    for (c, name) in Contents::ALL {
                        ui.selectable_value(&mut d.contents, c, name);
                    }
                });
        });
        match d.contents {
            Contents::Colour => {
                ui.horizontal(|ui| {
                    ui.label("Color");
                    color_box(ui, "Fill color", &mut d.colour);
                });
            }
            Contents::Pattern => {
                ui.horizontal(|ui| crate::tools::pattern_bar::choose(app, ui));
            }
            Contents::History => {
                let source = app.tab().map(|t| t.source_name()).unwrap_or_default();
                ui.weak(format!("From: {source} (set in the History panel)"));
            }
            Contents::ContentAware => {
                if app.model(Model::Fill).is_some() {
                    let by = &mut app.tools.options.touch.fill_by_model;
                    ui.checkbox(by, "Use the model (LaMa)")
                        .on_hover_text("Thinks up what was behind; off: pieces from around it");
                } else {
                    ui.weak("Fills the selection with texture from around it.");
                }
            }
            _ => {}
        }
        ui.add_space(6.0);
        blending(ui, "fill-mode", &mut d.mode, &mut d.percent);
        ui.checkbox(&mut d.preserve, "Preserve Transparency");
    });
    match choice {
        Some(true) => {
            run(app, ctx, d);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn colour_of(app: &PhotogonApp, d: &FillDialog) -> Option<Rgba8> {
    Some(match d.contents {
        Contents::Foreground => app.foreground,
        Contents::Background => app.background,
        Contents::Colour => d.colour,
        Contents::Black => [0, 0, 0, 255],
        Contents::Gray => [128, 128, 128, 255],
        Contents::White => [255; 4],
        _ => return None,
    })
}

fn run(app: &mut PhotogonApp, ctx: &Context, d: &FillDialog) {
    let style = Style {
        mode: d.mode,
        opacity: d.percent / 100.0,
        preserve: d.preserve,
    };
    let colour = colour_of(app, d);
    let pattern = app.patterns.tile(&app.tools.options.pattern);
    let Some(tab) = app.tab_mut() else {
        return;
    };
    // A mask takes the colour's brightness, as with the Paint Bucket.
    if let (Some(id), Some(c)) = (tab.mask_target(), colour) {
        let value = crate::tools::luma(c);
        tab.edit("Fill", |doc| fill_mask(doc, id, value, style.opacity));
        return;
    }
    let Some(id) = tab.doc.active else {
        return;
    };
    if let Some(color) = colour {
        app.record_fill(color, style.opacity, style.mode, style.preserve);
    }
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let done = match (d.contents, colour) {
        (_, Some(c)) => tab.edit("Fill", |doc| fill(doc, id, &Paint::Colour(c), style)),
        (Contents::Pattern, _) => match pattern {
            Some(tile) => tab.edit("Fill", |doc| fill(doc, id, &Paint::Pattern(&tile), style)),
            None => false,
        },
        (Contents::History, _) => match tab.source_copy() {
            Some(source) => match source.layer(id) {
                Some(layer) => tab.edit("Fill", |doc| fill(doc, id, &Paint::State(layer), style)),
                None => false,
            },
            None => false,
        },
        _ => return content_aware(app, ctx, id, style.opacity),
    };
    if !done {
        app.status = "Fill: nothing was filled. Choose a visible pixel layer.".into();
    }
}

/// Fills the selection, or the whole layer, with the state marked in the
/// History panel.
pub fn from_history(app: &mut PhotogonApp) {
    let filled = app.tab_mut().is_some_and(|tab| {
        let (Some(id), Some(source)) = (tab.doc.active, tab.source_copy()) else {
            return false;
        };
        source.layer(id).is_some_and(|layer| {
            let style = Style {
                mode: photogon_core::blend::BlendMode::Normal,
                opacity: 1.0,
                preserve: false,
            };
            tab.edit("Fill", |doc| fill(doc, id, &Paint::State(layer), style))
        })
    });
    if !filled {
        app.status = "Fill from History: nothing was filled. Choose a visible pixel layer.".into();
    }
}

/// Content-Aware runs as a job, since it can take a while on a large area.
fn content_aware(app: &mut PhotogonApp, ctx: &Context, id: photogon_core::LayerId, opacity: f32) {
    let Some(coverage) = app.tab().and_then(|t| t.doc.selection.clone()) else {
        app.status = "Content-Aware fill needs a selection: select what to replace.".into();
        return;
    };
    let by_model = app.tools.options.touch.fill_by_model;
    let kit = by_model.then(|| app.model(Model::Fill)).flatten();
    app.edit_job_notes(ctx, "Fill", move |doc| {
        remove(doc, id, &coverage, kit, Onto::plain(opacity))
    });
}
