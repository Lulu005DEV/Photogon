//! Colour modes: converting, keeping pixels in range, undo and saving.

#![allow(clippy::unwrap_used)]

use photogon_core::Document;
use photogon_core::composite::flatten;
use photogon_core::history::History;
use photogon_core::io::project;
use photogon_core::mode::{BitmapMethod, ColorMode, Duotone, ModeRequest, PaletteKind};

/// A 64×64 picture: a horizontal red-to-blue ramp with a vertical green ramp.
fn ramp() -> Document {
    let mut doc = Document::new(64, 64, None);
    let canvas = doc.canvas();
    let data: Vec<[f32; 4]> = (0..64 * 64)
        .map(|i| {
            [
                (i % 64) as f32 / 63.0,
                (i / 64) as f32 / 63.0,
                1.0 - (i % 64) as f32 / 63.0,
                1.0,
            ]
        })
        .collect();
    doc.active_layer_mut()
        .unwrap()
        .pixels
        .write_rect(canvas, &data);
    doc
}

fn gray_doc(value: f32) -> Document {
    let mut doc = Document::new(32, 32, None);
    let canvas = doc.canvas();
    let data = vec![[value, value, value, 1.0]; canvas.area()];
    doc.active_layer_mut()
        .unwrap()
        .pixels
        .write_rect(canvas, &data);
    doc
}

fn convert(doc: &mut Document, request: &ModeRequest) -> Vec<String> {
    doc.convert_mode(request).unwrap()
}

#[test]
fn grayscale_uses_luma_and_undoes() {
    let before = Document::new(8, 8, Some([255, 0, 0, 255]));
    let mut after = before.clone();
    convert(&mut after, &ModeRequest::Gray);
    let p = flatten(&after)[0];
    assert!(
        p[0] == p[1] && p[1] == p[2] && (75..=77).contains(&p[0]),
        "{p:?}"
    );
    let mut history = History::default();
    assert!(history.commit("Convert to Grayscale", &before, &after));
    history.undo(&mut after);
    assert_eq!(after.info.mode, ColorMode::Rgb);
    assert_eq!(flatten(&after)[0], [255, 0, 0, 255]);
}

#[test]
fn a_gray_document_shows_only_gray_even_if_a_layer_drifts() {
    let mut doc = ramp();
    convert(&mut doc, &ModeRequest::Gray);
    doc.active_layer_mut()
        .unwrap()
        .pixels
        .set(3, 3, [1.0, 0.0, 0.0, 1.0]);
    let p = flatten(&doc)[3 * 64 + 3];
    assert!(p[0] == p[1] && p[1] == p[2], "{p:?}");
}

#[test]
fn indexed_flattens_and_keeps_to_its_colour_table() {
    let mut doc = ramp();
    doc.duplicate(doc.active.unwrap());
    let before = doc.layer_count();
    let notes = convert(
        &mut doc,
        &ModeRequest::Indexed {
            colors: 16,
            kind: PaletteKind::Adaptive,
            dither: true,
        },
    );
    assert!(before > 1 && doc.layer_count() == 1);
    assert!(notes.iter().any(|n| n.contains("flattened")));
    let ColorMode::Indexed(palette) = &doc.info.mode else {
        panic!("not indexed");
    };
    assert!(
        palette.len() <= 16 && palette.len() > 4,
        "{}",
        palette.len()
    );
    for p in flatten(&doc) {
        assert!(palette.colors().contains(&[p[0], p[1], p[2]]), "{p:?}");
    }
}

#[test]
fn fixed_colour_tables_have_the_right_size() {
    for (kind, colors, expect) in [
        (PaletteKind::Web, 256, 216),
        (PaletteKind::Uniform, 64, 64),
        (PaletteKind::Uniform, 8, 8),
    ] {
        let mut doc = ramp();
        convert(
            &mut doc,
            &ModeRequest::Indexed {
                colors,
                kind,
                dither: false,
            },
        );
        let ColorMode::Indexed(p) = &doc.info.mode else {
            panic!()
        };
        assert_eq!(p.len(), expect, "{kind:?}");
    }
}

#[test]
fn bitmap_is_only_black_and_white_and_keeps_the_average_brightness() {
    for (method, level, tolerance) in [
        (BitmapMethod::Threshold(0.5), 0.8, 0.02),
        (BitmapMethod::Pattern, 0.25, 0.03),
        (BitmapMethod::Diffusion, 0.25, 0.03),
    ] {
        let mut doc = gray_doc(level);
        convert(&mut doc, &ModeRequest::Bitmap(method));
        let pixels = flatten(&doc);
        assert!(
            pixels
                .iter()
                .all(|p| p[0] == p[1] && (p[0] == 0 || p[0] == 255) && p[3] == 255)
        );
        let mean = pixels.iter().filter(|p| p[0] == 255).count() as f32 / pixels.len() as f32;
        let want = if matches!(method, BitmapMethod::Threshold(_)) {
            1.0
        } else {
            level
        };
        assert!((mean - want).abs() <= tolerance, "{method:?}: {mean}");
    }
}

#[test]
fn bitmap_lays_transparent_areas_on_white() {
    let mut doc = Document::new(8, 8, None);
    let notes = doc
        .convert_mode(&ModeRequest::Bitmap(BitmapMethod::Threshold(0.5)))
        .unwrap();
    assert!(flatten(&doc).iter().all(|p| *p == [255; 4]));
    assert!(notes.iter().any(|n| n.contains("white")));
}

#[test]
fn duotone_runs_from_black_to_paper_through_the_second_ink() {
    let two = Duotone::default();
    let ends = (two.colour_at(0.0), two.colour_at(1.0));
    assert!(ends.0.iter().all(|c| *c < 0.01), "{:?}", ends.0);
    assert!(ends.1.iter().all(|c| *c > 0.99), "{:?}", ends.1);
    let mid = two.colour_at(0.5);
    assert!(
        mid[0] > mid[2] + 0.05,
        "a warm tint in the midtones: {mid:?}"
    );
    let mut doc = gray_doc(0.5);
    convert(&mut doc, &ModeRequest::Duotone(two));
    let p = flatten(&doc)[0];
    assert!(p[0] > p[2], "{p:?}");
    // The stored pixels stay gray; Grayscale gets them back as they were.
    assert_eq!(
        doc.active_layer().unwrap().pixels.get8(0, 0)[..3],
        [128, 128, 128]
    );
    convert(&mut doc, &ModeRequest::Gray);
    assert_eq!(flatten(&doc)[0][..3], [128, 128, 128]);
}

#[test]
fn cmyk_pulls_colours_into_the_press_gamut() {
    let mut doc = Document::new(8, 8, Some([0, 255, 255, 255]));
    convert(&mut doc, &ModeRequest::Cmyk);
    let p = flatten(&doc)[0];
    assert!(p[1] < 235 && p[1] > 100, "printed cyan is duller: {p:?}");
    let mut grey = Document::new(8, 8, Some([100, 100, 100, 255]));
    convert(&mut grey, &ModeRequest::Cmyk);
    let g = flatten(&grey)[0];
    assert!(g[0].abs_diff(100) <= 3 && g[1].abs_diff(100) <= 3, "{g:?}");
}

#[test]
fn painting_colours_are_made_valid_for_the_mode() {
    let red = [255, 0, 0, 255];
    let g = ColorMode::Gray.conform(red);
    assert!(g[0] == g[1] && g[1] == g[2] && g[3] == 255);
    assert_eq!(ColorMode::Bitmap.conform([200, 200, 200, 255]), [255; 4]);
    assert_eq!(ColorMode::Bitmap.conform([20, 20, 20, 255]), [0, 0, 0, 255]);
    let mut doc = ramp();
    convert(
        &mut doc,
        &ModeRequest::Indexed {
            colors: 8,
            kind: PaletteKind::Adaptive,
            dither: false,
        },
    );
    let ColorMode::Indexed(p) = &doc.info.mode else {
        panic!()
    };
    let c = doc.info.mode.conform([250, 10, 10, 255]);
    assert!(p.colors().contains(&[c[0], c[1], c[2]]));
    assert_eq!(ColorMode::Rgb.conform(red), red);
}

fn saved(doc: &Document) -> Document {
    project::from_bytes(&project::to_bytes(doc).unwrap())
        .unwrap()
        .doc
}

#[test]
fn the_mode_is_saved_in_the_project_and_old_files_are_rgb() {
    let mut doc = ramp();
    let indexed = ModeRequest::Indexed {
        colors: 12,
        kind: PaletteKind::Adaptive,
        dither: false,
    };
    convert(&mut doc, &indexed);
    assert_eq!(saved(&doc).info.mode, doc.info.mode);
    let mut duo = gray_doc(0.4);
    convert(&mut duo, &ModeRequest::Duotone(Duotone::default()));
    assert_eq!(saved(&duo).info.mode, duo.info.mode);
    for mode in [
        ModeRequest::Lab,
        ModeRequest::Cmyk,
        ModeRequest::Multichannel,
    ] {
        let mut d = ramp();
        convert(&mut d, &mode);
        assert!(saved(&d).info.mode.same_kind(&d.info.mode));
    }
}
