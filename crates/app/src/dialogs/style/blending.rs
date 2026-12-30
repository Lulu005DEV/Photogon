//! The Blending Options page: how the layer mixes with those below it. The
//! same settings as the top of the Layers panel and Advanced blending in
//! Properties.

use egui::{ComboBox, Ui};
use photogon_core::Layer;
use photogon_core::blend::BlendMode;
use photogon_core::doc::Advanced;

use super::fields::{amount, group, row};
use crate::panels::advanced;

#[derive(Clone, PartialEq)]
pub struct Blending {
    mode: BlendMode,
    percent: f32,
    advanced: Advanced,
    /// The Blend If channel being edited.
    channel: usize,
    group: bool,
}

impl Blending {
    pub fn of(layer: &Layer) -> Self {
        Self {
            mode: layer.props.blend,
            percent: (layer.props.opacity * 100.0).round(),
            advanced: layer.props.advanced,
            channel: 0,
            group: layer.is_group(),
        }
    }

    pub fn put(&self, layer: &mut Layer) {
        let props = &mut layer.props;
        props.blend = self.mode;
        // Only a real change writes back, so rounding never counts as one.
        if (props.opacity * 100.0).round() != self.percent {
            props.opacity = self.percent / 100.0;
        }
        props.advanced = self.advanced;
    }

    pub fn controls(&mut self, ui: &mut Ui) {
        group(ui, "General Blending");
        row(ui, "Blend Mode", |ui| {
            ComboBox::from_id_salt("style-blend")
                .selected_text(self.mode.label())
                .width(140.0)
                .height(460.0)
                .show_ui(ui, |ui| {
                    crate::widgets::blend_modes(ui, &mut self.mode, self.group);
                })
                .response
        });
        amount(ui, "Opacity", &mut self.percent, 100.0);
        group(ui, "Advanced Blending");
        let through = self.group && self.mode == BlendMode::PassThrough;
        if !through {
            super::widgets::percent(ui, "Fill Opacity", &mut self.advanced.fill);
        }
        advanced::controls(ui, &mut self.advanced, &mut self.channel, through);
    }
}
