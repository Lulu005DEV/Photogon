//! Opening PDF files (BASIC). The PDFs are written by hand in the tests.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use photogon_core::io::layered::Samples;
use photogon_core::io::pdf::{self, Options, Pages};
use photogon_core::io::{self, IoError};

/// A PDF whose pages are `(width, height, drawing commands)` in points.
fn make(pages: &[(u32, u32, &str)]) -> Vec<u8> {
    let mut objects: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".into(), String::new()];
    let mut kids = Vec::new();
    for (i, (w, h, content)) in pages.iter().enumerate() {
        let page = 3 + 2 * i;
        kids.push(format!("{page} 0 R"));
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents {} 0 R \
             /Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >> >> >> >>",
            page + 1
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        pages.len()
    );
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

const RED_LEFT: &str = "1 0 0 rg 0 0 72 72 re f";
const BLUE_ALL: &str = "0 0 1 rg 0 0 72 72 re f";

#[test]
fn page_sizes_are_in_points() {
    let bytes = make(&[(144, 72, RED_LEFT), (72, 72, BLUE_ALL)]);
    assert_eq!(
        pdf::page_sizes(&bytes).unwrap(),
        [(144.0, 72.0), (72.0, 72.0)]
    );
}

#[test]
fn a_page_is_drawn_on_white_paper_at_the_resolution_asked_for() {
    let path = temp("one.pdf");
    std::fs::write(&path, make(&[(144, 72, RED_LEFT)])).unwrap();
    // At 72 dpi a point is a pixel.
    let doc = pdf::load(
        &path,
        Options {
            dpi: 72.0,
            pages: Pages::One(0),
        },
    )
    .unwrap()
    .doc;
    assert_eq!((doc.width, doc.height), (144, 72));
    assert_eq!(doc.info.dpi, 72.0);
    let layer = doc.layers().next().unwrap();
    assert_eq!(layer.pixels.get(20, 36), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(layer.pixels.get(120, 36), [1.0, 1.0, 1.0, 1.0]);
    // At 144 dpi the picture is twice as large.
    let doc = pdf::load(
        &path,
        Options {
            dpi: 144.0,
            pages: Pages::One(0),
        },
    )
    .unwrap()
    .doc;
    assert_eq!((doc.width, doc.height), (288, 144));
    assert_eq!(doc.info.dpi, 144.0);
}

#[test]
fn opening_with_the_default_options_gives_the_first_page_named_after_the_file() {
    let path = temp("named.pdf");
    std::fs::write(&path, make(&[(72, 72, BLUE_ALL), (72, 72, RED_LEFT)])).unwrap();
    let doc = io::open(&path).unwrap().doc;
    assert_eq!(doc.layer_count(), 1);
    assert_eq!(doc.layers().next().unwrap().props.name, "named");
    assert_eq!((doc.width, doc.height), (150, 150));
}

#[test]
fn all_pages_become_layers_and_only_the_first_is_shown() {
    let path = temp("many.pdf");
    std::fs::write(&path, make(&[(72, 72, BLUE_ALL), (144, 72, RED_LEFT)])).unwrap();
    let doc = pdf::load(
        &path,
        Options {
            dpi: 72.0,
            pages: Pages::All,
        },
    )
    .unwrap()
    .doc;
    assert_eq!(doc.layer_count(), 2);
    assert_eq!((doc.width, doc.height), (144, 72));
    let names: Vec<_> = doc.layers().map(|l| l.props.name.clone()).collect();
    assert_eq!(names, ["Page 1", "Page 2"]);
    let shown: Vec<_> = doc.layers().map(|l| l.props.visible).collect();
    assert_eq!(shown, [true, false]);
}

#[test]
fn text_in_a_standard_font_is_drawn() {
    let bytes = make(&[(120, 60, "0 g BT /F1 48 Tf 8 14 Td (HI) Tj ET")]);
    let pictures = pdf::render(
        &bytes,
        Options {
            dpi: 72.0,
            pages: Pages::One(0),
        },
    )
    .unwrap();
    let Samples::Eight(data) = &pictures[0].samples else {
        panic!("expected 8-bit samples");
    };
    let dark = data.chunks(4).filter(|p| p[0] < 100).count();
    assert!(
        dark > 300,
        "only {dark} dark pixels; the text was not drawn"
    );
}

#[test]
fn a_page_that_does_not_exist_and_a_huge_resolution_are_errors() {
    let bytes = make(&[(72, 72, BLUE_ALL)]);
    let err = pdf::render(
        &bytes,
        Options {
            dpi: 72.0,
            pages: Pages::One(3),
        },
    )
    .unwrap_err();
    assert!(err.to_string().contains("no page 4"), "{err}");
    let big = make(&[(7200, 7200, BLUE_ALL)]);
    let err = pdf::render(
        &big,
        Options {
            dpi: 600.0,
            pages: Pages::All,
        },
    )
    .unwrap_err();
    assert!(matches!(err, IoError::Unsupported(_)), "{err}");
}

#[test]
fn garbage_is_an_error_and_not_a_panic() {
    let path = temp("junk.pdf");
    std::fs::write(&path, b"%PDF-1.4 this is not a pdf").unwrap();
    assert!(matches!(io::open(&path), Err(IoError::Unsupported(_))));
    std::fs::write(&path, b"").unwrap();
    assert!(io::open(&path).is_err());
}
