//! The flattened picture as an image of a PDF, in the picture's own colors.

use pdf_writer::types::Predictor;
use pdf_writer::{Filter, Name, Pdf, Ref};

use super::Refs;
use super::samples::{bleed, deflate, up_rows};
use super::spaces::{Colors, Spots};
use crate::depth::Depth;
use crate::doc::Document;
use crate::io::embed::Embed;
use crate::io::plates::{self, Plate, Way, samples};
use crate::io::{IoError, icc};

/// What was put into the file.
pub(in crate::io) struct Made {
    /// The images by name, to be drawn over each other.
    pub images: Vec<(String, Ref)>,
    pub space: Colors,
    pub notes: Vec<String>,
}

/// Writes the flattened picture with its transparency, its profile and its
/// spot channels. `print` is for printers: nothing in it is left to guess.
pub(in crate::io) fn picture(
    pdf: &mut Pdf,
    refs: &mut Refs,
    doc: &Document,
    embed: &Embed,
    print: bool,
) -> Result<Made, IoError> {
    let mut notes = Vec::new();
    let profile = embed.icc.filter(|b| icc::fits(b, &doc.info.mode));
    if embed.icc.is_some() && profile.is_none() {
        notes.push("The color profile is for other colors, so it was not put in the PDF.".into());
    }
    let mut colors = Colors::of(doc, profile, print);
    let mut spots = plates::of_spots(doc);
    let mut picture = plates::of_picture(doc);
    if colors.takes_spots() {
        // All inks together, the spot colors first.
        let all = if colors.is_only_spots() {
            picture.append(&mut spots);
            Spots::of(doc, &picture)
        } else {
            let found = Spots::of(doc, &spots);
            picture.splice(0..0, spots.drain(..));
            found
        };
        if !all.names.is_empty() {
            colors = Colors::Plates(Box::new(colors), all);
        }
    }
    let size = (doc.width as usize, doc.height as usize);
    let wide = if doc.depth == Depth::Eight { 1 } else { 2 };
    let clear = samples(doc, &[plates::coverage()], 1, Way::Light);
    let see_through = clear.iter().any(|a| *a != 255);
    colors.prepare(pdf, refs)?;
    let mut bytes = samples(doc, &picture, wide, colors.way());
    if see_through {
        bleed(&mut bytes, &clear, size.0, picture.len() * wide);
    }
    let first = refs.next();
    let mask = see_through.then(|| refs.next());
    let each = (picture.len(), wide);
    image(pdf, first, &bytes, size, each, |x| {
        colors.write(x.insert(Name(b"ColorSpace")));
        if let Some(mask) = mask {
            x.s_mask(mask);
        }
    })?;
    if let Some(mask) = mask {
        image(pdf, mask, &clear, size, (1, 1), |x| {
            x.color_space().device_gray();
        })?;
    }
    let mut images = vec![("Im0".to_owned(), first)];
    // Beside RGB, gray and Lab, spot inks are images of their own.
    for (n, spot) in spots.iter().enumerate() {
        let id = one_ink(pdf, refs, doc, spot, size)?;
        images.push((format!("Im{}", n + 1), id));
    }
    Ok(Made {
        images,
        space: colors,
        notes,
    })
}

fn one_ink(
    pdf: &mut Pdf,
    refs: &mut Refs,
    doc: &Document,
    spot: &Plate,
    size: (usize, usize),
) -> Result<Ref, IoError> {
    let one = std::slice::from_ref(spot);
    let mut colors = Colors::Plates(Box::new(Colors::Nothing), Spots::of(doc, one));
    colors.prepare(pdf, refs)?;
    let bytes = samples(doc, one, 1, Way::Amount);
    let id = refs.next();
    image(pdf, id, &bytes, size, (1, 1), |x| {
        colors.write(x.insert(Name(b"ColorSpace")));
    })?;
    Ok(id)
}

fn image(
    pdf: &mut Pdf,
    id: Ref,
    bytes: &[u8],
    (w, h): (usize, usize),
    (count, wide): (usize, usize),
    more: impl FnOnce(&mut pdf_writer::writers::ImageXObject),
) -> Result<(), IoError> {
    let packed = deflate(&up_rows(bytes, w * count * wide))?;
    let mut x = pdf.image_xobject(id, &packed);
    x.width(w as i32).height(h as i32);
    x.filter(Filter::FlateDecode);
    x.bits_per_component(8 * wide as i32);
    more(&mut x);
    x.decode_parms()
        .predictor(Predictor::PngUp)
        .colors(count as i32)
        .bits_per_component(8 * wide as i32)
        .columns(w as i32);
    Ok(())
}
