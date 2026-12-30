//! Color Settings: the spaces pictures get, and how they are converted. One
//! test, as the settings are one for the whole program.

#![allow(clippy::unwrap_used)]

use photogon_core::cms::{Intent, Profile, Space, Tone, Working, work_with, working};
use photogon_core::composite::render_look;
use photogon_core::mode::{ColorMode, ModeRequest};
use photogon_core::{Document, IRect};

const SPOT: IRect = IRect {
    x: 2,
    y: 2,
    w: 1,
    h: 1,
};

/// How the picture looks on an sRGB screen.
fn look(doc: &Document) -> [f32; 4] {
    let mut px = render_look(doc, SPOT);
    let to = photogon_core::cms::Transform::rgb(
        &doc.profile(),
        &Profile::srgb(),
        Intent::RelativeColorimetric,
    );
    to.unwrap().apply(&mut px);
    px[0]
}

fn near(a: [f32; 4], b: [f32; 4], most: f32) {
    let far = a.iter().zip(b).map(|(a, b)| (a - b).abs());
    let far = far.fold(0.0, f32::max);
    assert!(far <= most, "{a:?} and {b:?} are {far} apart");
}

#[test]
fn working_spaces_are_used_and_nothing_changes_to_the_eye() {
    let first = Document::new(8, 8, Some([180, 90, 60, 255]));
    let mut gray = first.clone();
    gray.convert_mode(&ModeRequest::Gray).unwrap();
    assert!(gray.info.icc.is_none(), "sGray to begin with");
    let plain = look(&gray);

    assert!(work_with(Working {
        rgb: Profile::wide_gamut(),
        gray: Tone::Gain(20),
        ..Working::default()
    }));
    assert_eq!(working().gray, Tone::Gain(20));
    let mut gray = first.clone();
    gray.convert_mode(&ModeRequest::Gray).unwrap();
    assert_eq!(gray.profile().description(), "Dot Gain 20%");
    near(look(&gray), plain, 0.012);
    let stored = gray.active_layer().unwrap().pixel8(2, 2)[0];
    let other = (plain[0] * 255.0).round() as u8;
    assert!(
        stored + 10 < other,
        "sGray's middle lies elsewhere: {stored} {other}"
    );

    // Out of gray, and out of CMYK, into the RGB working space.
    gray.convert_mode(&ModeRequest::Rgb).unwrap();
    assert_eq!(gray.profile().bytes(), Profile::wide_gamut().bytes());
    near(look(&gray), plain, 0.015);
    let mut inks = first.clone();
    inks.convert_mode(&ModeRequest::Cmyk).unwrap();
    let printed = look(&inks);
    inks.convert_mode(&ModeRequest::Rgb).unwrap();
    assert_eq!(inks.profile().bytes(), Profile::wide_gamut().bytes());
    near(look(&inks), printed, 0.012);

    // Convert to Profile changes the mode where the profile asks for it.
    let mut doc = first.clone();
    let press = Profile::press_cmyk().unwrap();
    let intent = Intent::RelativeColorimetric;
    doc.convert_profile(&press, intent).unwrap();
    assert_eq!(doc.info.mode, ColorMode::Cmyk);
    near(look(&doc), look(&first), 0.02);
    assert!(doc.assign_profile(Some(&Profile::srgb())).is_err());
    doc.convert_profile(&Profile::display_p3(), intent).unwrap();
    assert_eq!(
        (doc.info.mode.clone(), doc.profile().space()),
        (ColorMode::Rgb, Space::Rgb)
    );
    near(look(&doc), look(&first), 0.02);
    doc.convert_profile(&Tone::Gamma(220).profile(), intent)
        .unwrap();
    assert_eq!(doc.info.mode, ColorMode::Gray);
    near(look(&doc), plain, 0.03);
}
