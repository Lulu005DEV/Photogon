//! Writes one picture per colour mode so a person can look at them. Does
//! nothing unless `PHOTOGON_SAMPLE_DIR` names a folder.

#![allow(clippy::unwrap_used)]

use std::path::Path;

use photogon_core::Document;
use photogon_core::io::{ExportFormat, Options, export_with};
use photogon_core::mode::{BitmapMethod, Duotone, ModeRequest, PaletteKind};

const W: u32 = 240;
const H: u32 = 150;

/// Hue across, lightness down, with a soft round highlight.
fn picture() -> Document {
    let mut doc = Document::new(W, H, Some([255; 4]));
    let canvas = doc.canvas();
    let hsl = |h: f32, l: f32| {
        let a = 0.9 * l.min(1.0 - l);
        let f = |n: f32| {
            let k = (n + h * 12.0) % 12.0;
            l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
        };
        [f(0.0), f(8.0), f(4.0)]
    };
    let pixels: Vec<[f32; 4]> = (0..H)
        .flat_map(|y| {
            (0..W).map(move |x| {
                let (u, v) = (x as f32 / (W - 1) as f32, y as f32 / (H - 1) as f32);
                let [r, g, b] = hsl(u, 0.9 - 0.8 * v);
                let d = ((u - 0.5).powi(2) * 2.0 + (v - 0.45).powi(2)).sqrt();
                let glow = (1.0 - d * 3.0).clamp(0.0, 1.0).powi(2) * 0.45;
                [r + glow, g + glow, b + glow, 1.0].map(|c: f32| c.clamp(0.0, 1.0))
            })
        })
        .collect();
    if let Some(layer) = doc.active_layer_mut() {
        layer.write_canvas(canvas, &pixels);
    }
    doc
}

#[test]
fn write_the_mode_gallery() {
    let Some(dir) = std::env::var_os("PHOTOGON_SAMPLE_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    let modes: [(&str, Option<ModeRequest>); 9] = [
        ("rgb", None),
        ("gray", Some(ModeRequest::Gray)),
        (
            "indexed16",
            Some(ModeRequest::Indexed {
                colors: 16,
                kind: PaletteKind::Adaptive,
                dither: true,
            }),
        ),
        (
            "indexed16-nodither",
            Some(ModeRequest::Indexed {
                colors: 16,
                kind: PaletteKind::Adaptive,
                dither: false,
            }),
        ),
        (
            "bitmap-diffusion",
            Some(ModeRequest::Bitmap(BitmapMethod::Diffusion)),
        ),
        (
            "bitmap-pattern",
            Some(ModeRequest::Bitmap(BitmapMethod::Pattern)),
        ),
        ("duotone", Some(ModeRequest::Duotone(Duotone::default()))),
        ("cmyk", Some(ModeRequest::Cmyk)),
        ("lab", Some(ModeRequest::Lab)),
    ];
    for (name, request) in modes {
        let mut doc = picture();
        if let Some(request) = request {
            doc.convert_mode(&request).unwrap();
        }
        let path = dir.join(format!("gallery-{name}.png"));
        export_with(&doc, &path, ExportFormat::Png, Options::default()).unwrap();
    }
}
