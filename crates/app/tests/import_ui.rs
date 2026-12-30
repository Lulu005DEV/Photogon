//! 0.2 Phase 10: opening SVG, PDF, GIF, TIFF, AVIF and camera RAW files.

#![allow(clippy::unwrap_used)]

mod common;

use common::files::{RED_PAGE, SVG, pdf};
use common::{App, settle, temp_path};
use egui_kittest::kittest::Queryable;
use photogon::dialogs::Dialog;

#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn open(h: &mut App, path: &std::path::Path) {
    let ctx = h.ctx.clone();
    h.state_mut().open_path(&ctx, path.to_owned());
    settle(h);
}

fn doc_size(h: &App) -> (u32, u32) {
    let doc = &h.state().tab().unwrap().doc;
    (doc.width, doc.height)
}

fn import_dialog(h: &mut App) -> &mut photogon::dialogs::ImportDialog {
    match h.state_mut().dialog.as_mut() {
        Some(Dialog::Import(d)) => d,
        _ => panic!("the Open dialog is not showing"),
    }
}

#[test]
fn an_svg_asks_for_a_width_and_opens_at_the_size_chosen() {
    let path = temp_path("ask.svg");
    std::fs::write(&path, SVG).unwrap();
    let mut h = common::harness();
    open(&mut h, &path);
    assert!(h.state().tabs.is_empty(), "nothing opens before the answer");
    h.get_by_label("Open SVG");
    h.get_by_label("Width (pixels)");
    assert_eq!(import_dialog(&mut h).width, 100);
    import_dialog(&mut h).width = 300;
    h.step();
    h.get_by_label_contains("300 × 150");
    h.get_by_role_and_label(egui::Role::Button, "Open").click();
    settle(&mut h);
    assert_eq!(doc_size(&h), (300, 150));
    assert!(h.state().dialog.is_none());
    assert_eq!(h.state().tab().unwrap().name, "ask.svg");
    assert!(
        h.state().tab().unwrap().path.is_none(),
        "Save must not write over the SVG"
    );
}

#[test]
fn cancelling_the_svg_dialog_opens_nothing() {
    let path = temp_path("cancel.svg");
    std::fs::write(&path, SVG).unwrap();
    let mut h = common::harness();
    open(&mut h, &path);
    h.get_by_role_and_label(egui::Role::Button, "Cancel")
        .click();
    settle(&mut h);
    assert!(h.state().tabs.is_empty());
    assert!(h.state().dialog.is_none());
}

#[test]
fn a_broken_svg_says_so_and_asks_nothing() {
    let path = temp_path("broken.svg");
    std::fs::write(&path, "<svg").unwrap();
    let mut h = common::harness();
    open(&mut h, &path);
    assert!(matches!(h.state().dialog, Some(Dialog::Message { .. })));
    h.get_by_label("Could not open the file");
}

#[test]
fn a_pdf_opens_one_page_or_all_of_them() {
    let path = temp_path("pages.pdf");
    std::fs::write(
        &path,
        pdf(&[(72, 72, RED_PAGE), (144, 72, RED_PAGE), (72, 72, RED_PAGE)]),
    )
    .unwrap();
    let mut h = common::harness();
    open(&mut h, &path);
    h.get_by_label("Open PDF");
    h.get_by_label_contains("3 page(s)");
    h.get_by_label("Resolution (pixels per inch)");
    // The size shown is the one that will be made: 72 points at 150 dpi.
    h.get_by_label_contains("150 × 150 pixels");
    import_dialog(&mut h).dpi = 72.0;
    h.step();
    h.get_by_role_and_label(egui::Role::Button, "Open").click();
    settle(&mut h);
    assert_eq!(doc_size(&h), (72, 72));
    assert_eq!(h.state().tab().unwrap().doc.layer_count(), 1);

    open(&mut h, &path);
    import_dialog(&mut h).dpi = 72.0;
    h.get_by_role_and_label(egui::Role::RadioButton, "All pages, one layer each")
        .click();
    h.step();
    h.get_by_role_and_label(egui::Role::Button, "Open").click();
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.layer_count(), 3);
    assert_eq!((doc.width, doc.height), (144, 72));
}

#[test]
fn a_pdf_that_would_be_too_large_cannot_be_opened() {
    let path = temp_path("huge.pdf");
    std::fs::write(&path, pdf(&[(14400, 14400, RED_PAGE)])).unwrap();
    let mut h = common::harness();
    open(&mut h, &path);
    import_dialog(&mut h).dpi = 600.0;
    h.step();
    h.get_by_label_contains("too large");
    h.get_by_role_and_label(egui::Role::Button, "Open").click();
    settle(&mut h);
    assert!(h.state().tabs.is_empty(), "the Open button does nothing");
    assert!(matches!(h.state().dialog, Some(Dialog::Import(_))));
}

#[test]
fn several_dropped_svg_files_are_asked_about_one_after_another() {
    let a = temp_path("first.svg");
    let b = temp_path("second.svg");
    // The first file takes longer to read, so answers taken in the order they
    // finish would put the second one first.
    let rects = "<rect x=\"1\" y=\"1\" width=\"2\" height=\"2\"/>".repeat(60_000);
    std::fs::write(&a, SVG.replace("</svg>", &format!("{rects}</svg>"))).unwrap();
    std::fs::write(&b, SVG).unwrap();
    let mut h = common::harness();
    for p in [&a, &b] {
        h.input_mut()
            .dropped_files
            .push(std::sync::Arc::new(Dropped(p.clone())));
    }
    h.step();
    settle(&mut h);
    assert_eq!(import_dialog(&mut h).path, a);
    h.get_by_role_and_label(egui::Role::Button, "Open").click();
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 1);
    assert_eq!(
        import_dialog(&mut h).path,
        b,
        "the second file is asked about next"
    );
    h.get_by_role_and_label(egui::Role::Button, "Cancel")
        .click();
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 1);
    assert!(h.state().dialog.is_none());
}

#[test]
fn a_gif_opens_with_a_layer_for_every_frame() {
    use image::codecs::gif::GifEncoder;
    use image::{Delay, Frame, RgbaImage};
    let path = temp_path("anim.gif");
    let mut enc = GifEncoder::new(std::fs::File::create(&path).unwrap());
    for c in [[255, 0, 0, 255], [0, 255, 0, 255]] {
        let frame = RgbaImage::from_pixel(10, 10, image::Rgba(c));
        enc.encode_frame(Frame::from_parts(
            frame,
            0,
            0,
            Delay::from_numer_denom_ms(40, 1),
        ))
        .unwrap();
    }
    drop(enc);
    let mut h = common::harness();
    open(&mut h, &path);
    assert_eq!(h.state().tab().unwrap().doc.layer_count(), 2);
    assert!(h.state().dialog.is_none(), "nothing to warn about");
}
