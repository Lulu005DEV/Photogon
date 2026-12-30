//! The color spaces of images, spot inks included.

use pdf_writer::writers::ColorSpace;
use pdf_writer::{Filter, Name, Obj, Pdf, Ref};

use super::Refs;
use super::samples::deflate;
use super::tint::{function, tint};
use crate::cms::{Profile, Way as Turn, press_for};
use crate::color::to_f32;
use crate::doc::Document;
use crate::io::IoError;
use crate::io::plates::{Plate, Way};
use crate::mode::ColorMode;

/// The white of the light Lab numbers are for.
const D50: [f32; 3] = [0.9642, 1.0, 0.8249];

/// A profile, and where it went in the file.
pub struct Icc {
    bytes: Vec<u8>,
    count: i32,
    id: Option<Ref>,
}

/// What the samples of an image mean.
pub enum Colors {
    DeviceRgb,
    DeviceGray,
    DeviceCmyk,
    Lab,
    Icc(Icc),
    /// No process colors: only inks with names.
    Nothing,
    /// Named inks, then the process colors.
    Plates(Box<Colors>, Spots),
}

/// Inks with names, and what stands for them where there is no such ink.
pub struct Spots {
    pub names: Vec<Vec<u8>>,
    /// Cyan, magenta, yellow and black amounts.
    instead: Vec<[f32; 4]>,
    /// The function for all of them, and one for each.
    all: Option<Ref>,
    each: Vec<Ref>,
}

impl Spots {
    pub fn of(doc: &Document, plates: &[Plate]) -> Self {
        let profile = doc.press_profile();
        let press = profile.and_then(|p| press_for(&p, Turn::default()));
        let mut names: Vec<Vec<u8>> = Vec::new();
        let mut instead = Vec::new();
        for plate in plates {
            // These two mean something else in a PDF.
            let mut name = match plate.name.trim() {
                "" | "All" | "None" => "Spot".to_owned(),
                name => name.to_owned(),
            };
            while names.iter().any(|n| *n == name.as_bytes()) {
                name.push('+');
            }
            names.push(name.into_bytes());
            let color = plate.ink.unwrap_or_default().color;
            let inks = press.as_ref().map(|p| p.separate(&[to_f32(color)])[0]);
            instead.push(inks.unwrap_or([0.0, 0.0, 0.0, 1.0]));
        }
        Self {
            names,
            instead,
            all: None,
            each: Vec::new(),
        }
    }
}

impl Colors {
    pub fn of(doc: &Document, profile: Option<&[u8]>, print: bool) -> Self {
        let icc = |bytes: &[u8], count| {
            Self::Icc(Icc {
                bytes: bytes.to_vec(),
                count,
                id: None,
            })
        };
        match doc.info.mode {
            // For printers the numbers are those of the output intent.
            ColorMode::Cmyk if print => Self::DeviceCmyk,
            ColorMode::Cmyk => profile.map_or(Self::DeviceCmyk, |b| icc(b, 4)),
            ColorMode::Lab => Self::Lab,
            ColorMode::Multichannel => Self::Nothing,
            ColorMode::Gray | ColorMode::Bitmap => match profile {
                Some(b) if &b[16..20] == b"GRAY" => icc(b, 1),
                _ => Self::DeviceGray,
            },
            _ => match profile {
                Some(b) => icc(b, 3),
                None if print => icc(Profile::srgb().bytes(), 3),
                None => Self::DeviceRgb,
            },
        }
    }

    /// Whether spot inks can be in the same image.
    pub fn takes_spots(&self) -> bool {
        self.is_only_spots()
            || matches!(self, Self::DeviceCmyk)
            || matches!(self, Self::Icc(i) if i.count == 4)
    }

    pub fn is_only_spots(&self) -> bool {
        matches!(self, Self::Nothing)
    }

    pub fn way(&self) -> Way {
        match self {
            Self::DeviceCmyk | Self::Nothing | Self::Plates(..) => Way::Amount,
            Self::Icc(i) if i.count == 4 => Way::Amount,
            _ => Way::Light,
        }
    }

    /// Puts what it refers to into the file.
    pub fn prepare(&mut self, pdf: &mut Pdf, refs: &mut Refs) -> Result<(), IoError> {
        match self {
            Self::Icc(icc) => {
                let id = refs.next();
                let packed = deflate(&icc.bytes)?;
                pdf.icc_profile(id, &packed)
                    .n(icc.count)
                    .filter(Filter::FlateDecode);
                icc.id = Some(id);
            }
            Self::Plates(process, spots) => {
                process.prepare(pdf, refs)?;
                let has = !process.is_only_spots();
                let all = refs.next();
                let inputs = spots.names.len() + if has { 4 } else { 0 };
                function(pdf, all, inputs, &tint(&spots.instead, has));
                spots.all = Some(all);
                for ink in &spots.instead {
                    let id = refs.next();
                    function(pdf, id, 1, &tint(&[*ink], false));
                    spots.each.push(id);
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn write(&self, into: Obj) {
        if let Self::Plates(process, spots) = self {
            return plates(into, process, spots);
        }
        let space: ColorSpace = into.start();
        match self {
            Self::DeviceRgb => space.device_rgb(),
            Self::DeviceGray => space.device_gray(),
            Self::Lab => space.lab(D50, None, Some([-128.0, 127.0, -128.0, 127.0])),
            Self::Icc(icc) => match icc.id {
                Some(id) => space.icc_based(id),
                None => space.device_rgb(),
            },
            _ => space.device_cmyk(),
        }
    }

    /// The space a page's transparent parts are mixed in.
    pub fn group(&self, into: Obj) {
        match self {
            Self::Plates(process, _) => process.write(into),
            Self::Lab => Self::DeviceCmyk.write(into),
            other => other.write(into),
        }
    }
}

/// One ink with a name as a color space.
fn separation(into: Obj, process: &Colors, name: &[u8], function: Ref) {
    let mut parts = into.array();
    parts.item(Name(b"Separation"));
    parts.item(Name(name));
    process.write(parts.push());
    parts.item(function);
}

fn plates(into: Obj, process: &Colors, spots: &Spots) {
    let Some(all) = spots.all else {
        return;
    };
    let only = process.is_only_spots();
    if let (true, [name]) = (only, &spots.names[..]) {
        return separation(into, process, name, all);
    }
    let four: [&[u8]; 4] = [b"Cyan", b"Magenta", b"Yellow", b"Black"];
    let four = if only { &four[..0] } else { &four[..] };
    let mut parts = into.array();
    parts.item(Name(b"DeviceN"));
    let names = spots.names.iter().map(Vec::as_slice);
    let names = names.chain(four.iter().copied());
    parts.push().array().items(names.map(Name));
    process.write(parts.push());
    parts.item(all);
    let mut more = parts.push().dict();
    more.pair(Name(b"Subtype"), Name(b"NChannel"));
    {
        let mut each = more.insert(Name(b"Colorants")).dict();
        for (name, id) in spots.names.iter().zip(&spots.each) {
            separation(each.insert(Name(name)), process, name, *id);
        }
    }
    if !only {
        let mut p = more.insert(Name(b"Process")).dict();
        process.write(p.insert(Name(b"ColorSpace")));
        let mut names = p.insert(Name(b"Components")).array();
        names.items(four.iter().map(|n| Name(n)));
    }
}
