//! The Layer Style window: every effect of a layer in one place, previewed on
//! the canvas and committed as one undo step.

mod blending;
mod contour_edit;
mod controls;
mod controls_more;
mod fields;
mod kinds;
mod list;
mod middle;
pub(crate) mod pattern;
mod place;
pub mod shelf;
mod side;
pub(crate) mod widgets;

use std::sync::Arc;

use egui::{Context, ScrollArea, Window};
use photogon_core::blend::BlendMode;
use photogon_core::doc::{LayerEffects, Light};
use photogon_core::{Document, Layer, LayerId};

use super::Outcome;
use crate::app::PhotogonApp;
use crate::files::FileRequest;
use crate::widgets::Keyboard;
use blending::Blending;
pub use kinds::Kind;

/// What the right side of the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// Ready-made styles.
    Styles,
    Blending,
    /// An effect: its kind and which copy of it.
    Effect(Kind, usize),
    /// The two pages under Bevel & Emboss.
    Contour,
    Texture,
}

pub struct StyleDialog {
    id: LayerId,
    fx: LayerEffects,
    blend: Blending,
    light: Light,
    page: Page,
    style_name: String,
    /// Only effects the style has are listed.
    used_only: bool,
    /// The picture shows the style, not only the swatch.
    preview: bool,
    swatch: side::Swatch,
    /// The layer is a group that passes through, which a style turns off.
    through: bool,
    /// It changed the style by opening, which the canvas does not show yet.
    unseen: bool,
}

impl StyleDialog {
    /// Opens on `page`; an effect the layer does not have yet is added.
    /// New effects start as `defaults` has them.
    pub fn new(layer: &Layer, light: Light, page: Page, defaults: &LayerEffects) -> Self {
        let mut fx = layer.props.effects.clone();
        let page = match page {
            Page::Effect(kind, i) if kind.count(&fx) <= i => {
                Page::Effect(kind, kind.add_as(defaults, &mut fx))
            }
            other => other,
        };
        Self {
            id: layer.id,
            unseen: fx != layer.props.effects,
            fx,
            blend: Blending::of(layer),
            light,
            page,
            style_name: String::new(),
            used_only: false,
            preview: true,
            swatch: side::Swatch::default(),
            through: layer.is_group() && layer.props.blend == BlendMode::PassThrough,
        }
    }

    /// The effects being set up.
    pub fn effects_mut(&mut self) -> &mut LayerEffects {
        self.unseen = true;
        &mut self.fx
    }

    /// What it does to the document: the layer's style and blending, and the
    /// shared light.
    fn change(&self) -> impl Fn(&mut Document) + Send + Sync + 'static {
        let (id, fx, light, blend) = (self.id, self.fx.clone(), self.light, self.blend.clone());
        move |doc| {
            if let Some(layer) = doc.layer_mut(id) {
                layer.props.effects = fx.clone();
                blend.put(layer);
            }
            doc.extras.light = light;
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut StyleDialog) -> Outcome {
    // Switching or closing the document abandons the preview.
    let current = app.tab().map(|t| t.id);
    if app.preview.as_ref().map(|p| p.tab) != current {
        return Outcome::Close;
    }
    let keyboard = Keyboard::start(ctx, "Layer Style");
    let library = app
        .tab()
        .map(|t| t.doc.extras.patterns.clone())
        .unwrap_or_default();
    let before = (d.fx.clone(), d.light, d.blend.clone(), d.preview);
    let kept = app.settings.contours.clone();
    shelf::Shelf { kept, ask: None }.put(ctx);
    let (mut choice, mut made) = (None, None);
    let height = (ctx.content_rect().height() - 190.0).clamp(300.0, 540.0);
    let window = Window::new("Layer Style")
        .collapsible(false)
        .resizable(false)
        .default_pos(place::beside_layer(app, ctx))
        .show(ctx, |ui| {
            if d.through {
                ui.weak("A styled group blends as Normal, not Pass Through.");
            }
            ui.horizontal_top(|ui| {
                ui.set_height(height);
                column(ui, "style-list", 196.0, |ui| left(app, ui, d, height));
                ui.separator();
                column(ui, "style-page", 400.0, |ui| {
                    ScrollArea::vertical()
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            middle::page(app, ui, d, &library);
                            side::defaults(ui, &mut app.settings, &mut d.fx, d.page);
                        });
                });
                ui.separator();
                column(ui, "style-side", 104.0, |ui| {
                    let (name, preview) = (&mut d.style_name, &mut d.preview);
                    let look = (&d.fx, library.as_slice());
                    choice = side::show(ui, &mut made, name, preview, &mut d.swatch, look);
                });
            });
        });
    if let Some(name) = made {
        let note = app.keep_style(name, d.fx.clone());
        app.status = note.unwrap_or_else(|| "Style saved.".into());
    }
    let shelf = shelf::Shelf::of(ctx);
    app.settings.contours = shelf.kept;
    match shelf.ask {
        Some(shelf::Ask::Load) => app.requests.push(FileRequest::LoadContours),
        Some(shelf::Ask::Save) => app.requests.push(FileRequest::SaveContours),
        None => {}
    }
    let layer = window.map(|w| w.response.layer_id);
    choice = keyboard.answer(ctx, layer).or(choice);
    match choice {
        Some(true) => {
            let change = d.change();
            app.commit_preview(ctx, "Layer Style", move |doc| {
                change(doc);
                true
            });
            Outcome::Close
        }
        Some(false) => {
            app.cancel_preview();
            Outcome::Close
        }
        None => {
            let unseen = std::mem::take(&mut d.unseen);
            if unseen || (d.fx.clone(), d.light, d.blend.clone(), d.preview) != before {
                if d.preview {
                    app.update_preview(ctx, Arc::new(d.change()));
                } else {
                    app.update_preview(ctx, Arc::new(|_: &mut Document| {}));
                }
            }
            Outcome::Keep
        }
    }
}

fn column(ui: &mut egui::Ui, id: &str, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.push_id(id, |ui| {
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui);
        });
    });
}

fn left(app: &PhotogonApp, ui: &mut egui::Ui, d: &mut StyleDialog, height: f32) {
    let mut list = list::List {
        fx: &mut d.fx,
        page: &mut d.page,
        defaults: &app.settings.effect_defaults,
        used_only: &mut d.used_only,
    };
    ScrollArea::vertical()
        .max_height(height - 34.0)
        .auto_shrink([false, false])
        .show(ui, |ui| list.show(ui));
    list.foot(ui);
}
