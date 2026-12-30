//! Files made here by the published layouts. Some that Photoshop wrote are
//! tried when `PHOTOGON_PRESETS` names a folder with some.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::doc::{ColorOverlay, DropShadow, Layer, PatternOverlay};
use crate::fill::{PatternFill, PatternRef};
use crate::io::psd;

fn be16(all: &[u16]) -> Vec<u8> {
    all.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn unicode(text: &str) -> Vec<u8> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    [(units.len() as u32).to_be_bytes().to_vec(), be16(&units)].concat()
}

#[test]
fn swatches_have_their_names_and_colors() {
    let red = [0u16, 65_535, 0, 0, 0];
    let ink = [2u16, 65_535, 65_535, 65_535, 0];
    let mut file = be16(&[1, 2]);
    file.extend(be16(&red));
    file.extend(be16(&ink));
    file.extend(be16(&[2, 2]));
    file.extend([be16(&red), unicode("Fire")].concat());
    file.extend([be16(&ink), unicode("Ink")].concat());
    let Presets::Swatches(all) = read(&file, "ACO").unwrap() else {
        panic!("swatches expected");
    };
    assert_eq!((all.len(), all[0].name.as_str()), (2, "Fire"));
    assert_eq!(all[0].color, [255, 0, 0, 255]);
    assert!(all[1].color[..3].iter().all(|v| *v < 70), "black ink");
    let table: Vec<u8> = (0..768).map(|i| (i / 3) as u8).collect();
    let grays = read(&table, "act").unwrap();
    assert_eq!(grays.count(), 256);
    assert!(read(b"nonsense", "aco").is_err() && read(b"ASEF", "ase").is_err());
}

#[test]
fn curves_and_levels_come_from_their_files() {
    let mut file = be16(&[4, 2, 3, 0, 0, 160, 128, 255, 255]);
    file.extend(be16(&[2, 10, 0, 255, 250]));
    let set = curves(&file).unwrap();
    assert_eq!(set[0], [(0, 0), (128, 160), (255, 255)]);
    assert_eq!(set[1], [(0, 10), (250, 255)]);
    assert_eq!(set[2], straight()[2]);
    let mut file = be16(&[2, 12, 240, 5, 250, 135]);
    file.extend(be16(&[0, 255, 0, 255, 100].repeat(28)));
    let set = levels(&file).unwrap();
    assert_eq!((set[0].black, set[0].white), (12, 240));
    assert!((set[0].gamma - 1.35).abs() < 1e-4 && set[0].out_white == 250);
    assert!(curves(&[0, 9]).is_err() && levels(&[0, 9]).is_err());
}

fn straight() -> crate::adjust::CurvesSet {
    crate::adjust::straight_curves()
}

/// A block of the PSD made of `doc`, by its key.
fn block(doc: &Document, key: &[u8; 4]) -> Vec<u8> {
    let (file, _) = psd::to_bytes(doc).unwrap();
    let mark = [b"8BIM".as_slice(), key].concat();
    let at = file.windows(8).position(|w| w == mark).unwrap() + 8;
    let long = u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
    file[at + 4..at + 4 + long].to_vec()
}

use crate::doc::Document;

/// A layer with a shadow, a color and a pattern, and the picture's pattern.
fn styled() -> Document {
    let mut doc = Document::new(600, 400, None);
    let px: Vec<[u8; 4]> = (0..64).map(|i| [i * 4, 100, 200, 255]).collect();
    let pattern = doc.define_pattern("Weave", 8, 8, px).unwrap();
    let mut layer = Layer::raster(doc.allocate_id(), "Any");
    layer.props.effects.drop_shadow = vec![DropShadow {
        distance: 21.0,
        size: 34.0,
        ..DropShadow::default()
    }];
    layer.props.effects.color_overlay = vec![ColorOverlay {
        color: [10, 200, 30, 255],
        ..ColorOverlay::default()
    }];
    layer.props.effects.pattern_overlay = Some(PatternOverlay {
        pattern: PatternFill {
            pattern: PatternRef::Doc(pattern),
            scale: 50.0,
            ..PatternFill::default()
        },
        ..PatternOverlay::default()
    });
    doc.insert_top(layer);
    doc
}

#[test]
fn styles_come_with_their_patterns() {
    let doc = styled();
    let patterns = block(&doc, b"Patt");
    let effects = block(&doc, b"lfx2");
    // In a style file the effects are one of the settings of a style.
    let about = [
        16u32.to_be_bytes().to_vec(),
        unicode(""),
        b"\0\0\0\0null\0\0\0\x01\0\0\0\0Nm  TEXT".to_vec(),
        unicode("Sign"),
    ]
    .concat();
    let look = [
        16u32.to_be_bytes().to_vec(),
        unicode(""),
        b"\0\0\0\0Styl\0\0\0\x01\0\0\0\0LefxObjc".to_vec(),
        effects[8..].to_vec(),
    ]
    .concat();
    let own = [about, look].concat();
    let mut file = be16(&[2]);
    file.extend(b"8BSL");
    file.extend(be16(&[3]));
    file.extend((patterns.len() as u32).to_be_bytes());
    file.extend(&patterns);
    file.extend(1u32.to_be_bytes());
    file.extend((own.len() as u32).to_be_bytes());
    file.extend(own);
    let Presets::Styles(all) = read(&file, "asl").unwrap() else {
        panic!("styles expected");
    };
    let style = &all[0];
    assert_eq!((all.len(), style.name.as_str()), (1, "Sign"));
    assert_eq!(style.effects.drop_shadow[0].size, 34.0);
    assert_eq!(style.effects.color_overlay[0].color, [10, 200, 30, 255]);
    assert_eq!((style.patterns.len(), style.patterns[0].w), (1, 8));
    assert!(read(&file[..file.len() / 2], "asl").is_err());
}

#[test]
fn patterns_stand_one_after_the_other() {
    let doc = styled();
    let block = block(&doc, b"Patt");
    let long = u32::from_be_bytes(block[..4].try_into().unwrap()) as usize;
    let one = &block[4..4 + long];
    let mut file = b"8BPT".to_vec();
    file.extend(be16(&[1, 0, 2]));
    file.extend(one);
    file.extend(one);
    let Presets::Patterns(all) = read(&file, "pat").unwrap() else {
        panic!("patterns expected");
    };
    assert_eq!((all.len(), all[1].name.as_str()), (2, "Weave"));
    assert_eq!(all[1].pixels[63], [252, 100, 200, 255]);
}

#[test]
fn real_files_are_read() {
    let Ok(folder) = std::env::var("PHOTOGON_PRESETS") else {
        return;
    };
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let ending = path.extension().unwrap().to_string_lossy().into_owned();
        let made = read(&std::fs::read(&path).unwrap(), &ending).unwrap();
        println!("{}: {}", path.display(), made.count());
        match made {
            Presets::Gradients(all) => {
                for g in &all {
                    println!("  {} {} stops", g.name, g.ramp.stops.len());
                }
            }
            Presets::Shapes(all) => {
                for s in &all {
                    println!("  {} {} {:.2}", s.name, s.commands.len(), s.aspect);
                }
            }
            Presets::Swatches(all) => println!("  {:?}", &all[..4.min(all.len())]),
            _ => {}
        }
    }
}
