//! The Styles panel: layer styles as swatches. Clicking one gives it to the
//! selected layers.

use egui::{ColorImage, Image, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, vec2};
use photogon_core::composite::flatten;
use photogon_core::doc::LayerEffects;
use photogon_core::fill::Pattern;
use photogon_core::{Document, IRect, Layer};

use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::dialogs::NameFor;
use crate::icons::{self, Icon};
use crate::settings::styles::{StylePreset, builtin};
use crate::theme;

const CELL: f32 = 46.0;
/// The picture is drawn at this size and shown at half of it.
const PIXELS: i32 = 92;

/// What the panel remembers between frames.
#[derive(Default)]
pub struct StylesPanel {
    pub chosen: Option<String>,
    pictures: Vec<(StylePreset, TextureHandle)>,
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let style = choose(app, ui);
    ui.separator();
    footer(app, ui);
    if let Some(style) = style {
        app.give_style(&style);
    }
}

/// The same swatches for the Layer Style window: gives back the one clicked.
pub fn choose(app: &mut PhotogonApp, ui: &mut Ui) -> Option<LayerEffects> {
    let mut act = None;
    ui.weak("Starter Styles");
    grid(app, ui, &builtin(), &mut act);
    let own = app.settings.style_presets.clone();
    if !own.is_empty() {
        ui.add_space(4.0);
        ui.weak("My Styles");
        grid(app, ui, &own, &mut act);
    }
    act.map(|preset| {
        let effects = app.bring_style(&preset);
        app.workspace.styles.chosen = Some(preset.name);
        effects
    })
}

fn grid(app: &mut PhotogonApp, ui: &mut Ui, list: &[StylePreset], act: &mut Option<StylePreset>) {
    let mut remove = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        ui.horizontal_wrapped(|ui| {
            for preset in list {
                let texture = picture(app, ui, preset);
                let (rect, response) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::click());
                let name = format!("Style {}", preset.name);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                Image::new((texture.id(), rect.size())).paint_at(ui, rect);
                let chosen = app.workspace.styles.chosen.as_ref() == Some(&preset.name);
                let edge = if chosen || response.hovered() {
                    Stroke::new(1.5, theme::accent())
                } else {
                    Stroke::new(1.0, theme::border())
                };
                ui.painter()
                    .rect_stroke(rect, 2.0, edge, StrokeKind::Inside);
                let response = response.on_hover_text(&preset.name);
                if response.clicked() {
                    *act = Some(preset.clone());
                }
                let mine = app.settings.style_presets.iter().any(|p| p == preset);
                if mine {
                    response.context_menu(|ui| {
                        if ui.button("Delete Style").clicked() {
                            remove = Some(preset.name.clone());
                            ui.close();
                        }
                    });
                }
            }
        });
    });
    if let Some(name) = remove {
        delete(app, &name);
    }
}

pub fn delete(app: &mut PhotogonApp, name: &str) {
    app.settings.style_presets.retain(|p| p.name != name);
    app.workspace.styles.chosen = None;
    app.status = format!("Style {name} deleted.");
}

/// The chosen style, if it is one of yours.
pub fn mine(app: &PhotogonApp) -> Option<String> {
    let chosen = app.workspace.styles.chosen.clone()?;
    let own = app.settings.style_presets.iter().any(|p| p.name == chosen);
    own.then_some(chosen)
}

/// A gray square with the style on it, and the patterns it uses.
pub fn sample(style: &LayerEffects, patterns: Vec<Pattern>) -> ColorImage {
    let size = PIXELS as usize;
    let mut doc = Document::new(size as u32, size as u32, Some([92, 96, 104, 255]));
    let mut layer = Layer::raster(doc.allocate_id(), "Swatch");
    let side = PIXELS - 40;
    let gray = vec![[168, 172, 180, 255]; (side * side) as usize];
    layer.write_canvas8(IRect::new(20, 20, side, side), &gray);
    layer.props.effects = style.clone();
    doc.extras.patterns = patterns;
    doc.insert_top(layer);
    ColorImage::from_rgba_unmultiplied([size, size], &flatten(&doc).concat())
}

/// The kept picture of a preset.
fn picture(app: &mut PhotogonApp, ui: &Ui, preset: &StylePreset) -> TextureHandle {
    let kept = &mut app.workspace.styles.pictures;
    if let Some((_, texture)) = kept.iter().find(|(p, _)| p == preset) {
        return texture.clone();
    }
    let patterns = app.style_tiles(preset);
    let kept = &mut app.workspace.styles.pictures;
    let image = sample(&preset.effects, patterns);
    let texture = ui
        .ctx()
        .load_texture("style", image, TextureOptions::LINEAR);
    kept.retain(|(p, _)| p.name != preset.name);
    kept.push((preset.clone(), texture.clone()));
    texture
}

fn footer(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        ui.add_enabled_ui(Command::ClearStyle.enabled(app), |ui| {
            if icons::button(ui, Icon::Close, "Clear Style", false, 24.0).clicked() {
                app.run(&ctx, Command::ClearStyle);
            }
        });
        ui.add_enabled_ui(has_style(app), |ui| {
            let tip = "New Style…";
            if icons::button(ui, Icon::Plus, tip, false, 24.0).clicked() {
                app.ask_name(NameFor::Style, "");
            }
        });
        let own = mine(app);
        ui.add_enabled_ui(own.is_some(), |ui| {
            if icons::button(ui, Icon::Trash, "Delete Style", false, 24.0).clicked()
                && let Some(name) = own
            {
                delete(app, &name);
            }
        });
    });
}

/// True if the active layer has a style that could be saved.
pub fn has_style(app: &PhotogonApp) -> bool {
    let layer = app.tab().and_then(|t| t.doc.active_layer());
    layer.is_some_and(|l| l.props.effects != LayerEffects::default())
}
