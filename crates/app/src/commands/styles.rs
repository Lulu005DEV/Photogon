//! Layer Style…, copying, pasting and clearing styles, and Define Pattern.

use photogon_core::composite::render_display;
use photogon_core::doc::LayerEffects;
use photogon_core::fill::MAX_PATTERN;
use photogon_core::select;
use photogon_core::{Layer, LayerId};

use super::Command;
use super::composite::can_style;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, EffectKind, StyleDialog, StylePage};

pub(super) fn enabled(command: Command, _app: &PhotogonApp, layer: &Layer) -> bool {
    use Command as C;
    let styled = !layer.props.effects.is_empty();
    match command {
        C::LayerStyle | C::BlendingOptions => can_style(layer),
        C::CopyStyle | C::ClearStyle => can_style(layer) && styled,
        C::PasteStyle => can_style(layer) && _app.style_clip.is_some(),
        _ => true,
    }
}

/// The effect a Layer Style menu entry opens.
fn effect_of(command: Command) -> Option<EffectKind> {
    use Command as C;
    Some(match command {
        C::StyleBevel => EffectKind::Bevel,
        C::StyleStroke => EffectKind::Stroke,
        C::StyleInnerShadow => EffectKind::InnerShadow,
        C::StyleInnerGlow => EffectKind::InnerGlow,
        C::StyleSatin => EffectKind::Satin,
        C::StyleColorOverlay => EffectKind::ColorOverlay,
        C::StyleGradientOverlay => EffectKind::GradientOverlay,
        C::StylePatternOverlay => EffectKind::PatternOverlay,
        C::StyleOuterGlow => EffectKind::OuterGlow,
        C::StyleDropShadow => EffectKind::DropShadow,
        _ => return None,
    })
}

impl PhotogonApp {
    pub(super) fn run_style_command(&mut self, command: Command) {
        use Command as C;
        match command {
            C::LayerStyle => self.open_layer_style(None),
            C::BlendingOptions => self.open_layer_style(Some(StylePage::Blending)),
            C::CopyStyle => {
                let copied = self.tab().and_then(|t| t.doc.active_layer());
                self.style_clip = copied.map(|l| l.props.effects.clone());
                self.status = "Layer style copied.".into();
            }
            C::PasteStyle => {
                if let Some(style) = self.style_clip.clone() {
                    self.set_styles("Paste layer style", &style);
                }
            }
            style_commands!() => {
                if let Some(kind) = effect_of(command) {
                    self.open_layer_style(Some(StylePage::Effect(kind, 0)));
                }
            }
            C::ClearStyle => self.set_styles("Clear layer style", &LayerEffects::default()),
            _ => self.define_pattern(),
        }
    }

    /// Opens Layer Style on one layer: on an effect, or the blending options.
    pub fn style_layer(&mut self, id: LayerId, effect: Option<(EffectKind, usize)>) {
        if let Some(tab) = self.tab_mut() {
            tab.doc.active = Some(id);
            if !tab.chosen.contains(&id) {
                tab.chosen = vec![id];
            }
        }
        let page = effect.map_or(StylePage::Blending, |(k, i)| StylePage::Effect(k, i));
        self.open_layer_style(Some(page));
    }

    /// Opens the Layer Style window on the active layer: on `page`, or else
    /// on the first effect it has.
    pub fn open_layer_style(&mut self, page: Option<StylePage>) {
        let Some(tab) = self.tab() else {
            return;
        };
        let ready = |l: &&Layer| can_style(l) && !l.is_background();
        let Some(layer) = tab.doc.active_layer().filter(ready) else {
            return;
        };
        let first = EffectKind::first_of(&layer.props.effects);
        let page =
            page.unwrap_or(first.map_or(StylePage::Blending, |(k, i)| StylePage::Effect(k, i)));
        let dialog = StyleDialog::new(
            layer,
            tab.doc.extras.light,
            page,
            &self.settings.effect_defaults,
        );
        if self.begin_preview() {
            self.dialog = Some(Dialog::Style(Box::new(dialog)));
        }
    }

    /// Gives the selected layers a style from the Styles panel.
    pub fn give_style(&mut self, style: &LayerEffects) {
        let ready = |l: &Layer| can_style(l) && !l.props.background;
        if !self
            .tab()
            .and_then(|t| t.doc.active_layer())
            .is_some_and(ready)
        {
            self.status = "Select a layer that can have a style first.".into();
            return;
        }
        self.set_styles("Apply layer style", style);
    }

    /// Gives every selected layer that can have a style this one.
    fn set_styles(&mut self, label: &str, style: &LayerEffects) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let targets = tab.targets();
        tab.edit(label, |doc| {
            for id in targets {
                match doc.layer_mut(id) {
                    Some(l) if can_style(l) => l.props.effects = style.clone(),
                    _ => {}
                }
            }
        });
    }

    /// Stores the picture inside the selection (or the whole canvas) as a
    /// pattern in this document.
    fn define_pattern(&mut self) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let canvas = tab.doc.canvas();
        let rect = select::bounds(&tab.doc).map_or(canvas, |b| b.intersect(canvas));
        let (w, h) = (rect.w.max(0) as u32, rect.h.max(0) as u32);
        let note = if w == 0 || h == 0 {
            Some("There is nothing to define a pattern from.".to_owned())
        } else if w > MAX_PATTERN || h > MAX_PATTERN {
            Some(format!(
                "A pattern can be at most {MAX_PATTERN} by {MAX_PATTERN} pixels; select a smaller area."
            ))
        } else {
            None
        };
        if let Some(note) = note {
            self.status = note;
            return;
        }
        let pixels = render_display(&tab.doc, rect);
        let name = format!("Pattern {}", tab.doc.extras.next_pattern + 1);
        tab.edit("Define Pattern", |doc| {
            doc.define_pattern(&name, w, h, pixels)
        });
        self.status = format!("{name} defined. Pick it in Layer Style, under a pattern.");
    }
}
