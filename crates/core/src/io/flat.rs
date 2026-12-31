//! Plain 8-bit picture files from the image crate: GIF, BMP and TGA.

use image::ExtendedColorType;
use image::codecs::bmp::BmpEncoder;
use image::codecs::gif::GifEncoder;

use super::{IoError, embed::Embed, options::Options, png_out};
use crate::color::Rgba8;
use crate::composite::flatten;
use crate::doc::Document;

/// GIF, TGA and BMP all count in 16 bits or less.
const MAX_SIDE: u32 = 65_535;

fn check_size(doc: &Document, name: &str) -> Result<(), IoError> {
    if doc.width > MAX_SIDE || doc.height > MAX_SIDE {
        return Err(IoError::Unsupported(format!(
            "{name} is limited to {MAX_SIDE} pixels per side"
        )));
    }
    Ok(())
}

/// A still GIF: at most 256 colours, and each pixel either solid or empty.
pub fn gif(doc: &Document, o: &Options) -> Result<Vec<u8>, IoError> {
    check_size(doc, "GIF")?;
    let mut pixels = if o.dither || o.colors < 256 {
        // The encoder keeps a picture of 256 colors or fewer as it is.
        let made = png_out::in_palette(doc, o.colors, o.dither);
        let color = |i: &u8| match made.colors.get(usize::from(*i)) {
            Some(c) if made.empty != Some(*i) => [c[0], c[1], c[2], 255],
            _ => [0; 4],
        };
        made.at.iter().map(color).collect()
    } else {
        flatten(doc)
    };
    for p in &mut pixels {
        *p = if p[3] < 128 {
            [0; 4]
        } else {
            [p[0], p[1], p[2], 255]
        };
    }
    let mut out = Vec::new();
    // The palette search samples every n-th pixel; 1 is the best and slowest.
    // Big pictures take a coarser search so that saving does not take minutes.
    let area = u64::from(doc.width) * u64::from(doc.height);
    let speed = match area {
        0..=1_000_000 => 1,
        1_000_001..=4_000_000 => 5,
        _ => 10,
    };
    GifEncoder::new_with_speed(&mut out, speed).encode(
        pixels.as_flattened(),
        doc.width,
        doc.height,
        ExtendedColorType::Rgba8,
    )?;
    Ok(out)
}

/// A 32-bit BMP with its alpha channel and resolution.
pub fn bmp(doc: &Document, embed: &Embed) -> Result<Vec<u8>, IoError> {
    let pixels = flatten(doc);
    let mut out = Vec::new();
    BmpEncoder::new(&mut out).encode(
        pixels.as_flattened(),
        doc.width,
        doc.height,
        ExtendedColorType::Rgba8,
    )?;
    // The encoder leaves the resolution at zero; it sits at bytes 38 to 45 of
    // the 40-byte header and of the longer ones that start with it.
    if out.len() > 46 && out[14] >= 40 {
        let per_metre = (f64::from(embed.dpi) / 0.0254).round().clamp(0.0, 2.0e9) as i32;
        out[38..42].copy_from_slice(&per_metre.to_le_bytes());
        out[42..46].copy_from_slice(&per_metre.to_le_bytes());
    }
    Ok(out)
}

/// A 32-bit TGA, run-length compressed. No run goes past the end of its line,
/// which strict readers insist on.
pub fn tga(doc: &Document) -> Result<Vec<u8>, IoError> {
    check_size(doc, "TGA")?;
    let side = |v: u32| u16::try_from(v).unwrap_or(u16::MAX).to_le_bytes();
    let mut out = vec![0u8; 18];
    // Runs of true color, 32 bits of which 8 are coverage, first line on top.
    out[2] = 10;
    out[12..14].copy_from_slice(&side(doc.width));
    out[14..16].copy_from_slice(&side(doc.height));
    (out[16], out[17]) = (32, 0x28);
    for line in flatten(doc).chunks_exact(doc.width as usize) {
        tga_line(line, &mut out);
    }
    out.extend([0; 8]);
    out.extend(b"TRUEVISION-XFILE.\0");
    Ok(out)
}

fn tga_line(line: &[Rgba8], out: &mut Vec<u8>) {
    let turned = |p: &Rgba8| [p[2], p[1], p[0], p[3]];
    let run = |rest: &[Rgba8]| rest.iter().take(128).take_while(|p| **p == rest[0]).count();
    let mut at = 0;
    while at < line.len() {
        let same = run(&line[at..]);
        if same > 1 {
            out.push(127 + same as u8);
            out.extend(turned(&line[at]));
            at += same;
            continue;
        }
        // Single pixels up to where the next run begins.
        let from = at;
        while at < line.len() && at - from < 128 && run(&line[at..]) == 1 {
            at += 1;
        }
        out.push((at - from - 1) as u8);
        out.extend(line[from..at].iter().flat_map(turned));
    }
}
