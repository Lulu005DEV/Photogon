//! Pictures in other color modes, written to files and read again.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use photogon_core::doc::ChannelKind;
use photogon_core::io::{self, ExportFormat, Options};
use photogon_core::mode::{ColorMode, ModeRequest};
use photogon_core::tile::{InkPx, Plane};
use photogon_core::{Depth, Document, IRect, Layer, LayerId, Pixels};

pub const SPOT: ChannelKind = ChannelKind::Spot {
    color: [255, 102, 0, 255],
    solidity: 40,
};

/// Where the files go: somewhere to look at them with other programs if
/// `PHOTOGON_FILES_OUT` says so.
pub fn place(name: &str) -> PathBuf {
    let own = std::env::temp_dir().join(format!("photogon-ink-files-{}", std::process::id()));
    let dir = std::env::var_os("PHOTOGON_FILES_OUT").map_or(own, PathBuf::from);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

/// Values that move across and down, all of them different.
pub fn numbers(area: IRect, clear: bool) -> Vec<InkPx> {
    let one = |i: usize| {
        let (x, y) = (i as i32 % area.w, i as i32 / area.w);
        let (u, v) = (x as f32 / area.w as f32, y as f32 / area.h as f32);
        let a = if clear && x < 8 { 0.5 } else { 1.0 };
        [
            0.1 + 0.8 * u,
            0.9 - 0.7 * v,
            0.2 + 0.5 * u * v,
            a,
            1.0 - 0.6 * v,
        ]
    };
    (0..area.area()).map(one).collect()
}

pub fn picture(mode: &ModeRequest, depth: Depth, clear: bool) -> Document {
    let mut doc = Document::new(48, 40, Some([255; 4]));
    doc.set_depth(depth);
    doc.convert_mode(mode).unwrap();
    let area = doc.canvas();
    if doc.info.mode != ColorMode::Multichannel {
        let mut px = numbers(area, clear);
        if doc.info.mode != ColorMode::Cmyk {
            px.iter_mut().for_each(|p| p[4] = 1.0);
        }
        if doc.info.mode == ColorMode::Gray {
            px.iter_mut().for_each(|p| (p[1], p[2]) = (p[0], p[0]));
        }
        if clear {
            doc.layer_from_background("Layer 0");
        }
        doc.active_layer_mut().unwrap().write_whole(area, &px);
    } else {
        for (n, id) in doc.root().to_vec().into_iter().enumerate() {
            let px: Vec<InkPx> = numbers(area, false)
                .iter()
                .map(|p| [p[n % 3], p[n % 3], p[n % 3], 1.0, 1.0])
                .collect();
            doc.layer_mut(id).unwrap().write_whole(area, &px);
        }
    }
    doc
}

pub fn fill(plane: &mut Plane<u8>, rect: IRect, v: u8) {
    plane.write_rect(rect, &vec![v; rect.area()]);
}

pub fn above(doc: &mut Document) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), "Above");
    layer.pixels = Pixels::new(doc.store());
    doc.insert_top(layer)
}

pub fn whole(doc: &Document) -> Vec<InkPx> {
    photogon_core::composite::render_whole(doc, doc.canvas())
}

/// The largest difference, colors weighed by how much of them there is.
pub fn apart(a: &[InkPx], b: &[InkPx]) -> f32 {
    assert_eq!(a.len(), b.len());
    let one = |(a, b): (&InkPx, &InkPx)| {
        (0..5).fold(0.0f32, |far, k| {
            let by = if k == 3 { 1.0 } else { a[3] };
            far.max((a[k] - b[k]).abs() * by)
        })
    };
    a.iter().zip(b).map(one).fold(0.0, f32::max)
}

pub fn there_and_back(doc: &Document, name: &str, format: ExportFormat, o: Options) -> Document {
    let path = place(name);
    io::export_with(doc, &path, format, o).unwrap();
    back(&path)
}

pub fn back(path: &Path) -> Document {
    let loaded = io::open(path).unwrap();
    assert_eq!(loaded.warnings, Vec::<String>::new(), "{}", path.display());
    loaded.doc
}
