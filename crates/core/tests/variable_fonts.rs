//! The weights of a variable font, by the names Photoshop has for them. The
//! font was made for this test and holds one box.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::TextSpec;
use photogon_core::text::{FontLibrary, names};

const BOX: &[u8] = include_bytes!("fixtures/fonts/BoxVariable.ttf");

#[test]
fn a_variable_font_is_known_by_the_names_of_its_weights() {
    let mut fonts = FontLibrary::new(vec![BOX.to_vec()]);
    let found = |name: &str| names::from_postscript(name).map(|f| (f.family, f.weight));
    let boxes = |weight: u16| Some(("Box Variable".to_owned(), weight));
    assert_eq!(found("BoxRoman-Regular"), boxes(400));
    assert_eq!(found("BoxRoman-Bold"), boxes(700));
    assert_eq!(found("BoxRoman-ExtraLight"), boxes(200));
    // The name the file has for itself.
    assert_eq!(found("BoxVariable-Roman"), boxes(400));
    assert_eq!(found("BoxRoman-Thin"), None);
    // Written into a PSD the way Photoshop would.
    let bold = names::face("Box Variable", "", true, false).unwrap();
    assert_eq!(bold.face.postscript, "BoxRoman-Bold");
    let mut wide = |bold: bool| {
        let spec = TextSpec {
            text: "A".into(),
            family: "Box Variable".into(),
            size: 100.0,
            bold,
            ..TextSpec::default()
        };
        fonts.render(&spec).content_bounds().w
    };
    assert_eq!(wide(false), 20);
    assert!(wide(true) > 28, "{}", wide(true));
}
