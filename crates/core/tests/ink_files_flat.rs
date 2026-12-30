//! CMYK and gray in JPEG and PNG, smaller copies, and channels when a picture
//! changes its size.

#![allow(clippy::unwrap_used)]

mod ink_file;

use ink_file::{SPOT, apart, fill, picture, place, there_and_back, whole};
use photogon_core::doc::ChannelKind;
use photogon_core::io::{ExportFormat, Options, Resize};
use photogon_core::mode::{ColorMode, ModeRequest};
use photogon_core::tile::Plane;
use photogon_core::{Depth, IRect};

#[test]
fn jpeg_holds_inks_and_gray() {
    let format = ExportFormat::Jpeg(98);
    let doc = picture(&ModeRequest::Cmyk, Depth::Eight, false);
    let again = there_and_back(&doc, "inks.jpg", format, Options::default());
    assert_eq!(again.info.mode, ColorMode::Cmyk);
    let far = apart(&whole(&doc), &whole(&again));
    assert!(far < 0.03, "{far}");
    let doc = picture(&ModeRequest::Gray, Depth::Eight, false);
    let again = there_and_back(&doc, "gray.jpg", format, Options::default());
    assert_eq!(again.info.mode, ColorMode::Gray);
    let bytes = std::fs::read(place("gray.jpg")).unwrap();
    let frame = bytes.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    assert_eq!(bytes[frame + 9], 1, "one channel");
}

#[test]
fn a_gray_png_has_one_channel_and_stays_gray() {
    for depth in [Depth::Eight, Depth::Sixteen] {
        let doc = picture(&ModeRequest::Gray, depth, true);
        let again = there_and_back(&doc, "gray.png", ExportFormat::Png, Options::default());
        assert_eq!((&again.info.mode, again.depth), (&ColorMode::Gray, depth));
        let far = apart(&whole(&doc), &whole(&again));
        assert!(far < 0.005, "{far}");
    }
}

#[test]
fn a_smaller_file_keeps_the_numbers_too() {
    let mut doc = picture(&ModeRequest::Cmyk, Depth::Eight, false);
    let area = doc.canvas();
    let px = vec![[0.8, 0.6, 0.4, 1.0, 0.2]; area.area()];
    doc.active_layer_mut().unwrap().write_whole(area, &px);
    doc.add_channel(Some("Orange".into()), SPOT, Plane::new(90u8));
    let o = Options {
        resize: Resize::Percent(50),
        ..Options::default()
    };
    let again = there_and_back(&doc, "half.tif", ExportFormat::Tiff, o);
    assert_eq!((again.width, again.height), (24, 20));
    assert_eq!(again.info.mode, ColorMode::Cmyk);
    assert_eq!(again.channels()[0].plane.get(10, 10), 90);
    let all = vec![[0.8, 0.6, 0.4, 1.0, 0.2]; again.canvas().area()];
    assert!(apart(&all, &whole(&again)) < 0.005);
}

#[test]
fn image_size_takes_the_channels_along() {
    let mut doc = picture(&ModeRequest::Rgb, Depth::Eight, false);
    let mut half = Plane::new(0u8);
    fill(&mut half, IRect::new(0, 0, 24, 40), 255);
    doc.add_channel(None, ChannelKind::Alpha, half);
    let mut fonts = photogon_core::text::FontLibrary::new(Vec::new());
    photogon_core::transform::resize_image(&mut doc, 96, 80, &mut fonts);
    let plane = &doc.channels()[0].plane;
    assert_eq!((plane.get(40, 70), plane.get(60, 10)), (255, 0));
}
