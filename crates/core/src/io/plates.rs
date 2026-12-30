//! The flattened picture as files hold it: one sample for each channel, in the
//! picture's own values, with its spot channels if they are wanted.

use rayon::prelude::*;

use crate::composite::render_whole;
use crate::doc::{ChannelId, ChannelKind, Document, LayerId, SheetInk};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::tile::InkPx;

/// Where a channel's numbers come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum From {
    /// A place in the pixels of the picture.
    Own(usize),
    /// A channel of a Multichannel picture.
    Sheet(LayerId),
    /// A channel next to the picture.
    Saved(ChannelId),
}

/// One channel to write.
#[derive(Clone, Debug)]
pub struct Plate {
    pub name: String,
    from: From,
    /// The ink of a spot channel or of a Multichannel one.
    pub ink: Option<SheetInk>,
}

/// How many rows are drawn at a time.
const BAND: i32 = 256;

fn own(names: &[&str], places: &[usize]) -> Vec<Plate> {
    let one = |(name, at): (&&str, &usize)| Plate {
        name: (*name).to_owned(),
        from: From::Own(*at),
        ink: None,
    };
    names.iter().zip(places).map(one).collect()
}

/// The channels the picture itself has.
pub fn of_picture(doc: &Document) -> Vec<Plate> {
    match doc.info.mode {
        ColorMode::Cmyk => own(&["Cyan", "Magenta", "Yellow", "Black"], &[0, 1, 2, 4]),
        ColorMode::Lab => own(&["Lightness", "a", "b"], &[0, 1, 2]),
        ColorMode::Multichannel => {
            let layers = doc.root().iter().filter_map(|id| doc.layer(*id));
            let one = |l: &crate::doc::Layer| Plate {
                name: l.props.name.clone(),
                from: From::Sheet(l.id),
                ink: Some(l.props.ink.unwrap_or_default()),
            };
            layers.map(one).collect()
        }
        ColorMode::Gray | ColorMode::Bitmap => own(&["Gray"], &[0]),
        _ => own(&["Red", "Green", "Blue"], &[0, 1, 2]),
    }
}

/// Its spot channels.
pub fn of_spots(doc: &Document) -> Vec<Plate> {
    let spot = |c: &crate::doc::Channel| match c.kind {
        ChannelKind::Spot { color, solidity } => Some(Plate {
            name: c.name.clone(),
            from: From::Saved(c.id),
            ink: Some(SheetInk { color, solidity }),
        }),
        ChannelKind::Alpha => None,
    };
    doc.channels().iter().filter_map(spot).collect()
}

/// Its alpha and spot channels.
pub fn of_channels(doc: &Document) -> Vec<Plate> {
    let one = |c: &crate::doc::Channel| Plate {
        name: c.name.clone(),
        from: From::Saved(c.id),
        ink: match c.kind {
            ChannelKind::Spot { color, solidity } => Some(SheetInk { color, solidity }),
            ChannelKind::Alpha => None,
        },
    };
    doc.channels().iter().map(one).collect()
}

/// The coverage of the flattened picture.
pub fn coverage() -> Plate {
    Plate {
        name: "Transparency".into(),
        from: From::Own(3),
        ink: None,
    }
}

/// How numbers are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// 1 is light, or no ink.
    Light,
    /// 1 is all of an ink.
    Amount,
}

/// Samples of `plates`, pixel by pixel, one byte or two (the higher first)
/// each.
pub fn samples(doc: &Document, plates: &[Plate], wide: usize, way: Way) -> Vec<u8> {
    let canvas = doc.canvas();
    let row = plates.len() * wide * canvas.w as usize;
    let mut out = vec![0u8; row * canvas.h as usize];
    out.par_chunks_mut(row * BAND as usize)
        .enumerate()
        .for_each(|(n, into)| {
            let top = n as i32 * BAND;
            let rect = IRect::new(0, top, canvas.w, BAND.min(canvas.h - top));
            let drawn = drawn(doc, plates, rect);
            for (k, plate) in plates.iter().enumerate() {
                let values = values(doc, plate, rect, &drawn);
                let spots = into[k * wide..].chunks_mut(plates.len() * wide);
                for (to, v) in spots.zip(values) {
                    let flip = match plate.from {
                        From::Own(3) => false,
                        // Spot channels hold amounts already, alpha channels
                        // what is chosen.
                        From::Saved(_) => plate.ink.is_some() && way == Way::Light,
                        _ => way == Way::Amount,
                    };
                    let v = if flip { 1.0 - v } else { v }.clamp(0.0, 1.0);
                    if wide == 1 {
                        to[0] = (v * 255.0 + 0.5) as u8;
                    } else {
                        let v = (v * 65535.0 + 0.5) as u16;
                        to[..2].copy_from_slice(&v.to_be_bytes());
                    }
                }
            }
        });
    out
}

fn drawn(doc: &Document, plates: &[Plate], rect: IRect) -> Vec<InkPx> {
    if !plates.iter().any(|p| matches!(p.from, From::Own(_))) {
        return Vec::new();
    }
    let mut px = render_whole(doc, rect);
    if doc.is_rgb() || doc.is_light() {
        // Gray and indexed pictures are kept to what their mode has.
        let mut four: Vec<_> = px.iter().map(|p| [p[0], p[1], p[2], p[3]]).collect();
        if doc.is_light() {
            four = doc.own().shown(four);
        }
        doc.info.mode.finish(&mut four);
        for (p, f) in px.iter_mut().zip(four) {
            p[..4].copy_from_slice(&f);
        }
    }
    px
}

fn values(doc: &Document, plate: &Plate, rect: IRect, drawn: &[InkPx]) -> Vec<f32> {
    match plate.from {
        From::Own(at) => drawn.iter().map(|p| p[at]).collect(),
        From::Sheet(id) => doc.layer(id).map_or(Vec::new(), |l| {
            l.read_canvas(rect).iter().map(|p| p[0]).collect()
        }),
        From::Saved(id) => doc.channel(id).map_or(Vec::new(), |c| {
            let plane = c.plane.read_rect(rect);
            plane.iter().map(|v| f32::from(*v) / 255.0).collect()
        }),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::mode::ModeRequest;
    use crate::tile::Plane;

    #[test]
    fn inks_come_out_as_they_are_with_the_spot_after_them() {
        let mut doc = Document::new(300, 300, Some([255; 4]));
        doc.convert_mode(&ModeRequest::Cmyk).unwrap();
        let all = doc.canvas();
        let px = vec![[0.8, 0.6, 0.4, 1.0, 0.2]; all.area()];
        doc.active_layer_mut().unwrap().write_whole(all, &px);
        let spot = ChannelKind::Spot {
            color: [255, 0, 0, 255],
            solidity: 50,
        };
        doc.add_channel(Some("Varnish".into()), spot, Plane::new(51));
        let mut plates = of_picture(&doc);
        plates.extend(of_spots(&doc));
        let bytes = samples(&doc, &plates, 1, Way::Amount);
        assert_eq!(bytes.len(), 300 * 300 * 5);
        assert_eq!(bytes[..5], [51, 102, 153, 204, 51]);
        assert_eq!(bytes[bytes.len() - 5..], [51, 102, 153, 204, 51]);
        let light = samples(&doc, &plates, 2, Way::Light);
        assert!(u16::from_be_bytes([light[0], light[1]]).abs_diff(52_428) < 130);
        assert_eq!(u16::from_be_bytes([light[8], light[9]]), 52_428);
    }
}
