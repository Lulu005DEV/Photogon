//! Fill opacity, Blend If, knockout and channel blending in PSD.

use ag_psd::psd::Layer as PsdLayer;

use super::raw::RawLayer;
use crate::doc::{Advanced, BlendRange, Knockout, Layer};

fn from_values(values: &[f64]) -> BlendRange {
    let byte = |i: usize| values.get(i).map_or(0.0, |v| v.clamp(0.0, 255.0)) as u8;
    match values.len() {
        4 => BlendRange {
            lo: byte(0),
            lo_soft: byte(1),
            hi_soft: byte(2),
            hi: byte(3),
        },
        _ => BlendRange::FULL,
    }
}

/// `inks` is for CMYK files, which have a fourth channel.
pub fn from_psd(source: &PsdLayer, record: Option<&RawLayer>, inks: bool, layer: &mut Layer) {
    let info = &source.additional_info;
    let mut adv = Advanced::default();
    if let Some(fill) = info.fill_opacity {
        adv.fill = fill.clamp(0.0, 1.0) as f32;
    }
    let first = |key: &[u8; 4]| record?.block(key)?.first().copied();
    adv.knockout = match first(b"knko") {
        Some(2) => Knockout::Deep,
        Some(1) => Knockout::Shallow,
        _ => Knockout::None,
    };
    adv.vector_mask_hides = first(b"vmgm").is_some_and(|v| v != 0);
    adv.interior_group = info.blend_interior_elements == Some(true);
    adv.clipped_group = info.blend_clippend_elements != Some(false);
    adv.transparency_shapes = info.transparency_shapes_layer != Some(false);
    adv.mask_hides = info.layer_mask_as_global_mask == Some(true);
    if let Some(r) = &info.blending_ranges {
        adv.blend_if.this[0] = from_values(&r.composite_gray_blend_source);
        adv.blend_if.under[0] = from_values(&r.composite_graph_blend_destination_range);
        for (i, pair) in r.ranges.iter().take(3).enumerate() {
            adv.blend_if.this[i + 1] = from_values(&pair.source_range);
            adv.blend_if.under[i + 1] = from_values(&pair.dest_range);
        }
        if let (true, Some(black)) = (inks, r.ranges.get(3)) {
            adv.blend_if.black = [&black.source_range, &black.dest_range].map(|v| from_values(v));
        }
    }
    // The channels the layer leaves alone, as a list of their numbers.
    let off = record.and_then(|r| r.block(b"brst")).unwrap_or_default();
    for c in off.chunks_exact(4) {
        let c = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        match adv.channels.get_mut(c as usize) {
            Some(on) => *on = false,
            None if c == 3 && inks => adv.black = false,
            None => {}
        }
    }
    layer.props.advanced = adv;
}
