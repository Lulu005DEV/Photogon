//! The blocks that `ag-psd` writes well: text and adjustments. It is given
//! nothing but those layers, one after another, and its blocks are taken out
//! of what it makes.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use ag_psd::psd::{Layer as PsdLayer, Psd, WriteOptions};

use super::super::{Warnings, adjust_inks, adjust_out, raw, text_out};
use super::Block;
use super::keep::Compared;
use super::levels::marked;
use super::record::Shape;
use crate::adjust::{Adjustment, LevelsChannel, straight_curves};
use crate::doc::{Document, LayerId, LayerKind};

/// Blocks it adds to every layer; they are written here.
const COMMON: [&[u8; 4]; 12] = [
    b"luni", b"lyid", b"lclr", b"lspf", b"fxrp", b"shmd", b"clbl", b"infx", b"knko", b"lnsr",
    b"lsct", b"lyvr",
];

/// In a grayscale file the curve of the gray channel is stored where red's
/// is in a colour one.
fn one_channel(a: &Adjustment) -> Adjustment {
    let mut out = a.clone();
    match &mut out {
        Adjustment::Levels(all) => {
            let gray = all[0];
            *all = [LevelsChannel::default(); 5];
            all[1] = gray;
        }
        Adjustment::Curves(all) => {
            let gray = std::mem::take(&mut all[0]);
            *all = straight_curves();
            all[1] = gray;
        }
        _ => {}
    }
    out
}

pub fn blocks(
    doc: &Document,
    shape: Shape,
    compared: &Compared,
    warnings: &mut Warnings,
) -> HashMap<LayerId, Vec<Block>> {
    let mut ids = Vec::new();
    let mut layers = Vec::new();
    // Layers that are as they were get their old blocks back.
    for layer in doc.layers().filter(|l| !compared.quiet(l.id)) {
        let mut own = PsdLayer::default();
        let name = &layer.props.name;
        match &layer.props.kind {
            LayerKind::Text(spec) => {
                own.additional_info.text = text_out::data(layer, spec, warnings);
            }
            LayerKind::Adjustment(settings) => {
                let mended = shape.gray().then(|| one_channel(settings));
                let settings = mended.as_ref().unwrap_or(settings);
                let made = adjust_out::adjustment(settings, name, warnings);
                own.additional_info.adjustment = Some(made);
            }
            _ => continue,
        }
        ids.push(layer.id);
        layers.push(own);
    }
    if ids.is_empty() {
        return HashMap::new();
    }
    let psd = Psd {
        width: 1.0,
        height: 1.0,
        children: Some(layers),
        ..Psd::default()
    };
    let options = WriteOptions {
        no_background: Some(true),
        ..WriteOptions::default()
    };
    // A fault in there costs the settings, not the file.
    let file = catch_unwind(AssertUnwindSafe(|| ag_psd::write_psd(&psd, &options)));
    let Ok(file) = file else {
        warnings.file("The settings of text and adjustment layers could not be saved");
        return HashMap::new();
    };
    let Some(read) = raw::parse(&file) else {
        return HashMap::new();
    };
    let own = |(id, layer): (LayerId, &raw::RawLayer)| {
        let blocks = layer.blocks.iter().filter(|b| !COMMON.contains(&&b.0));
        let kind = doc.layer(id).map(|l| &l.props.kind);
        let whole = |(key, data): &raw::Block| {
            let data = if key == b"levl" {
                marked(data)
            } else {
                data.to_vec()
            };
            match kind {
                Some(LayerKind::Adjustment(a)) if shape.colors() == 4 => {
                    (*key, adjust_inks::write(a, key, data))
                }
                _ => (*key, data),
            }
        };
        (id, blocks.map(whole).collect())
    };
    ids.into_iter().zip(&read.layers).map(own).collect()
}
