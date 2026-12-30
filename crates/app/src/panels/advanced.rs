//! Knockout, channel blending and Blend If.

use egui::Ui;
use photogon_core::doc::{Advanced, Knockout};
use photogon_core::mode::ColorMode;

use super::blend_range;

const KNOCKOUTS: [(Knockout, &str); 3] = [
    (Knockout::None, "None"),
    (Knockout::Shallow, "Shallow"),
    (Knockout::Deep, "Deep"),
];

/// What the channels are called beside their boxes.
fn letters(mode: &ColorMode) -> &'static [&'static str] {
    match mode {
        ColorMode::Cmyk => &["C", "M", "Y", "K"],
        ColorMode::Lab => &["L", "a", "b"],
        m if m.is_single_channel() => &[],
        _ => &["R", "G", "B"],
    }
}

/// `channel` is the Blend If channel being edited (0 is all of them as gray); `pass_through` is true for a group left on Pass Through,
/// which has no pixels of its own to blend this way.
pub fn controls(ui: &mut Ui, adv: &mut Advanced, channel: &mut usize, pass_through: bool) {
    if pass_through {
        ui.weak("Set the group's blend mode to Normal to use advanced blending.");
        return;
    }
    let mode = crate::widgets::picture_mode(ui);
    let names = letters(&mode);
    if !names.is_empty() {
        ui.horizontal(|ui| {
            ui.label("Channels");
            let each = adv.channels.iter_mut().chain([&mut adv.black]);
            for (on, name) in each.zip(names) {
                ui.checkbox(on, *name);
            }
        });
    }
    ui.horizontal(|ui| {
        ui.label("Knockout");
        for (kind, name) in KNOCKOUTS {
            ui.selectable_value(&mut adv.knockout, kind, name);
        }
    });
    for (on, name, tip) in [
        (
            &mut adv.interior_group,
            "Blend Interior Effects as Group",
            "Overlays, satin and inner effects blend by the layer's own mode and fill opacity",
        ),
        (
            &mut adv.clipped_group,
            "Blend Clipped Layers as Group",
            "Layers clipped to this one blend with it as one",
        ),
        (
            &mut adv.transparency_shapes,
            "Transparency Shapes Layer",
            "Off: effects and knockout fill the whole layer",
        ),
        (
            &mut adv.mask_hides,
            "Layer Mask Hides Effects",
            "Off: the effects follow the edge the mask makes",
        ),
        (
            &mut adv.vector_mask_hides,
            "Vector Mask Hides Effects",
            "Off: the effects follow the edge the vector mask makes",
        ),
    ] {
        ui.checkbox(on, name).on_hover_text(tip);
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Blend If");
        // Lab has no gray made of all three.
        let all = (mode != ColorMode::Lab).then_some("Gray");
        let each = mode.channel_names().iter().copied().enumerate().skip(1);
        let first = usize::from(all.is_none());
        *channel = (*channel).clamp(first, mode.channel_names().len().max(first + 1) - 1);
        for (i, name) in all.map(|n| (0, n)).into_iter().chain(each) {
            ui.selectable_value(channel, i, name);
        }
    });
    let ends = blend_range::ends(&mode, *channel);
    let both = &mut adv.blend_if;
    let [this, under] = match *channel {
        4 => both.black.each_mut(),
        i => [&mut both.this[i.min(3)], &mut both.under[i.min(3)]],
    };
    blend_range::show(ui, "This Layer", ends, this);
    blend_range::show(ui, "Underlying Layer", ends, under);
    if ui.button("Reset Blend If").clicked() {
        adv.blend_if = Default::default();
    }
}
