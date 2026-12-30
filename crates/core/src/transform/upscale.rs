//! Upscale (basic): the whole image made two, three or four times larger
//! with the same resampling as Image Size, then edges are sharpened to win
//! back some of the crispness that smoothing took. There is no learned model
//! and no detail is invented.

use super::resize_image;
use crate::doc::{Document, LayerId, LayerKind};
use crate::filter::{self, Filter};
use crate::select;
use crate::text::FontLibrary;

/// Scales the picture by `factor` and sharpens by `sharpen` (0 for none, 1 is
/// a normal unsharp mask). The selection is cleared.
pub fn upscale(doc: &mut Document, factor: u32, sharpen: f32, fonts: &mut FontLibrary) -> bool {
    let (width, height) = (
        doc.width.saturating_mul(factor),
        doc.height.saturating_mul(factor),
    );
    select::deselect(doc);
    if !resize_image(doc, width, height, fonts) {
        return false;
    }
    if sharpen > 0.0 {
        let ids: Vec<LayerId> = doc
            .layers()
            .filter(|l| matches!(l.props.kind, LayerKind::Raster))
            .map(|l| l.id)
            .collect();
        let radius = 0.5 * factor as f32 + 0.5;
        for id in ids {
            let unsharp = Filter::UnsharpMask {
                radius,
                amount: sharpen,
                threshold: 0,
            };
            filter::apply_to_layer(doc, id, unsharp);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn halves() -> Document {
        let mut d = Document::new(20, 20, Some([255; 4]));
        let l = d.active_layer_mut().unwrap();
        for y in 0..20 {
            for x in 0..10 {
                l.pixels.set8(x, y, [0, 0, 0, 255]);
            }
        }
        d
    }

    #[test]
    fn the_picture_grows_and_sharpening_keeps_the_edge_steeper() {
        let mut soft = halves();
        let mut fonts = FontLibrary::new(Vec::new());
        assert!(upscale(&mut soft, 3, 0.0, &mut fonts));
        assert_eq!((soft.width, soft.height), (60, 60));
        let mut crisp = halves();
        assert!(upscale(&mut crisp, 3, 1.5, &mut fonts));
        let at = |d: &Document, x| i32::from(d.active_layer().unwrap().pixels.get8(x, 30)[0]);
        // Next to the edge the sharpened picture is darker on the dark side.
        let dark = (24..30).map(|x| at(&soft, x) - at(&crisp, x)).sum::<i32>();
        assert!(dark > 0, "{dark}");
        assert_eq!(at(&crisp, 5), 0);
    }
}
