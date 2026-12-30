//! Checks the colour profile a file carries before the document keeps it.

use std::sync::Arc;

use crate::cms::Profile;
use crate::mode::ColorMode;

/// Whether a profile's bytes are for the colors a mode has.
pub fn fits(bytes: &[u8], mode: &ColorMode) -> bool {
    let kind = bytes.get(16..20);
    match mode {
        ColorMode::Cmyk => kind == Some(b"CMYK"),
        ColorMode::Lab | ColorMode::Multichannel => false,
        ColorMode::Gray | ColorMode::Bitmap => matches!(kind, Some(b"GRAY" | b"RGB ")),
        _ => matches!(kind, Some(b"RGB " | b"GRAY")),
    }
}

/// The profile to keep, or `None` with a warning when it cannot describe the
/// picture's pixels (it is unreadable, or for another kind of color). The
/// picture is then read as sRGB, or as the working CMYK, which is what an
/// untagged file gets.
pub fn vet(
    icc: Option<Vec<u8>>,
    mode: &ColorMode,
    warnings: &mut Vec<String>,
) -> Option<Arc<Vec<u8>>> {
    let bytes = icc?;
    let instead = match mode {
        ColorMode::Cmyk => "the working CMYK",
        _ => "sRGB",
    };
    match Profile::parse(&bytes) {
        Ok(_) if fits(&bytes, mode) => Some(Arc::new(bytes)),
        Ok(p) => {
            warnings.push(format!(
                "The file's color profile (\"{}\") is for another kind of color, so it was dropped and the colors are read as {instead}.",
                p.description()
            ));
            None
        }
        Err(e) => {
            warnings.push(format!(
                "The file's color profile could not be read ({e}), so the colors are read as {instead}."
            ));
            None
        }
    }
}
