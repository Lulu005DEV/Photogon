//! What brush files share with PSD: records of settings, pattern tiles and
//! rows of pixels.

pub use super::patterns_in::tiles as patterns;
pub use super::raw::Cursor;
pub use super::write::desc::{Desc, Val};
pub use super::write::out::Out;
pub use super::write::pack::packed_rows;
pub use super::write::{blend_choice, blend_named, unique, write_tile};

/// The settings in a block; `None` if they are damaged, however badly.
pub fn record(block: &[u8]) -> Option<ag_psd::descriptor::Descriptor> {
    std::panic::catch_unwind(|| super::settings::versioned(block)).ok()?
}
