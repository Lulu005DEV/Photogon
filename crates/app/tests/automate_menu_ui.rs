//! 0.3 Phase 18.4 and 18.5: Photomerge, Merge to HDR Pro, Contact Sheet, PDF
//! Presentation, Fit Image, and Crop and Straighten Photos.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;

use common::{App, run_command, settle, temp_path};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::files::{FilePicker, Filter};
use photogon_core::io::{self, ExportFormat};
use photogon_core::{Depth, Document, Rgba8};

/// Gives these pictures when asked for several, and this place to save to.
struct Files(Vec<PathBuf>, PathBuf);

impl FilePicker for Files {
    fn open(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        None
    }
    fn open_several(&mut self, _: Option<&eframe::Frame>) -> Vec<PathBuf> {
        self.0.clone()
    }
    fn save(&mut self, _: Option<&eframe::Frame>, _: &str, _: &[Filter]) -> Option<PathBuf> {
        Some(self.1.clone())
    }
}

/// A field of boxes over a wide range of light, `less` as much of it, from
/// `left` on.
fn view(name: &str, left: usize, less: f32) -> PathBuf {
    let hash = |n: u32| {
        let mut v = n.wrapping_mul(0x9E37_79B9);
        v = (v ^ (v >> 15)).wrapping_mul(2_246_822_519);
        v ^ (v >> 13)
    };
    let mut plane = vec![0.05f32; 700 * 300];
    for n in 0..500u32 {
        let pick = |k: u32, most: u32| (hash(n * 7 + k) % most) as usize;
        let (x, y) = (pick(1, 700), pick(2, 300));
        let (w, h) = (6 + pick(3, 40), 6 + pick(4, 40));
        let light = 2f32.powf(pick(5, 100) as f32 / 12.0 - 6.0);
        for j in y..(y + h).min(300) {
            plane[j * 700 + x..j * 700 + (x + w).min(700)].fill(light);
        }
    }
    let px: Vec<Rgba8> = (0..400 * 300)
        .map(|i| {
            let light = plane[(i / 400) * 700 + i % 400 + left] * less;
            let v = photogon_core::transfer::linear_to_srgb(light).clamp(0.0, 1.0);
            let v = (v * 255.0).round() as u8;
            [v, v, v, 255]
        })
        .collect();
    let mut doc = Document::new(400, 300, Some([255; 4]));
    let canvas = doc.canvas();
    doc.active_layer_mut().unwrap().write_canvas8(canvas, &px);
    let path = temp_path(name);
    io::export(&doc, &path, ExportFormat::Png).unwrap();
    path
}

fn with(files: Vec<PathBuf>, command: Command) -> App {
    let mut h = common::harness();
    h.state_mut().picker = Box::new(Files(files, temp_path("shown.pdf")));
    assert!(command.enabled(h.state()));
    run_command(&mut h, command);
    h.get_by_label("Browse…").click();
    settle(&mut h);
    h
}

fn doc(h: &App) -> &Document {
    &h.state().tab().unwrap().doc
}

#[test]
fn photomerge_makes_one_wide_picture() {
    let files = vec![view("pm-a.png", 0, 1.0), view("pm-b.png", 200, 1.0)];
    let mut h = with(files, Command::Photomerge);
    h.get_by_label("Reposition").click();
    h.step();
    h.get_by_label("OK").click();
    settle(&mut h);
    let d = doc(&h);
    assert!(d.width.abs_diff(600) < 3, "{} × {}", d.width, d.height);
    assert_eq!(d.root().len(), 2);
    let masks = d.root().iter();
    assert!(
        masks
            .filter_map(|id| d.layer(*id))
            .all(|l| l.mask.is_some())
    );
}

#[test]
fn photomerge_asks_for_two_pictures() {
    let mut h = with(vec![view("one-only.png", 0, 1.0)], Command::Photomerge);
    h.get_by_label("OK").click();
    settle(&mut h);
    h.get_by_label("Choose at least 2 files first.");
    assert!(h.state().dialog.is_some());
}

#[test]
fn exposures_become_one_picture_with_all_the_light() {
    let files = vec![
        view("hdr-a.png", 0, 0.25),
        view("hdr-b.png", 0, 1.0),
        view("hdr-c.png", 0, 4.0),
    ];
    let mut h = with(files.clone(), Command::MergeHdr);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().is_in_a_window());
    h.get_by_label("HDR preview");
    h.get_by_label("Remove Ghosts").click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    let d = doc(&h);
    assert_eq!((d.depth, d.width, d.height), (Depth::Float, 400, 300));
    let px = photogon_core::composite::render(d, d.canvas());
    let most = px.iter().map(|p| p[1]).fold(0.0, f32::max);
    assert!(most > 1.2, "brighter than white: {most}");

    // Eight bits, squeezed.
    let mut h = with(files, Command::MergeHdr);
    h.get_by_label("OK").click();
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::ComboBox, "Mode")
        .click();
    settle(&mut h);
    h.get_by_label("8 Bit").click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(doc(&h).depth, Depth::Eight);
}

#[test]
fn a_contact_sheet_opens_a_page_for_each_so_many() {
    let files: Vec<_> = (0..3)
        .map(|n| view(&format!("cs-{n}.png"), n * 50, 1.0))
        .collect();
    let mut h = with(files, Command::ContactSheet);
    let sheet = |h: &mut App, f: &dyn Fn(&mut photogon_core::automate::Sheet)| {
        let Some(photogon::dialogs::Dialog::Sheet(d)) = &mut h.state_mut().dialog else {
            panic!("the dialog is open");
        };
        f(&mut d.how);
    };
    sheet(&mut h, &|s| {
        (s.columns, s.rows, s.dpi) = (2, 1, 72.0);
    });
    h.step();
    h.get_by_label("2 pages, each a document of its own");
    h.get_by_label("OK").click();
    settle(&mut h);
    let names: Vec<_> = h.state().tabs.iter().map(|t| t.name.clone()).collect();
    assert!(names.ends_with(&["ContactSheet-001".into(), "ContactSheet-002".into()]));
    assert_eq!((doc(&h).width, doc(&h).height), (576, 720));
}

#[test]
fn a_pdf_presentation_is_saved() {
    let files = vec![view("pdf-a.png", 0, 1.0), view("pdf-b.png", 100, 1.0)];
    let mut h = with(files, Command::PdfPresentation);
    h.get_by_label("Presentation").click();
    h.step();
    h.get_by_label("Save…").click();
    settle(&mut h);
    let bytes = std::fs::read(temp_path("shown.pdf")).unwrap();
    assert_eq!(io::pdf::page_sizes(&bytes).unwrap().len(), 2);
}

#[test]
fn fit_image_fits_in_a_box_and_is_recorded_as_one_step() {
    let mut h = common::harness();
    h.state_mut()
        .new_untitled(Document::new(300, 200, Some([255; 4])));
    h.step();
    run_command(&mut h, Command::FitImage);
    let Some(photogon::dialogs::Dialog::Fit(d)) = &mut h.state_mut().dialog else {
        panic!("the dialog is open");
    };
    (d.width, d.height) = (150, 150);
    h.step();
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!((doc(&h).width, doc(&h).height), (150, 100));
    run_command(&mut h, Command::Undo);
    assert_eq!(doc(&h).width, 300);
}

#[test]
fn photos_of_a_scan_become_documents() {
    let mut scan = Document::new(600, 400, Some([250, 250, 250, 255]));
    let canvas = scan.canvas();
    let inside = |x: i32, y: i32| {
        (40..240).contains(&x) && (60..340).contains(&y)
            || (300..560).contains(&x) && (90..280).contains(&y)
    };
    let px: Vec<Rgba8> = (0..600 * 400)
        .map(|i| {
            if inside(i % 600, i / 600) {
                [60, 90, 120, 255]
            } else {
                [250, 250, 250, 255]
            }
        })
        .collect();
    let layer = scan.active_layer_mut().unwrap();
    layer.write_canvas8(canvas, &px);
    let mut h = common::harness();
    h.state_mut().new_named(scan, Some("scan.png".into()));
    h.step();
    let before = h.state().tabs.len();
    run_command(&mut h, Command::CropPhotos);
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), before + 2);
    let last = h.state().tab().unwrap();
    assert_eq!(last.name, "scan copy 2");
    assert!(last.doc.width.abs_diff(260) < 4 && last.doc.height.abs_diff(190) < 4);
}
