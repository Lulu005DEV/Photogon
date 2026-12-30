//! Adjustments of CMYK pictures in PSD: the black that `ag-psd` leaves out of
//! Levels, Curves and Channel Mixer.

use super::raw::{Cursor, RawLayer};
use super::write::Out;
use crate::adjust::{Adjustment, CurvePoints, LevelsChannel, curve_drawn};
use crate::doc::{Layer, LayerKind};
use crate::space::InkRows;

/// Where black's settings are in the lists.
const BLACK: usize = 4;

fn signed(c: &mut Cursor) -> Option<i32> {
    Some(i32::from(c.u16()? as i16))
}

fn level(block: &[u8]) -> Option<LevelsChannel> {
    let mut c = Cursor::new(block.get(2 + BLACK * 10..)?);
    let byte = |v: i32| v.clamp(0, 255) as u8;
    Some(LevelsChannel {
        black: byte(signed(&mut c)?),
        white: byte(signed(&mut c)?),
        out_black: byte(signed(&mut c)?),
        out_white: byte(signed(&mut c)?),
        gamma: (signed(&mut c)? as f32 / 100.0).clamp(0.01, 9.99),
    })
}

fn curve(block: &[u8]) -> Option<CurvePoints> {
    let mut c = Cursor::new(block);
    c.skip(5)?;
    let has = c.u16()?;
    let mut last = None;
    for channel in 0..=BLACK {
        if has & 1 << channel == 0 {
            last = None;
            continue;
        }
        let count = c.u16()?;
        let mut points = Vec::new();
        for _ in 0..count {
            let (output, input) = (signed(&mut c)?, signed(&mut c)?);
            points.push((input.clamp(0, 255) as u8, output.clamp(0, 255) as u8));
        }
        last = Some(points);
    }
    last.filter(|p| p.len() >= 2)
}

/// Rows of the four inks and a constant; Monochrome has one row only.
fn rows(block: &[u8], mono: bool) -> Option<InkRows> {
    let mut c = Cursor::new(block.get(4..)?);
    let mut out: InkRows =
        std::array::from_fn(|r| std::array::from_fn(|i| 100 * i32::from(r == i)));
    out[BLACK] = [0, 0, 0, 100, 0];
    let places = if mono { BLACK..BLACK + 1 } else { 0..BLACK };
    for at in places {
        for v in &mut out[at] {
            *v = signed(&mut c)?.clamp(-200, 200);
        }
    }
    Some(out)
}

/// Fills in what is missing in the layer's settings.
pub fn read(layer: &mut Layer, record: &RawLayer) {
    let LayerKind::Adjustment(a) = &mut layer.props.kind else {
        return;
    };
    match a.as_mut() {
        Adjustment::Levels(all) => {
            if let Some(black) = record.block(b"levl").and_then(level) {
                all[BLACK] = black;
            }
        }
        Adjustment::Curves(all) => {
            if let Some(black) = record.block(b"curv").and_then(curve) {
                all[BLACK] = black;
            }
        }
        Adjustment::ChannelMixer { mono, inks, .. } => {
            let found = record.block(b"mixr").and_then(|b| rows(b, *mono));
            *inks = found.map(Box::new);
        }
        _ => {}
    }
}

/// The block `key` of an adjustment with its black in it, made from the one
/// without.
pub fn write(a: &Adjustment, key: &[u8; 4], data: Vec<u8>) -> Vec<u8> {
    let mut out = Out::default();
    match (a, key) {
        (Adjustment::Levels(all), b"levl") => {
            let black = &all[BLACK];
            let mut data = data;
            let mut own = Out::default();
            for v in [black.black, black.white, black.out_black, black.out_white] {
                own.u16(u16::from(v));
            }
            own.u16((black.gamma * 100.0).round() as u16);
            if let Some(place) = data.get_mut(2 + BLACK * 10..2 + BLACK * 10 + 10) {
                place.copy_from_slice(&own.bytes);
            }
            return data;
        }
        (Adjustment::Curves(all), b"curv") => {
            let points = all.each_ref().map(|c| curve_drawn::pointed(c));
            let one = |out: &mut Out, points: &[(u8, u8)]| {
                out.u16(points.len() as u16);
                for (input, output) in points {
                    out.u16(u16::from(*output));
                    out.u16(u16::from(*input));
                }
            };
            out.u8(0);
            [1, 0, (1 << points.len()) - 1]
                .into_iter()
                .for_each(|v| out.u16(v));
            points.iter().for_each(|p| one(&mut out, p));
            out.put(b"Crv ");
            [4, 0, points.len() as u16]
                .into_iter()
                .for_each(|v| out.u16(v));
            for (i, p) in points.iter().enumerate() {
                out.u16(i as u16);
                one(&mut out, p);
            }
            out.zeros(2);
        }
        (Adjustment::ChannelMixer { mono, inks, .. }, b"mixr") => {
            let Some(rows) = inks else {
                return data;
            };
            out.u16(1);
            out.u16(u16::from(*mono));
            let places = if *mono { BLACK..BLACK + 1 } else { 0..BLACK };
            for v in rows[places].iter().flatten() {
                out.u16(*v as i16 as u16);
            }
            // Room for as many rows as an RGB file has.
            while out.bytes.len() < data.len() {
                out.u16(0);
            }
        }
        _ => return data,
    }
    out.bytes
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::adjust::straight_curves;

    #[test]
    fn blacks_come_back_as_they_were_written() {
        let mut set: crate::adjust::LevelsSet = Default::default();
        set[4].gamma = 1.4;
        set[4].out_white = 200;
        let data = write(&Adjustment::Levels(set), b"levl", vec![0; 292]);
        assert_eq!(level(&data).unwrap(), set[4]);
        let mut curves = straight_curves();
        curves[4] = vec![(0, 20), (120, 90), (255, 250)];
        let data = write(&Adjustment::Curves(curves.clone()), b"curv", Vec::new());
        assert_eq!(curve(&data).unwrap(), curves[4]);
        let mut inks: InkRows = [[0; 5]; 5];
        inks[3] = [10, -20, 30, 80, 5];
        let mixer = Adjustment::ChannelMixer {
            mono: false,
            rows: [[0; 4]; 4],
            inks: Some(Box::new(inks)),
        };
        let data = write(&mixer, b"mixr", vec![0; 44]);
        assert_eq!(data.len(), 44);
        assert_eq!(rows(&data, false).unwrap()[3], inks[3]);
    }
}
