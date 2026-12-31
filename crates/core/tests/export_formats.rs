//! Saving GIF, BMP, TGA and AVIF, and writing at other sizes.

#![allow(clippy::unwrap_used)]

mod common;

use common::export::{round_trip, sample, temp, written};
use photogon_core::composite::flatten;
use photogon_core::io::{ExportFormat, Options, Resize, export_with, open};

#[test]
fn tga_is_exact_and_keeps_transparency() {
    let out = flatten(&round_trip(ExportFormat::Tga));
    assert_eq!(out[0], [200, 40, 40, 255]);
    assert_eq!(out[15 * 120 + 15][3], 0);
}

#[test]
fn runs_in_a_tga_end_with_their_line() {
    let doc = sample();
    let (bytes, _) = written(&doc, ExportFormat::Tga, Options::default());
    let mut at = 18;
    for _ in 0..doc.height {
        let mut across = 0;
        while across < doc.width {
            let (kind, count) = (bytes[at], u32::from(bytes[at] & 127) + 1);
            at += 1 + 4 * if kind < 128 { count as usize } else { 1 };
            across += count;
        }
        assert_eq!(across, doc.width);
    }
    assert_eq!(&bytes[at + 8..], b"TRUEVISION-XFILE.\0");
}

#[test]
fn bmp_keeps_its_colours_and_the_resolution() {
    let out = flatten(&round_trip(ExportFormat::Bmp));
    assert_eq!(out[50 * 120 + 50], [200, 40, 40, 255]);
    let mut doc = sample();
    doc.info.dpi = 300.0;
    let (bytes, _) = written(&doc, ExportFormat::Bmp, Options::default());
    let per_metre = i32::from_le_bytes(bytes[38..42].try_into().unwrap());
    assert_eq!(per_metre, 11_811, "300 pixels per inch");
}

#[test]
fn gif_is_a_picture_with_see_through_pixels() {
    let doc = round_trip(ExportFormat::Gif);
    assert_eq!((doc.width, doc.height), (120, 90));
    let out = flatten(&doc);
    assert!(out[50 * 120 + 50][0].abs_diff(200) < 10 && out[50 * 120 + 50][3] == 255);
    assert_eq!(out[15 * 120 + 15][3], 0, "the hole stays empty");
}

#[test]
fn avif_comes_back_close() {
    let doc = round_trip(ExportFormat::Avif(90));
    assert_eq!((doc.width, doc.height), (120, 90));
    let out = flatten(&doc);
    let p = out[50 * 120 + 50];
    assert!(p[0].abs_diff(200) < 12 && p[1].abs_diff(40) < 12, "{p:?}");
    assert!(out[15 * 120 + 15][3] < 30, "the hole stays empty");
}

#[test]
fn resizing_changes_the_pixels_and_not_the_document() {
    let doc = sample();
    let options = Options {
        resize: Resize::Width(50),
        ..Options::default()
    };
    let path = temp("small.png");
    export_with(&doc, &path, ExportFormat::Png, options).unwrap();
    let small = open(&path).unwrap().doc;
    std::fs::remove_file(&path).unwrap();
    assert_eq!(small.width, 50);
    assert!((37..=38).contains(&small.height), "{}", small.height);
    assert_eq!((doc.width, doc.height), (120, 90));
    let out = flatten(&small);
    assert_eq!(out[20 * 50 + 30], [200, 40, 40, 255]);
    // The hole's edge is partly see-through but still red: no dark fringe.
    let edge = out[6 * 50 + 4];
    assert!(edge[3] > 0 && edge[3] < 255, "{edge:?}");
    assert!(
        edge[0].abs_diff(200) < 4 && edge[1].abs_diff(40) < 4,
        "{edge:?}"
    );
}

#[test]
fn notes_say_what_each_format_dropped() {
    let (_, gif) = written(&sample(), ExportFormat::Gif, Options::default());
    assert!(gif.iter().any(|n| n.contains("256 colors")), "{gif:?}");
    let (_, pdf) = written(&sample(), ExportFormat::Pdf, Options::default());
    assert!(
        pdf.iter().any(|n| n.contains("flattened picture")),
        "{pdf:?}"
    );
    let (_, bmp) = written(&sample(), ExportFormat::Bmp, Options::default());
    assert!(bmp.iter().any(|n| n.contains("fourth channel")), "{bmp:?}");
}

#[test]
fn several_sizes_are_written_side_by_side() {
    use photogon_core::io::sizes::{Size, export_sizes};
    let dir = temp("sizes");
    std::fs::create_dir_all(&dir).unwrap();
    let sizes = [
        Size::of(Resize::Original),
        Size::of(Resize::Percent(50)),
        Size {
            resize: Resize::Width(30),
            suffix: "_thumb".into(),
        },
    ];
    let done = export_sizes(
        &sample(),
        &dir,
        "pic",
        ExportFormat::Png,
        Options::default(),
        &sizes,
    )
    .unwrap();
    let wide = |name: &str| open(&dir.join(name)).unwrap().doc.width;
    assert_eq!(done.files.len(), 3);
    assert_eq!(
        (
            wide("pic.png"),
            wide("pic_50pct.png"),
            wide("pic_thumb.png")
        ),
        (120, 60, 30)
    );
}

#[test]
fn two_sizes_with_one_name_write_nothing() {
    use photogon_core::io::sizes::{Size, export_sizes};
    let dir = temp("clash");
    std::fs::create_dir_all(&dir).unwrap();
    let same = Size {
        resize: Resize::Percent(50),
        suffix: String::new(),
    };
    let sizes = [Size::of(Resize::Original), same];
    let err = export_sizes(
        &sample(),
        &dir,
        "pic",
        ExportFormat::Png,
        Options::default(),
        &sizes,
    );
    assert!(err.unwrap_err().to_string().contains("pic.png"));
    assert!(!dir.join("pic.png").exists());
}

#[test]
fn the_size_can_be_known_without_writing() {
    let doc = sample();
    let small =
        photogon_core::io::encoded_size(&doc, ExportFormat::Png, Options::default()).unwrap();
    let options = Options {
        resize: Resize::Percent(25),
        ..Options::default()
    };
    let tiny = photogon_core::io::encoded_size(&doc, ExportFormat::Png, options).unwrap();
    assert!(small > 100 && tiny < small);
}
