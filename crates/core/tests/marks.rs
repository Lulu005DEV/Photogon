//! Slices, colour samplers, the ruler, notes and counts: the model, how they
//! follow the picture, and how they are saved.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::{MAX_SAMPLERS, Ruler, SliceFormat};
use photogon_core::io::project;
use photogon_core::text::FontLibrary;
use photogon_core::transform::{Turn, crop, resize_image, turn_image};
use photogon_core::{Document, IRect};

fn busy() -> Document {
    let mut doc = Document::new(100, 80, None);
    let canvas = doc.canvas();
    let marks = &mut doc.extras.marks;
    marks.add_slice(IRect::new(10, 10, 40, 30), canvas, SliceFormat::Png);
    marks.add_slice(IRect::new(60, 50, 40, 30), canvas, SliceFormat::Jpeg);
    marks.samplers = vec![(5, 5), (60, 60)];
    marks.counts = vec![(70, 70)];
    marks.ruler = Some(Ruler {
        from: (10.0, 10.0),
        to: (40.0, 50.0),
    });
    let note = marks.add_note((80, 20));
    marks.notes[0].text = format!("check this {note}");
    doc
}

#[test]
fn slices_are_kept_inside_the_canvas_and_numbered() {
    let mut doc = Document::new(100, 80, None);
    let canvas = doc.canvas();
    let marks = &mut doc.extras.marks;
    let a = marks.add_slice(IRect::new(-20, -20, 50, 50), canvas, SliceFormat::Png);
    let b = marks.add_slice(IRect::new(40, 40, 100, 100), canvas, SliceFormat::Png);
    assert_eq!((a, b), (Some(1), Some(2)));
    assert_eq!(marks.slices[0].rect, IRect::new(0, 0, 30, 30));
    assert_eq!(marks.slices[1].rect, IRect::new(40, 40, 60, 40));
    assert_eq!(marks.slices[1].name, "Slice 2");
    assert_eq!(
        marks.add_slice(IRect::new(200, 0, 10, 10), canvas, SliceFormat::Png),
        None
    );
    // The newest is on top where two overlap.
    assert_eq!(marks.slice_at(10, 10), Some(1));
    marks.add_slice(IRect::new(0, 0, 20, 20), canvas, SliceFormat::Png);
    assert_eq!(marks.slice_at(10, 10), Some(3));
}

#[test]
fn only_four_samplers_can_be_pinned() {
    let mut doc = Document::new(10, 10, None);
    let marks = &mut doc.extras.marks;
    for i in 0..MAX_SAMPLERS as i32 {
        assert!(marks.add_sampler((i, i)));
    }
    assert!(!marks.add_sampler((9, 9)));
    assert_eq!(marks.samplers.len(), 4);
}

#[test]
fn a_snapped_ruler_end_lies_on_a_multiple_of_45_degrees_with_the_same_length() {
    let from = (10.0, 10.0);
    let flat = Ruler::snapped(from, (60.0, 14.0));
    assert!((flat.1 - 10.0).abs() < 1e-3 && flat.0 > 59.0, "{flat:?}");
    let slanted = Ruler::snapped(from, (40.0, 33.0));
    let (dx, dy) = (slanted.0 - 10.0, slanted.1 - 10.0);
    assert!((dx - dy).abs() < 1e-3, "{slanted:?}");
    let length = ((30.0f32).powi(2) + 23.0f32.powi(2)).sqrt();
    assert!((dx.hypot(dy) - length).abs() < 1e-3);
    let up = Ruler::snapped(from, (12.0, -40.0));
    assert!((up.0 - 10.0).abs() < 1e-3 && up.1 < -39.0, "{up:?}");
}

#[test]
fn the_ruler_reads_length_and_angle() {
    let ruler = Ruler {
        from: (0.0, 0.0),
        to: (30.0, -40.0),
    };
    assert!((ruler.length() - 50.0).abs() < 1e-4);
    // Up and to the right is a positive angle, as on a protractor.
    assert!((ruler.angle() - 53.13).abs() < 0.01);
}

#[test]
fn everything_survives_a_save_and_open() {
    let doc = busy();
    let loaded = project::from_bytes(&project::to_bytes(&doc).unwrap()).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert_eq!(loaded.doc.extras.marks, doc.extras.marks);
    assert_eq!(loaded.doc.extras.marks.slices[1].format, SliceFormat::Jpeg);
}

#[test]
fn older_projects_open_with_no_marks() {
    let old = include_bytes!("fixtures/project-0.1.0.lamina");
    let loaded = project::from_bytes(old).unwrap();
    assert!(loaded.doc.extras.marks.is_empty());
}

#[test]
fn cropping_moves_the_marks_and_drops_what_is_cut_away() {
    let mut doc = busy();
    assert!(crop(&mut doc, IRect::new(20, 20, 50, 50), true));
    let marks = &doc.extras.marks;
    assert_eq!(marks.slices.len(), 2);
    assert_eq!(marks.slices[0].rect, IRect::new(0, 0, 30, 20));
    assert_eq!(marks.slices[1].rect, IRect::new(40, 30, 10, 20));
    assert_eq!(
        marks.samplers,
        vec![(40, 40)],
        "the one at (5, 5) was cut away"
    );
    assert!(
        marks.counts.is_empty(),
        "(70, 70) lands on the edge, outside"
    );
    assert!(marks.notes.is_empty(), "the note at (80, 20) was cut away");
    assert!(
        marks.ruler.is_none(),
        "the ruler ends outside the new picture"
    );
}

#[test]
fn turning_and_resizing_carry_the_marks_along() {
    let mut fonts = FontLibrary::new(Vec::new());
    let mut doc = busy();
    turn_image(&mut doc, Turn::Clockwise, &mut fonts);
    assert_eq!((doc.width, doc.height), (80, 100));
    // A clockwise turn sends (x, y) to (height - y, x).
    assert_eq!(doc.extras.marks.slices[0].rect, IRect::new(40, 10, 30, 40));
    assert_eq!(doc.extras.marks.samplers[0], (74, 5));

    let mut doc = busy();
    assert!(resize_image(&mut doc, 200, 160, &mut fonts));
    assert_eq!(doc.extras.marks.slices[0].rect, IRect::new(20, 20, 80, 60));
    assert_eq!(
        doc.extras.marks.samplers[1],
        (121, 121),
        "the middle of the old pixel"
    );
}

#[test]
fn each_slice_is_exported_as_a_file_of_its_own() {
    let mut doc = Document::new(100, 80, Some([255; 4]));
    let id = doc.active.unwrap();
    for y in 10..40 {
        for x in 10..50 {
            doc.layer_mut(id)
                .unwrap()
                .pixels
                .set8(x, y, [200, 0, 0, 255]);
        }
    }
    let canvas = doc.canvas();
    let marks = &mut doc.extras.marks;
    marks.add_slice(IRect::new(10, 10, 40, 30), canvas, SliceFormat::Png);
    marks.add_slice(IRect::new(60, 50, 40, 30), canvas, SliceFormat::Jpeg);
    marks.slices[1].name = "Footer: <big>".into();
    let dir = std::env::temp_dir().join(format!("photogon-slices-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let done = photogon_core::io::slices::export_slices(&doc, &dir, "page").unwrap();
    assert_eq!(done.files.len(), 2);
    assert_eq!(done.files[0].file_name().unwrap(), "page_Slice 1.png");
    assert_eq!(done.files[1].file_name().unwrap(), "page_Footer_ _big_.jpg");
    let first = image::open(&done.files[0]).unwrap().to_rgba8();
    assert_eq!(first.dimensions(), (40, 30));
    assert_eq!(first.get_pixel(5, 5).0, [200, 0, 0, 255]);
    let second = image::open(&done.files[1]).unwrap();
    assert_eq!((second.width(), second.height()), (40, 30));
    assert!(
        done.notes.iter().any(|n| n.contains("JPEG")),
        "{:?}",
        done.notes
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn slices_with_the_same_name_do_not_overwrite_each_other() {
    let mut doc = Document::new(40, 40, Some([255; 4]));
    let canvas = doc.canvas();
    let marks = &mut doc.extras.marks;
    marks.add_slice(IRect::new(0, 0, 10, 10), canvas, SliceFormat::Png);
    marks.add_slice(IRect::new(20, 0, 10, 10), canvas, SliceFormat::Png);
    marks.slices[1].name = marks.slices[0].name.clone();
    let dir = std::env::temp_dir().join(format!("photogon-slices-same-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let done = photogon_core::io::slices::export_slices(&doc, &dir, "x").unwrap();
    assert_ne!(done.files[0], done.files[1]);
    assert!(done.files.iter().all(|f| f.exists()));
    std::fs::remove_dir_all(&dir).unwrap();
}
