//! Photogon's Photo Filter, Channel Mixer, Selective Color and Color Lookup
//! settings, written as Photoshop adjustment layers.

use ag_psd::psd::*;

use crate::adjust::{Lookup, LookupKind};
use crate::color::Rgba8;

fn colour(c: Rgba8) -> Color {
    Color::Rgb(Rgb {
        r: f64::from(c[0]),
        g: f64::from(c[1]),
        b: f64::from(c[2]),
    })
}

pub fn photo_filter(c: Rgba8, density: i32, keep: bool) -> PhotoFilterAdjustment {
    PhotoFilterAdjustment {
        color: Some(colour(c)),
        density: Some(f64::from(density) / 100.0),
        preserve_luminosity: Some(keep),
    }
}

pub fn channel_mixer(mono: bool, rows: &[[i32; 4]; 4]) -> ChannelMixerAdjustment {
    let channel = |r: [i32; 4]| {
        Some(ChannelMixerChannel {
            red: f64::from(r[0]),
            green: f64::from(r[1]),
            blue: f64::from(r[2]),
            constant: f64::from(r[3]),
        })
    };
    ChannelMixerAdjustment {
        monochrome: Some(mono),
        red: channel(rows[0]),
        green: channel(rows[1]),
        blue: channel(rows[2]),
        gray: channel(rows[3]),
        ..ChannelMixerAdjustment::default()
    }
}

pub fn selective_color(relative: bool, shifts: &[[i32; 4]; 9]) -> SelectiveColorAdjustment {
    let cmyk = |s: [i32; 4]| {
        Some(Cmyk {
            c: f64::from(s[0]),
            m: f64::from(s[1]),
            y: f64::from(s[2]),
            k: f64::from(s[3]),
        })
    };
    SelectiveColorAdjustment {
        mode: Some(if relative {
            SelectiveColorMode::Relative
        } else {
            SelectiveColorMode::Absolute
        }),
        reds: cmyk(shifts[0]),
        yellows: cmyk(shifts[1]),
        greens: cmyk(shifts[2]),
        cyans: cmyk(shifts[3]),
        blues: cmyk(shifts[4]),
        magentas: cmyk(shifts[5]),
        whites: cmyk(shifts[6]),
        neutrals: cmyk(shifts[7]),
        blacks: cmyk(shifts[8]),
    }
}

pub fn color_lookup(l: &Lookup) -> ColorLookupAdjustment {
    let whole = ColorLookupAdjustment {
        lookup_type: Some(ColorLookupType::Lut3D),
        name: Some(l.name.clone()),
        dither: Some(true),
        ..ColorLookupAdjustment::default()
    };
    let format = match l.kind {
        LookupKind::Cube => LutFormat::Cube,
        LookupKind::ThreeDl => LutFormat::ThreeDl,
        LookupKind::Link => {
            let profile = l.link();
            return ColorLookupAdjustment { profile, ..whole };
        }
    };
    ColorLookupAdjustment {
        lut_format: Some(format),
        data_order: Some(RgbBgrOrder::Rgb),
        table_order: Some(RgbBgrOrder::Rgb),
        lut3d_file_data: Some(l.data.clone().into_bytes()),
        lut3d_file_name: Some(l.name.clone()),
        ..whole
    }
}

/// The adjustments Photoshop keeps only as commands (Replace Color,
/// Equalize) have no layer type; they are written as a neutral Brightness/
/// Contrast layer.
pub fn neutral() -> BrightnessAdjustment {
    BrightnessAdjustment::default()
}
