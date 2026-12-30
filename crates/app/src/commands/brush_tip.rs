//! Define Brush Tip: turns the picture in the selection into a brush tip.

use std::sync::Arc;

use photogon_core::composite::render_display;
use photogon_core::paint::preset::BrushPreset;
use photogon_core::paint::{BrushImages, BrushSettings, Mask, Texture, TipKind};
use photogon_core::select;

use crate::app::PhotogonApp;
use crate::tools::Tool;

impl PhotogonApp {
    /// The picture inside the selection (or the whole canvas) becomes a brush
    /// tip: darker is stronger, as with a stamp on white paper.
    pub(super) fn define_brush_tip(&mut self) {
        let Some(tab) = self.tab() else {
            return;
        };
        let canvas = tab.doc.canvas();
        let rect = select::bounds(&tab.doc).map_or(canvas, |b| b.intersect(canvas));
        let (w, h) = (rect.w.max(0) as u32, rect.h.max(0) as u32);
        let mask = (w > 0 && h > 0)
            .then(|| Mask::from_ink(w, h, &render_display(&tab.doc, rect)))
            .flatten();
        let Some(mask) = mask else {
            self.status =
                "A brush tip can be at most 2500 by 2500 pixels; select a smaller area.".to_owned();
            return;
        };
        let name = self.brushes.free_name("Brush tip");
        let mut settings = self
            .tools
            .brush_mut()
            .map_or_else(BrushSettings::default, |b| *b);
        settings.tip = TipKind::Sampled;
        settings.size = mask.w.max(mask.h).clamp(1, 500) as f32;
        let images = BrushImages {
            tip: Some(Arc::new(mask)),
            ..self.tools.images.clone()
        };
        let preset = BrushPreset {
            name: name.clone(),
            folder: String::new(),
            settings,
            images,
            mixing: None,
        };
        self.use_preset(&preset);
        let note = self.brushes.add(preset);
        self.status = note
            .unwrap_or_else(|| format!("{name} saved. Find it under Presets in Brush Settings."));
    }

    /// Makes a preset the current brush's settings and pictures. What
    /// belongs to the tool rather than the brush stays as it is.
    pub fn use_preset(&mut self, preset: &BrushPreset) {
        self.sync_brush();
        let tool = self.tools.current;
        let effect = self.tools.options.touch.brush(tool).is_some();
        let mut images = preset.images.clone();
        if let Some(brush) = self.tools.brush_mut() {
            let was = *brush;
            *brush = BrushSettings {
                aliased: tool == Tool::Pencil,
                pressure_size: was.pressure_size,
                pressure_opacity: was.pressure_opacity,
                protect_texture: was.protect_texture,
                symmetry: was.symmetry,
                symmetry_centre: was.symmetry_centre,
                ..preset.settings
            };
            if effect {
                // Here opacity is the tool's own strength.
                (brush.opacity, brush.flow, brush.blend) = (was.opacity, was.flow, was.blend);
            }
            if was.protect_texture && was.texture.enabled && brush.texture.enabled {
                brush.texture = Texture {
                    depth: brush.texture.depth,
                    ..was.texture
                };
                images.texture = self.tools.images.texture.clone();
            }
        }
        if let Some(mixing) = preset.mixing.filter(|_| tool == Tool::MixerBrush) {
            self.tools.options.touch.mixer_brush.mixing = mixing;
        }
        self.tools.images = images;
        self.brushes.chosen = Some(preset.name.clone());
    }
}
