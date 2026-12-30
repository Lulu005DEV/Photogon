//! PSD adjustments whose settings need translating.

use ag_psd::psd::*;

use super::Warnings;
use super::adjust_in::int;
use super::adjust_more::COLORIZE;
use super::fx::Notes;
use super::gradient::{map_noise, ramp_of, true_places};
use super::raw::Cursor;
use super::raw::setting::numbered;
use crate::adjust::{Adjustment, hue_sat};
use crate::color::Rgba8;
use crate::fill::ColorRamp;

pub fn hue_saturation(h: &HueSaturationAdjustment) -> Adjustment {
    let channels = [
        &h.reds,
        &h.yellows,
        &h.greens,
        &h.cyans,
        &h.blues,
        &h.magentas,
    ];
    let mut limits = hue_sat::LIMITS;
    for (own, c) in limits.iter_mut().zip(&channels) {
        // A record of four zeros was never filled in.
        let set = c.as_ref().map(|c| [c.a, c.b, c.c, c.d]);
        if let Some(set) = set.filter(|v| *v != [0.0; 4]) {
            *own = set.map(|v| v.clamp(-360.0, 720.0) as i16);
        }
    }
    let limits = (limits != hue_sat::LIMITS).then(|| Box::new(limits));
    let shifts: [[i32; 3]; 6] = std::array::from_fn(|i| {
        channels[i].as_ref().map_or([0; 3], |c| {
            [c.hue, c.saturation, c.lightness].map(|v| int(Some(v)))
        })
    });
    let ranges = (shifts != [[0; 3]; 6]).then(|| Box::new(shifts));
    let m = h.master.clone().unwrap_or_default();
    if m.a >= COLORIZE {
        Adjustment::HueSaturation {
            // The slider goes around once, from 0.
            hue: int(Some(m.b)).rem_euclid(360),
            saturation: int(Some((m.c - 50.0) * 2.0)),
            lightness: int(Some(m.d)),
            colorize: true,
            ranges,
            limits,
        }
    } else {
        Adjustment::HueSaturation {
            hue: int(Some(m.hue)),
            saturation: int(Some(m.saturation)),
            lightness: int(Some(m.lightness)),
            colorize: false,
            ranges,
            limits,
        }
    }
}

pub fn black_white(b: &BlackAndWhiteAdjustment) -> Adjustment {
    let tint = if b.use_tint == Some(true) {
        b.tint_color.as_ref().and_then(rgba)
    } else {
        None
    };
    Adjustment::BlackWhite {
        weights: [int(b.reds), int(b.greens), int(b.blues)],
        others: Some([int(b.yellows), int(b.cyans), int(b.magentas)]),
        tint,
    }
}

fn rgba(color: &Color) -> Option<Rgba8> {
    let byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    match color {
        Color::Rgb(c) => Some([byte(c.r), byte(c.g), byte(c.b), 255]),
        Color::Rgba(c) => Some([byte(c.r), byte(c.g), byte(c.b), 255]),
        _ => None,
    }
}

/// The colors of a gradient map's stops as they are in its block, where the
/// numbers mean what the color space beside them says.
fn stop_colors(block: &[u8]) -> Option<Vec<[u8; 4]>> {
    let mut at = Cursor::new(block);
    let version = at.u16()?;
    at.u16()?; // reversed, dithered
    if version == 3 {
        at.u32()?; // how colors are mixed
    }
    let name = at.u32()? as usize;
    at.take(name.checked_mul(2)?)?;
    let count = at.u16()?;
    let one = |_| {
        at.take(8)?; // place and middle
        let space = at.u16()?;
        let v = [at.u16()?, at.u16()?, at.u16()?, at.u16()?];
        at.u16()?;
        Some(numbered(space, v))
    };
    (0..count).map(one).collect()
}

pub fn gradient_map(
    g: &GradientMapAdjustment,
    block: Option<&[u8]>,
    layer: &str,
    warnings: &mut Warnings,
) -> Adjustment {
    let mut notes = Notes { layer, warnings };
    let mut colors = g.color_stops.clone().unwrap_or_default();
    let exact = block.and_then(stop_colors).unwrap_or_default();
    if exact.len() == colors.len() {
        for (stop, [r, g, b, _]) in colors.iter_mut().zip(exact) {
            let [r, g, b] = [r, g, b].map(f64::from);
            stop.color = Color::Rgb(Rgb { r, g, b });
        }
    }
    true_places(&mut colors, g.smoothness, |s| &mut s.location);
    let mut ramp = ramp_of(&mut notes, &colors, &[], g.smoothness, g.method);
    if g.gradient_type == GradientMapType::Noise {
        ramp = map_noise(&mut notes, g);
    } else if colors.len() < 2 {
        warnings.layer(
            "This gradient map is not a plain list of colors; it is read as black to white",
            layer,
        );
        ramp = ColorRamp::grey();
    }
    ramp.tidy();
    if g.reverse == Some(true) {
        ramp.reverse();
    }
    let faded = g.opacity_stops.iter().flatten().any(|s| s.opacity < 0.999);
    if faded {
        warnings.layer(
            "The transparency stops of a gradient map are not used",
            layer,
        );
    }
    let (dark, light) = match (ramp.stops.first(), ramp.stops.last()) {
        (Some(a), Some(b)) => (a.color, b.color),
        _ => ([0, 0, 0, 255], [255, 255, 255, 255]),
    };
    // Two colours at the very ends need no ramp, and stay readable by 0.1.0.
    let plain = ramp == ColorRamp::two(dark, light);
    Adjustment::GradientMap {
        dark,
        light,
        ramp: (!plain).then_some(ramp),
    }
}
