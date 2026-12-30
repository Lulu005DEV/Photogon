//! ICC conversions, checked against LittleCMS 2.14 (through Pillow) for the
//! two profiles Photogon ships, and against known colour relationships.

#![allow(clippy::unwrap_used)]

use photogon_core::cms::{Intent, Profile, Space, Transform};

const RGB: [[u8; 3]; 10] = [
    [255, 0, 0],
    [0, 255, 0],
    [0, 0, 255],
    [255, 255, 255],
    [0, 0, 0],
    [128, 128, 128],
    [200, 100, 50],
    [30, 120, 200],
    [250, 240, 10],
    [90, 200, 120],
];
/// `ImageCms.buildTransform(sRGB.icc, FOGRA39L_coated.icc, "RGB", "CMYK",
/// renderingIntent=1)` applied to `RGB`, 8-bit, no black point compensation.
const LCMS_CMYK: [[u8; 4]; 10] = [
    [0, 242, 254, 0],
    [168, 0, 253, 0],
    [243, 224, 0, 0],
    [0, 0, 0, 0],
    [212, 183, 115, 255],
    [131, 107, 106, 45],
    [9, 169, 225, 50],
    [213, 126, 0, 0],
    [19, 3, 242, 0],
    [158, 0, 169, 1],
];
const CMYK: [[u8; 4]; 10] = [
    [0, 0, 0, 0],
    [255, 0, 0, 0],
    [0, 255, 0, 0],
    [0, 0, 255, 0],
    [0, 0, 0, 255],
    [128, 64, 64, 32],
    [200, 150, 0, 20],
    [255, 255, 255, 255],
    [60, 60, 60, 0],
    [0, 0, 0, 128],
];
/// The same call the other way round, applied to `CMYK`.
const LCMS_RGB: [[u8; 3]; 10] = [
    [255, 255, 255],
    [0, 161, 228],
    [230, 12, 128],
    [255, 237, 0],
    [43, 43, 42],
    [130, 157, 168],
    [75, 102, 167],
    [28, 27, 24],
    [205, 194, 191],
    [158, 159, 159],
];

fn unit(v: u8) -> f32 {
    f32::from(v) / 255.0
}

fn worst(a: &[f32], b: &[u8]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x * 255.0 - f32::from(*y)).abs())
        .fold(0.0, f32::max)
}

#[test]
fn shipped_profiles_parse_and_describe_themselves() {
    let srgb = Profile::srgb();
    let press = Profile::press_cmyk().unwrap();
    assert_eq!((srgb.space(), press.space()), (Space::Rgb, Space::Cmyk));
    assert!(srgb.is_srgb() && !press.is_srgb());
    assert!(
        press.description().contains("FOGRA39L"),
        "{}",
        press.description()
    );
    for profile in Profile::built_in() {
        let again = Profile::parse(profile.bytes()).unwrap();
        assert_eq!(again.description(), profile.description());
    }
}

#[test]
fn rgb_to_press_inks_matches_littlecms() {
    let t = Transform::to_cmyk(
        &Profile::srgb(),
        &Profile::press_cmyk().unwrap(),
        Intent::RelativeColorimetric,
    )
    .unwrap();
    let source: Vec<f32> = RGB.iter().flatten().map(|v| unit(*v)).collect();
    let mut inks = vec![0.0; RGB.len() * 4];
    t.run(&source, &mut inks);
    let off = worst(&inks, LCMS_CMYK.as_flattened());
    eprintln!("RGB to CMYK, worst difference from LittleCMS: {off:.2} of 255");
    assert!(off <= 1.5, "{off}");
}

#[test]
fn press_inks_to_rgb_matches_littlecms() {
    let t = Transform::from_cmyk(
        &Profile::press_cmyk().unwrap(),
        &Profile::srgb(),
        Intent::RelativeColorimetric,
    )
    .unwrap();
    let source: Vec<f32> = CMYK.iter().flatten().map(|v| unit(*v)).collect();
    let mut rgb = vec![0.0; CMYK.len() * 3];
    t.run(&source, &mut rgb);
    let off = worst(&rgb, LCMS_RGB.as_flattened());
    eprintln!("CMYK to RGB, worst difference from LittleCMS: {off:.2} of 255");
    assert!(off <= 1.5, "{off}");
}

#[test]
fn converting_to_the_same_profile_changes_nothing() {
    let t = Transform::rgb(
        &Profile::srgb(),
        &Profile::srgb(),
        Intent::RelativeColorimetric,
    )
    .unwrap();
    let mut px = [
        [0.1, 0.5, 0.9, 0.25],
        [0.0, 0.0, 0.0, 1.0],
        [1.0, 1.0, 1.0, 0.0],
    ];
    let before = px;
    t.apply(&mut px);
    for (a, b) in px.iter().zip(before) {
        for c in 0..4 {
            assert!((a[c] - b[c]).abs() < 2e-3, "{a:?} {b:?}");
        }
        assert_eq!(a[3], b[3], "alpha is never touched");
    }
}

#[test]
fn wide_gamut_colours_leave_the_srgb_range_and_come_back() {
    let (p3, srgb) = (Profile::display_p3(), Profile::srgb());
    let to_srgb = Transform::rgb_extended(&p3, &srgb, Intent::RelativeColorimetric).unwrap();
    let to_p3 = Transform::rgb_extended(&srgb, &p3, Intent::RelativeColorimetric).unwrap();
    let mut px = [[0.0, 1.0, 0.0, 1.0]];
    to_srgb.apply(&mut px);
    assert!(px[0][0] < -0.1, "P3 green is outside sRGB: {:?}", px[0]);
    to_p3.apply(&mut px);
    assert!(
        (px[0][1] - 1.0).abs() < 0.01 && px[0][0].abs() < 0.01,
        "{:?}",
        px[0]
    );
}

#[test]
fn highlights_above_white_survive_a_conversion() {
    let t = Transform::rgb_extended(
        &Profile::srgb(),
        &Profile::display_p3(),
        Intent::RelativeColorimetric,
    )
    .unwrap();
    let mut px = [[2.0, 2.0, 2.0, 1.0]];
    t.apply(&mut px);
    assert!(px[0][0] > 1.5, "{:?}", px[0]);
}

#[test]
fn a_gray_profile_keeps_its_tone_curve() {
    let gray = Profile::parse(
        &moxcms::ColorProfile::new_gray_with_gamma(2.2)
            .encode()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(gray.space(), Space::Gray);
    let t = Transform::rgb(&gray, &Profile::srgb(), Intent::RelativeColorimetric).unwrap();
    let mut px = [
        [0.5, 0.5, 0.5, 1.0],
        [0.0, 0.0, 0.0, 1.0],
        [1.0, 1.0, 1.0, 1.0],
    ];
    t.apply(&mut px);
    assert!(
        (px[0][0] - 0.5).abs() < 0.02,
        "gamma 2.2 is close to sRGB: {:?}",
        px[0]
    );
    assert!((px[0][0] - px[0][2]).abs() < 1e-3);
    assert!(px[1][0].abs() < 0.01 && (px[2][0] - 1.0).abs() < 0.01);
}

#[test]
fn a_cmyk_profile_cannot_describe_rgb_pixels() {
    let press = Profile::press_cmyk().unwrap();
    assert!(Transform::rgb(&press, &Profile::srgb(), Intent::Perceptual).is_err());
}

#[test]
fn garbage_is_not_a_profile() {
    assert!(Profile::parse(b"definitely not an icc profile").is_err());
    assert!(Profile::parse(&[]).is_err());
}

#[test]
fn ordinary_conversions_clip_to_the_destination() {
    let t = Transform::rgb(
        &Profile::display_p3(),
        &Profile::srgb(),
        Intent::RelativeColorimetric,
    )
    .unwrap();
    let mut px = [[0.0, 1.0, 0.0, 1.0], [2.0, 2.0, 2.0, 1.0]];
    t.apply(&mut px);
    assert!(px[0][0] >= -1e-3 && px[0][1] <= 1.001, "{:?}", px[0]);
    assert!(px[1][0] <= 1.001, "{:?}", px[1]);
}
