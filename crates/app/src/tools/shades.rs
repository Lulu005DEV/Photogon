//! Small colour sums shared by the tools.

/// Brightness of a colour, used when painting masks.
pub(crate) fn luma(c: photogon_core::Rgba8) -> u8 {
    ((u32::from(c[0]) * 299 + u32::from(c[1]) * 587 + u32::from(c[2]) * 114) / 1000) as u8
}
