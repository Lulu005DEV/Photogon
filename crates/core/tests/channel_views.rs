//! Channels on screen: tinted overlays, plates and the Lab maths.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::{ChannelKind, Document};
use photogon_core::select::{self, SelectOp, rectangle};
use photogon_core::{IRect, Plane};

fn doc_with_selection() -> Document {
    let mut doc = Document::new(100, 80, Some([255; 4]));
    let canvas = doc.canvas();
    select::apply(
        &mut doc,
        rectangle(canvas, IRect::new(10, 10, 40, 30)),
        SelectOp::Replace,
        0.0,
    );
    doc
}
use photogon_core::TileCoord;
use photogon_core::cms::ViewAids;
use photogon_core::cms::{ViewSettings, ViewTransform, default_proof};
use photogon_core::composite::{RenderedTile, flatten, render_parts, render_tiles};
use photogon_core::mode::{ColorMode, Plate, lab_of, plate_values, plates_for};

/// The first tile as the window shows it.
fn on_screen(doc: &Document) -> RenderedTile {
    let first = TileCoord::of(0, 0);
    render_parts(doc, &[(first, first.rect())], None, &ViewAids::default()).remove(0)
}

fn shown(doc: &Document) -> [u8; 4] {
    on_screen(doc).pixels[20 * 100 + 20]
}

#[test]
fn a_visible_alpha_channel_tints_masked_areas_on_screen_only() {
    let mut doc = doc_with_selection();
    let id = doc.save_selection(None, SelectOp::Replace).unwrap();
    assert_eq!(shown(&doc), [255; 4]);
    doc.channel_mut(id).unwrap().visible = true;
    let inside = shown(&doc);
    assert_eq!(inside, [255; 4], "selected (white) areas stay clear");
    let outside = on_screen(&doc).pixels[5];
    assert!(
        outside[0] == 255 && outside[1] < 200,
        "masked areas turn red: {outside:?}"
    );
    // Exports and flattening never include the overlay.
    assert_eq!(flatten(&doc)[5], [255; 4]);
    assert_eq!(
        render_tiles(&doc, &[TileCoord::of(0, 0)])[0].pixels[5],
        [255; 4]
    );
}

#[test]
fn a_spot_channel_shows_in_its_colour_at_its_solidity() {
    let mut doc = Document::new(100, 80, Some([255; 4]));
    let spot = ChannelKind::Spot {
        color: [0, 0, 200, 255],
        solidity: 100,
    };
    let id = doc.add_channel(None, spot, Plane::new(255));
    doc.channel_mut(id).unwrap().visible = true;
    assert_eq!(shown(&doc), [0, 0, 200, 255]);
}

#[test]
fn the_dirty_tiles_include_channel_changes() {
    let mut doc = doc_with_selection();
    let id = doc.save_selection(None, SelectOp::Replace).unwrap();
    let before = doc.clone();
    doc.channel_mut(id).unwrap().visible = true;
    assert!(!photogon_core::composite::dirty_tiles(Some(&before), &doc).is_empty());
}

fn view_of(plate: Plate) -> ViewTransform {
    let mut settings = ViewSettings::new(default_proof());
    settings.plate = Some(plate);
    ViewTransform::build(&photogon_core::cms::Profile::srgb(), &settings)
        .unwrap()
        .unwrap()
}

#[test]
fn plates_show_one_channel_as_gray() {
    let one = |plate| {
        let whole = || vec![[1.0, 0.25, 0.0, 1.0, 1.0]];
        view_of(plate).one_channel(false, whole).unwrap()[0]
    };
    assert_eq!(one(Plate::Rgb(0)), [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(one(Plate::Rgb(1)), [0.25, 0.25, 0.25, 1.0]);
    let names = |m: &ColorMode| plates_for(m).iter().map(|p| p.label()).collect::<Vec<_>>();
    assert_eq!(names(&ColorMode::Rgb), ["Red", "Green", "Blue"]);
    assert_eq!(
        names(&ColorMode::Cmyk),
        ["Cyan", "Magenta", "Yellow", "Black"]
    );
    assert_eq!(names(&ColorMode::Lab), ["Lightness", "a", "b"]);
    // One channel, or channels that are the picture's layers.
    assert!(names(&ColorMode::Multichannel).is_empty());
    assert!(names(&ColorMode::Gray).is_empty());
}

#[test]
fn ink_plates_show_black_where_there_is_ink() {
    // Cyan, magenta, yellow, alpha, black: 1 is no ink. Clear is bare paper.
    let block = [[0.25, 0.5, 0.75, 1.0, 0.1], [0.0, 0.0, 0.0, 0.0, 0.0]];
    let near = |a: Vec<f32>, b: [f32; 2]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(near(plate_values(Plate::Ink(0), &block), [0.25, 1.0]));
    assert!(near(plate_values(Plate::Ink(3), &block), [0.1, 1.0]));
}

#[test]
fn lab_values_match_the_known_ones() {
    // sRGB white is L* 100, a* 0, b* 0; sRGB red is about L* 54, a* 81, b* 70
    // (D50 white, as ICC profiles use).
    let white = lab_of([1.0, 1.0, 1.0, 1.0]);
    assert!(
        (white[0] - 100.0).abs() < 0.2 && white[1].abs() < 0.5 && white[2].abs() < 0.5,
        "{white:?}"
    );
    let red = lab_of([1.0, 0.0, 0.0, 1.0]);
    assert!(
        (red[0] - 54.3).abs() < 0.6 && (red[1] - 80.8).abs() < 1.5 && (red[2] - 69.9).abs() < 1.5,
        "{red:?}"
    );
    let black = lab_of([0.0, 0.0, 0.0, 1.0]);
    assert!(black[0].abs() < 0.1, "{black:?}");
}
