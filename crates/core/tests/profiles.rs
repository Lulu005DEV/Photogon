//! Assigning and converting profiles, the screen view, soft proof and the
//! gamut warning.

#![allow(clippy::unwrap_used)]

use photogon_core::cms::{Intent, Profile, ProofSetup, ViewAids, ViewSettings, ViewTransform};
use photogon_core::composite::{flatten, render_parts, render_tiles};
use photogon_core::history::History;
use photogon_core::{Depth, Document, LayerKind, TileCoord};

const REL: Intent = Intent::RelativeColorimetric;

fn doc(color: [u8; 4]) -> Document {
    Document::new(8, 8, Some(color))
}

fn pixel(doc: &Document) -> [u8; 4] {
    flatten(doc)[0]
}

fn near(a: u8, b: u8, tol: u8) -> bool {
    a.abs_diff(b) <= tol
}

#[test]
fn assigning_changes_the_tag_and_not_the_pixels() {
    let mut d = doc([200, 100, 50, 255]);
    d.assign_profile(Some(&Profile::display_p3())).unwrap();
    assert!(d.info.icc.is_some());
    assert_eq!(pixel(&d), [200, 100, 50, 255]);
    d.assign_profile(Some(&Profile::srgb())).unwrap();
    assert!(d.info.icc.is_none(), "sRGB is stored as no tag");
    assert!(
        d.assign_profile(Some(&Profile::press_cmyk().unwrap()))
            .is_err()
    );
}

#[test]
fn srgb_red_in_display_p3_has_the_known_numbers() {
    let mut d = doc([255, 0, 0, 255]);
    d.convert_profile(&Profile::display_p3(), REL).unwrap();
    let p = pixel(&d);
    // sRGB red is (0.918, 0.200, 0.138) in Display P3.
    assert!(
        near(p[0], 234, 2) && near(p[1], 51, 2) && near(p[2], 35, 2),
        "{p:?}"
    );
    d.convert_profile(&Profile::srgb(), REL).unwrap();
    let back = pixel(&d);
    assert!(
        near(back[0], 255, 1) && near(back[1], 0, 1) && near(back[2], 0, 1),
        "{back:?}"
    );
    assert!(d.info.icc.is_none());
}

#[test]
fn converting_carries_text_colours_and_deep_values() {
    let mut d = doc([0, 0, 0, 255]);
    let id = d.active.unwrap();
    if let Some(layer) = d.layer_mut(id) {
        let spec = photogon_core::doc::TextSpec {
            color: [255, 0, 0, 255],
            ..Default::default()
        };
        layer.props.kind = LayerKind::Text(Box::new(spec));
    }
    d.convert_profile(&Profile::display_p3(), REL).unwrap();
    let LayerKind::Text(spec) = &d.layer(id).unwrap().props.kind else {
        panic!("still text");
    };
    assert!(near(spec.color[0], 234, 2), "{:?}", spec.color);
    let mut hdr = doc([255, 255, 255, 255]);
    hdr.set_depth(Depth::Float);
    hdr.active_layer_mut()
        .unwrap()
        .pixels
        .set(0, 0, [2.0, 2.0, 2.0, 1.0]);
    hdr.convert_profile(&Profile::display_p3(), REL).unwrap();
    let v = hdr.active_layer().unwrap().pixels.get(0, 0);
    assert!(v[0] > 1.5, "32-bit keeps highlights: {v:?}");
}

#[test]
fn conversion_is_one_undo_step() {
    let before = doc([30, 120, 200, 255]);
    let mut after = before.clone();
    after.convert_profile(&Profile::display_p3(), REL).unwrap();
    let mut history = History::default();
    assert!(history.commit("Convert to Profile", &before, &after));
    history.undo(&mut after);
    assert!(after.info.icc.is_none());
    assert_eq!(pixel(&after), pixel(&before));
    history.redo(&mut after);
    assert!(after.info.icc.is_some());
}

fn view(doc: &Document, proof: &Profile, on: bool, gamut: bool) -> ViewTransform {
    let mut s = ViewSettings::new(ProofSetup::new(proof.clone(), REL));
    s.proof_colours = on;
    s.gamut_warning = gamut;
    ViewTransform::build(&doc.profile(), &s).unwrap().unwrap()
}

fn tile(d: &Document, v: Option<&ViewTransform>) -> [u8; 4] {
    let first = TileCoord::of(0, 0);
    render_parts(d, &[(first, first.rect())], v, &ViewAids::default())[0].pixels[0]
}

#[test]
fn a_tagged_document_is_shown_in_srgb() {
    let mut d = doc([234, 51, 35, 255]);
    d.assign_profile(Some(&Profile::display_p3())).unwrap();
    let v = view(&d, &Profile::srgb(), false, false);
    let shown = tile(&d, Some(&v));
    assert!(near(shown[0], 255, 2) && near(shown[1], 0, 2), "{shown:?}");
    assert_eq!(
        tile(&d, None),
        render_tiles(&d, &[TileCoord::of(0, 0)])[0].pixels[0]
    );
}

#[test]
fn gamut_warning_flags_colours_the_press_cannot_print() {
    let press = Profile::press_cmyk().unwrap();
    for (color, flagged) in [
        ([100, 100, 100, 255], false),
        ([200, 100, 50, 255], false),
        ([0, 255, 255, 255], true),
        ([0, 255, 0, 255], true),
    ] {
        let d = doc(color);
        let shown = tile(&d, Some(&view(&d, &press, false, true)));
        if flagged {
            assert_eq!(shown, [128, 128, 128, 255], "{color:?} should be marked");
        } else {
            assert_eq!(shown, color, "{color:?} should be left alone");
        }
    }
}

#[test]
fn a_wide_gamut_green_is_flagged_against_an_srgb_proof() {
    let marked = |color| {
        let mut d = doc(color);
        d.assign_profile(Some(&Profile::display_p3())).unwrap();
        let shown = |warn| tile(&d, Some(&view(&d, &Profile::srgb(), false, warn)));
        shown(true) != shown(false)
    };
    assert!(marked([0, 255, 0, 255]));
    assert!(!marked([128, 128, 128, 255]));
}

#[test]
fn proofing_shows_what_the_press_would_print() {
    let press = Profile::press_cmyk().unwrap();
    let d = doc([0, 0, 255, 255]);
    let v = view(&d, &press, true, false);
    let shown = tile(&d, Some(&v));
    // Printed blue is a duller, lighter purple than sRGB blue.
    assert!(shown[0] > 40 && shown[2] < 250, "{shown:?}");
    let grey = doc([128, 128, 128, 255]);
    let g = tile(&grey, Some(&view(&grey, &press, true, false)));
    assert!(
        near(g[0], 128, 3) && near(g[1], 128, 3) && near(g[2], 128, 3),
        "{g:?}"
    );
}

#[test]
fn built_in_profiles_are_well_formed_icc_files() {
    // libpng drops a profile whose length is not a multiple of four, that
    // disagrees with the size in its own header, or whose illuminant is not D50.
    for profile in Profile::built_in() {
        let bytes = profile.bytes();
        let declared = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        assert_eq!(declared, bytes.len(), "{}", profile.description());
        assert_eq!(bytes.len() % 4, 0, "{}", profile.description());
        let light = [0, 0, 0xF6, 0xD6, 0, 1, 0, 0, 0, 0, 0xD3, 0x2D];
        assert_eq!(bytes[68..80], light, "{}", profile.description());
        assert!(Profile::parse(bytes).is_ok(), "{}", profile.description());
    }
}
