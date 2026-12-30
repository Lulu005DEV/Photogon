//! Keeping a stroke for the action that is being recorded.

use photogon_core::Rgba8;
use photogon_core::automate::{Brushed, Packed};
use photogon_core::paint::{BrushSettings, StrokeKit};

/// A stroke as a recording keeps it.
pub(super) fn traced(
    tool: &str,
    color: Option<Rgba8>,
    brush: &BrushSettings,
    kit: &StrokeKit,
    from: (f32, f32),
    pressure: f32,
) -> Brushed {
    let i = &kit.images;
    let images = [&i.tip, &i.texture, &i.dual];
    Brushed {
        tool: tool.to_owned(),
        color,
        background: kit.background,
        brush: *brush,
        images: images.map(|m| Packed::of_mask(m.as_deref()?)),
        points: vec![[from.0, from.1, pressure]],
    }
}

impl super::Tools {
    pub(super) fn trace(&mut self, (x, y): (f32, f32), pressure: f32) {
        if let Some(t) = &mut self.traced {
            t.points.push([x, y, pressure]);
        }
    }
}
