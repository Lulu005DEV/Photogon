//! Photoshop's Photo Filter, Channel Mixer, Selective Color and Color Lookup
//! layers, read into Photogon settings.

use ag_psd::psd::*;

use super::Warnings;
use super::adjust_in::int;
use super::raw::Cursor;
use super::raw::setting::{numbered, setting};
use crate::adjust::{Adjustment, Lookup, LookupKind};
use crate::color::{Rgba8, from_f32};

/// The color in the block of a photo filter, by the space it is in.
fn filter_color(block: &[u8]) -> Option<Rgba8> {
    let mut at = Cursor::new(block);
    if at.u16()? != 2 {
        return None;
    }
    let space = at.u16()?;
    Some(numbered(
        space,
        [at.u16()?, at.u16()?, at.u16()?, at.u16()?],
    ))
}

pub fn photo_filter(p: &PhotoFilterAdjustment, block: Option<&[u8]>) -> Adjustment {
    let warming = [236, 138, 0, 255];
    let color = |c: &Color| {
        let [r, g, b] = setting(c);
        from_f32([r, g, b, 1.0])
    };
    // A part of 1; Photogon used to write a hundred times as much.
    let density = match p.density.unwrap_or(0.25) {
        d if d <= 1.0 => d * 100.0,
        d => d,
    };
    Adjustment::PhotoFilter {
        colour: block
            .and_then(filter_color)
            .or_else(|| p.color.as_ref().map(color))
            .unwrap_or(warming),
        density: int(Some(density)).clamp(0, 100),
        keep_luminosity: p.preserve_luminosity.unwrap_or(true),
    }
}

fn row(c: Option<&ChannelMixerChannel>, own: usize) -> [i32; 4] {
    match c {
        Some(c) => [c.red, c.green, c.blue, c.constant].map(|v| int(Some(v))),
        None => std::array::from_fn(|i| if i == own { 100 } else { 0 }),
    }
}

pub fn channel_mixer(m: &ChannelMixerAdjustment) -> Adjustment {
    let grey = m.gray.as_ref().map_or([40, 40, 20, 0], |g| {
        [g.red, g.green, g.blue, g.constant].map(|v| int(Some(v)))
    });
    Adjustment::ChannelMixer {
        mono: m.monochrome == Some(true),
        rows: [
            row(m.red.as_ref(), 0),
            row(m.green.as_ref(), 1),
            row(m.blue.as_ref(), 2),
            grey,
        ],
        inks: None,
    }
}

pub fn selective_color(s: &SelectiveColorAdjustment) -> Adjustment {
    let shift = |c: &Option<Cmyk>| {
        c.as_ref().map_or([0; 4], |c| {
            [c.c, c.m, c.y, c.k].map(|v| int(Some(v)).clamp(-100, 100))
        })
    };
    Adjustment::SelectiveColor {
        relative: s.mode != Some(SelectiveColorMode::Absolute),
        shifts: [
            shift(&s.reds),
            shift(&s.yellows),
            shift(&s.greens),
            shift(&s.cyans),
            shift(&s.blues),
            shift(&s.magentas),
            shift(&s.whites),
            shift(&s.neutrals),
            shift(&s.blacks),
        ],
    }
}

/// `None` (with a warning) unless the table is a `.cube` or `.3dl` file, or a
/// profile, that is stored inside the layer.
pub fn color_lookup(
    c: &ColorLookupAdjustment,
    layer: &str,
    warnings: &mut Warnings,
) -> Option<Adjustment> {
    let kind = match c.lut_format {
        Some(LutFormat::Cube) => LookupKind::Cube,
        Some(LutFormat::ThreeDl) => LookupKind::ThreeDl,
        _ => {
            let name = c.name.clone().unwrap_or_default();
            // Photoshop's own tables are named by where they were installed.
            let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
            let made = c.profile.as_ref().and_then(|p| Lookup::from_link(name, p));
            if made.is_none() {
                warnings.layer(
                    "This kind of color lookup is not known; it is skipped",
                    layer,
                );
            }
            return made.map(Adjustment::ColorLookup);
        }
    };
    let Some(bytes) = c
        .lut3d_file_data
        .as_ref()
        .filter(|_| c.lookup_type == Some(ColorLookupType::Lut3D))
    else {
        warnings.layer(
            "This color lookup has no table inside the file; it is skipped",
            layer,
        );
        return None;
    };
    let name = c
        .lut3d_file_name
        .clone()
        .or_else(|| c.name.clone())
        .unwrap_or_default();
    let lookup = Lookup::new(&name, kind, String::from_utf8_lossy(bytes).into_owned());
    if lookup.table().is_none() {
        warnings.layer(
            "The color lookup table could not be read; it is skipped",
            layer,
        );
        return None;
    }
    Some(Adjustment::ColorLookup(lookup))
}
