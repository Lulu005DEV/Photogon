//! Photoshop `.abr` brush files: the old ones (versions 1 and 2) and the new
//! ones (6 to 10), with tips, settings, textures, second tips and folders.
//! The format is described by the authors of public readers of it; Photogon
//! has no word from Adobe on it.

mod names;
mod preset_in;
mod preset_out;
mod reader;
mod tip_in;
mod tip_out;
#[cfg(test)]
mod tip_tests;
mod tips;
mod write;

use std::collections::HashMap;
use std::sync::Arc;

use super::mask_image::Mask;
use super::preset::BrushPreset;
use super::{BrushImages, BrushSettings, TipKind};
use crate::io::psd::{for_brushes, settings};
use reader::{Fail, Reader};

pub use write::write_abr;

/// Presets read from one file at most.
const MOST: usize = 5000;

#[derive(Clone, Debug, Default)]
pub struct AbrFile {
    pub brushes: Vec<BrushPreset>,
    /// What was left out, in words for the person.
    pub notes: Vec<String>,
}

/// The pictures of a file, by the file's own name for each.
#[derive(Default)]
struct Pictures {
    tips: HashMap<String, Arc<Mask>>,
    textures: HashMap<String, Arc<Mask>>,
}

/// Reads a brush file. `stem` names the brushes that have no name.
pub fn read_abr(bytes: &[u8], stem: &str) -> Result<AbrFile, String> {
    let mut r = Reader::new(bytes);
    let version = r.u16().map_err(str::to_owned)?;
    let mut file = AbrFile::default();
    let outcome = match version {
        1 | 2 => old_format(&mut r, version, stem, &mut file),
        6.. => new_format(&mut r, stem, &mut file),
        _ => Err("this is not a Photoshop brush file"),
    };
    // Whatever was read before a problem is still worth having.
    match (outcome, file.brushes.is_empty()) {
        (Err(why), true) => Err(format!("The brush file could not be read: {why}.")),
        (Err(why), false) => {
            file.notes.push(format!("Reading stopped early: {why}."));
            Ok(file)
        }
        (Ok(()), _) => Ok(file),
    }
}

/// A brush that is only a picture.
fn plain(name: String, mask: Arc<Mask>, spacing: f32) -> BrushPreset {
    BrushPreset {
        name,
        folder: String::new(),
        settings: BrushSettings {
            size: mask.w.max(mask.h).max(1) as f32,
            spacing,
            tip: TipKind::Sampled,
            ..BrushSettings::default()
        },
        images: BrushImages {
            tip: Some(mask),
            ..BrushImages::default()
        },
        mixing: None,
    }
}

fn old_format(r: &mut Reader, version: u16, stem: &str, file: &mut AbrFile) -> Result<(), Fail> {
    let count = r.u16()?;
    for n in 0..count {
        let kind = r.u16()?;
        let size = r.u32()? as usize;
        let mut body = Reader::new(r.take(size)?);
        let own = format!("{stem} {}", n + 1);
        let read = match kind {
            1 => tips::computed(&mut body, own),
            2 => tips::old_picture(&mut body, version, own),
            _ => Err("it is of an unknown kind"),
        };
        match read {
            Ok(brush) => file.brushes.push(brush),
            Err(why) => {
                let note = format!("Brush {} was skipped: {why}.", n + 1);
                file.notes.push(note);
            }
        }
    }
    Ok(())
}

fn new_format(r: &mut Reader, stem: &str, file: &mut AbrFile) -> Result<(), Fail> {
    let sub = r.u16()?;
    if sub != 1 && sub != 2 {
        return Err("this version of brush file is not supported");
    }
    let mut sections: Vec<([u8; 4], &[u8])> = Vec::new();
    let mut cut = false;
    while !r.at_end() {
        if r.take(4).ok() != Some(b"8BIM") {
            break;
        }
        let key = r.take(4)?;
        let size = r.u32()? as usize;
        // A file that was cut short still gives what it has.
        cut |= size > r.left();
        let body = r.take(size.min(r.left()))?;
        sections.push(([key[0], key[1], key[2], key[3]], body));
        r.align(4);
    }
    let of = |key: &'static [u8; 4]| {
        let own = sections.iter().filter(move |s| s.0 == *key);
        own.map(|s| s.1)
    };
    let mut pictures = Pictures::default();
    let mut order = Vec::new();
    for body in of(b"samp") {
        tips::samples(body, sub, file, &mut pictures, &mut order);
    }
    for body in of(b"patt") {
        for (id, p) in for_brushes::patterns(body) {
            if let Some(mask) = super::texture_of(&p) {
                pictures.textures.insert(id, Arc::new(mask));
            }
        }
    }
    let folders = of(b"phry").next().map(names::folders);
    let folders = folders.unwrap_or_default();
    let mut presets = false;
    for body in of(b"desc") {
        let Some(all) = for_brushes::record(body) else {
            file.notes
                .push("The settings of the brushes could not be read.".to_owned());
            continue;
        };
        for (n, d) in settings::copies(&all, "Brsh", "").into_iter().enumerate() {
            if file.brushes.len() >= MOST {
                file.notes
                    .push(format!("Only the first {MOST} brushes were read."));
                break;
            }
            presets = true;
            let mut brush = preset_in::preset(d, &pictures, &mut file.notes);
            if brush.name.is_empty() {
                brush.name = format!("{stem} {}", n + 1);
            }
            brush.folder = folders.get(n).cloned().unwrap_or_default();
            file.brushes.push(brush);
        }
    }
    if !presets {
        for (n, id) in order.iter().enumerate() {
            if let Some(mask) = pictures.tips.get(id) {
                let brush = plain(format!("{stem} {}", n + 1), mask.clone(), 0.25);
                file.brushes.push(brush);
            }
        }
    }
    if cut {
        return Err("the file ends too soon");
    }
    Ok(())
}
