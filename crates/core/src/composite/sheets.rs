//! Multichannel pictures: every raster layer is one channel, and they are
//! printed over each other in their own inks.

use crate::cms::{Tone, working};
use crate::color::to_f32;
use crate::depth::Px;
use crate::doc::{Document, SheetInk};
use crate::geom::IRect;

/// Lays an ink over what is there: `v` is light, 1 for none of it. Its dots
/// grow on paper as `spreads` says.
pub(super) fn print(under: &mut Px, v: f32, ink: SheetInk, spreads: Tone) {
    let (color, solid) = (to_f32(ink.color), f32::from(ink.solidity) / 100.0);
    let amount = match spreads {
        Tone::Gain(_) => 1.0 - spreads.light(v.min(1.0)),
        _ => 1.0 - v,
    };
    for i in 0..3 {
        // A clear ink lets through what lies below; a solid one hides it.
        let clear = under[i] * color[i];
        let laid = clear + (color[i] - clear) * solid;
        under[i] += (laid - under[i]) * amount;
    }
}

/// How the channels that are switched on look together on white paper. One
/// alone is shown in gray, as single channels are in the other modes.
pub fn render(doc: &Document, rect: IRect) -> Vec<Px> {
    let mut out = vec![[1.0; 4]; rect.area()];
    let all = doc.root().iter().filter_map(|id| doc.layer(*id));
    let shown: Vec<_> = all.filter(|l| l.props.visible).collect();
    if let [one] = shown[..] {
        let block = one.read_canvas(rect);
        return block.iter().map(|v| [v[0], v[0], v[0], 1.0]).collect();
    }
    let spreads = working().spot;
    for layer in shown {
        let ink = layer.props.ink.unwrap_or_default();
        for (p, v) in out.iter_mut().zip(layer.read_canvas(rect)) {
            print(p, v[0], ink, spreads);
        }
    }
    out
}
