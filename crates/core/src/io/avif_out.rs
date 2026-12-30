//! Writing AVIF with ravif, which is pure Rust (an AV1 encoder).

use ravif::{Encoder, Img, RGBA8};

use super::{IoError, embed::Embed};
use crate::cms::{Intent, Profile, Transform};
use crate::color::{Rgba8, from_f32};
use crate::composite::{flatten, flatten_px};
use crate::doc::Document;

/// 1 is the slowest and smallest; 10 the quickest.
const SPEED: u8 = 6;

/// The picture as 8-bit sRGB, converted from the document's profile when it
/// has one that is not sRGB (AVIF files made here carry no profile).
fn srgb8(doc: &Document, embed: &Embed) -> (Vec<Rgba8>, Option<String>) {
    let convert = embed
        .icc
        .and_then(|bytes| Profile::parse(bytes).ok())
        .filter(|profile| !profile.is_srgb())
        .and_then(|profile| {
            Transform::rgb(&profile, &Profile::srgb(), Intent::RelativeColorimetric).ok()
        });
    match convert {
        None => (flatten(doc), None),
        Some(transform) => {
            let mut pixels = flatten_px(doc);
            transform.apply(&mut pixels);
            let note = "The color profile was converted to sRGB, because AVIF files made here carry no profile.";
            (
                pixels.into_iter().map(from_f32).collect(),
                Some(note.into()),
            )
        }
    }
}

/// Quality 1 (smallest) to 100 (best).
pub fn avif(doc: &Document, embed: &Embed, quality: u8) -> Result<(Vec<u8>, Vec<String>), IoError> {
    let quality = f32::from(quality.clamp(1, 100));
    let (pixels, note) = srgb8(doc, embed);
    let rgba: Vec<RGBA8> = pixels
        .iter()
        .map(|p| RGBA8::new(p[0], p[1], p[2], p[3]))
        .collect();
    let encoder = Encoder::new()
        .with_quality(quality)
        .with_alpha_quality(quality)
        .with_speed(SPEED);
    let picture = Img::new(&rgba[..], doc.width as usize, doc.height as usize);
    // The encoder can panic on sizes it cannot handle; that is an error here.
    let encoded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        encoder.encode_rgba(picture)
    }))
    .map_err(|_| IoError::Unsupported("the AVIF encoder could not handle this picture".into()))?
    .map_err(|e| IoError::Unsupported(format!("the AVIF encoder failed: {e}")))?;
    Ok((encoded.avif_file, note.into_iter().collect()))
}
