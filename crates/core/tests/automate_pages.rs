//! 0.3 Phase 18.5: Contact Sheet, PDF Presentation, and Crop and Straighten
//! Photos.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use photogon_core::automate::{Fonts, Sheet, contact_sheet};
use photogon_core::composite::flatten;
use photogon_core::io::slides::{Change, Slides, presentation};
use photogon_core::io::{self, ExportFormat, pdf};
use photogon_core::text::FontLibrary;
use photogon_core::transform::{crop_photos, find_photos};
use photogon_core::{Document, LayerKind, Rgba8};

fn fonts() -> Fonts {
    Arc::new(Mutex::new(FontLibrary::new(Vec::new())))
}

fn picture(name: &str, (w, h): (u32, u32), color: Rgba8) -> PathBuf {
    let doc = Document::new(w, h, Some(color));
    let dir = std::env::temp_dir().join(format!("photogon-pages-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    io::export(&doc, &path, ExportFormat::Png).unwrap();
    path
}

fn near(a: Rgba8, b: Rgba8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 4)
}

#[test]
fn a_contact_sheet_has_the_pictures_in_rows_with_their_names() {
    let files = [
        picture("one.png", (400, 200), [200, 30, 30, 255]),
        picture("two.png", (100, 300), [30, 160, 30, 255]),
        PathBuf::from("/nowhere/three.png"),
        picture("four.png", (20, 20), [30, 30, 200, 255]),
    ];
    let mut how = Sheet {
        width: 4.0,
        height: 4.0,
        dpi: 100.0,
        columns: 2,
        rows: 2,
        gap: Some(0.1),
        flat: false,
        ..Sheet::default()
    };
    let (doc, notes) = contact_sheet(&files, &how, 0, &fonts());
    let doc = doc.unwrap();
    assert_eq!((doc.width, doc.height, notes.len()), (400, 400, 1));
    let names: Vec<_> = doc
        .root()
        .iter()
        .filter_map(|id| {
            let l = doc.layer(*id)?;
            matches!(l.props.kind, LayerKind::Text(_)).then(|| l.props.name.clone())
        })
        .collect();
    assert_eq!(names, ["one.png", "two.png", "four.png"]);
    let px = flatten(&doc);
    let at = |x: usize, y: usize| px[y * 400 + x];
    // Rooms of 185 × 185 less the names, 10 pixels apart.
    assert!(near(at(102, 90), [200, 30, 30, 255]), "{:?}", at(102, 90));
    assert!(near(at(297, 30), [30, 160, 30, 255]), "{:?}", at(297, 30));
    // A small picture is not made larger, and stays in its own place.
    assert!(near(at(297, 285), [30, 30, 200, 255]), "{:?}", at(297, 285));
    assert!(near(at(280, 285), [255; 4]));
    // Turned, the tall one fills more of a wide place.
    how.rows = 4;
    how.turn = true;
    how.flat = true;
    let (doc, _) = contact_sheet(&files, &how, 0, &fonts());
    let doc = doc.unwrap();
    assert_eq!(doc.layer_count(), 1);
    let px = flatten(&doc);
    assert!(near(px[45 * 400 + 250], [30, 160, 30, 255]));
    // There is no third page.
    how.rows = 1;
    assert!(contact_sheet(&files, &how, 2, &fonts()).0.is_none());
}

#[test]
fn a_presentation_has_a_page_for_each_picture() {
    let files = [
        picture("p-one.png", (144, 72), [200, 30, 30, 255]),
        picture("p-two.png", (72, 144), [30, 160, 30, 255]),
    ];
    let mut how = Slides::default();
    let mut library = FontLibrary::new(Vec::new());
    let (plain, notes) = presentation(&files, &how, &mut library).unwrap();
    assert!(notes.is_empty());
    let sizes = pdf::page_sizes(&plain).unwrap();
    assert_eq!(sizes, [(144.0, 72.0), (72.0, 144.0)]);
    how.show = true;
    how.name = true;
    how.back = [0; 3];
    how.change = Change::Wipe;
    how.every = Some(3.0);
    let (shown, _) = presentation(&files, &how, &mut library).unwrap();
    let text = String::from_utf8_lossy(&shown);
    for word in ["/FullScreen", "/Dur 3", "/Wipe"] {
        assert!(text.contains(word), "{word}");
    }
    let sizes = pdf::page_sizes(&shown).unwrap();
    assert!(sizes[0].1 > 90.0, "room for the name: {sizes:?}");
    let pages = pdf::render(&shown, pdf::Options::default()).unwrap();
    assert_eq!(pages.len(), 1, "the first page is read by default");
    assert!(presentation(&[], &how, &mut library).is_err());
}

#[test]
fn photos_on_a_scanner_are_cut_out_and_turned_upright() {
    let mut doc = Document::new(1200, 900, Some([246, 246, 244, 255]));
    let canvas = doc.canvas();
    let boxes = [
        ((320.0, 300.0), (400.0, 260.0), 7.0f64),
        ((860.0, 330.0), (300.0, 420.0), -4.0),
        ((500.0, 720.0), (420.0, 240.0), 0.0),
    ];
    let px: Vec<Rgba8> = (0..1200 * 900)
        .map(|i| {
            let (x, y) = (f64::from(i % 1200) + 0.5, f64::from(i / 1200) + 0.5);
            for (n, (c, size, angle)) in boxes.iter().enumerate() {
                let (sin, cos) = angle.to_radians().sin_cos();
                let (dx, dy) = (x - c.0, y - c.1);
                let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
                if u.abs() < size.0 / 2.0 && v.abs() < size.1 / 2.0 {
                    let shade = (100.0 + u / 4.0) as u8;
                    return [shade, (80 + n * 40) as u8, (90.0 + v / 4.0) as u8, 255];
                }
            }
            [246, 246, 244, 255]
        })
        .collect();
    doc.active_layer_mut().unwrap().write_canvas8(canvas, &px);
    let found = find_photos(&doc);
    assert_eq!(found.len(), 3, "{found:?}");
    for (f, (c, size, angle)) in found.iter().zip(boxes) {
        assert!((f.centre.0 - c.0).abs() < 2.5, "{f:?}");
        assert!((f.centre.1 - c.1).abs() < 2.5, "{f:?}");
        assert!((f.angle.to_degrees() - angle).abs() < 0.35, "{f:?}");
        assert!((f64::from(f.size.0) - size.0).abs() < 6.0, "{f:?}");
        assert!((f64::from(f.size.1) - size.1).abs() < 6.0, "{f:?}");
    }
    let photos = crop_photos(&doc, &mut FontLibrary::new(Vec::new()));
    assert_eq!(photos.len(), 3);
    let first = &photos[0];
    let px = flatten(first);
    let w = first.width as usize;
    // Nothing of the glass is left in the corners, more than two pixels in.
    for (x, y) in [(3, 3), (w - 4, 3), (3, first.height as usize - 4)] {
        assert!(px[y * w + x][1] < 120, "{:?}", px[y * w + x]);
    }
    assert!(find_photos(&Document::new(300, 300, Some([255; 4]))).is_empty());
}
