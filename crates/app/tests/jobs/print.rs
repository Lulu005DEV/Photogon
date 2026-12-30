//! A poster and a flyer for a print shop.

use photogon::commands::Command as C;
use photogon::dialogs::{Dialog, NewDocument, NewMode};
use photogon::settings::ExportKind;
use photogon::tools::Tool;
use photogon_core::mode::ColorMode;

use super::kit::*;

/// https://design.tutsplus.com/tutorials/how-to-create-a-poster-using-layer-masks-in-photoshop--cms-30741
#[test]
fn poster() {
    let mut h = open(photo("flowers.png", 900, 1200));
    // The cut-out: a copy with a mask that is painted black.
    with(&mut h, C::DuplicateLayer, &[("As", "Flowers")]);
    run_command(&mut h, C::MaskRevealAll);
    brush(&mut h, 160.0, 0.6, [0, 0, 0, 255]);
    drag(&mut h, (40.0, 60.0), (860.0, 60.0));
    drag(&mut h, (60.0, 80.0), (60.0, 1100.0));
    settle(&mut h);
    let source = h.state().tab().unwrap().id;
    // The page: 1275 by 1650 at 150, black with the bucket, guides.
    let page = NewDocument {
        name: "Woman Up".into(),
        width: 1275.0,
        height: 1650.0,
        dpi: 150.0,
        ..NewDocument::default()
    };
    add(&mut h, page.create([[0, 0, 0, 255], [255; 4]]));
    h.state_mut().foreground = [0, 0, 0, 255];
    choose(&mut h, Tool::Fill);
    drag(&mut h, (600.0, 800.0), (600.0, 800.0));
    settle(&mut h);
    assert_eq!(pixel(&h, 5, 5), [0, 0, 0, 255]);
    // The flowers come over with Duplicate Layer.
    h.state_mut().switch_to(0);
    settle(&mut h);
    let layer = doc(&h).active_layer().unwrap().clone();
    assert_eq!(h.state().tab().unwrap().id, source);
    run_command(&mut h, C::CopyLayers);
    h.state_mut().switch_to(1);
    settle(&mut h);
    run_command(&mut h, C::PasteLayers);
    settle(&mut h);
    assert_eq!(doc(&h).active_layer().unwrap().props.name, layer.props.name);
    assert!(doc(&h).active_layer().unwrap().mask.is_some());
    // Smaller, with numbers in the options bar.
    run_command(&mut h, C::FreeTransform);
    set(&mut h, "W", "80%");
    click(&mut h, "Apply (Enter)");
    settle(&mut h);
    // The words, turned, with a shadow that the second one gets, too.
    h.state_mut().foreground = [255; 4];
    h.state_mut().tools.options.text.size = 210.0;
    text_layer(&mut h, (200.0, 800.0), "Woman Up");
    run_command(&mut h, C::LayerCounterClockwise);
    settle(&mut h);
    run_command(&mut h, C::StyleDropShadow);
    frames(&mut h);
    ok(&mut h);
    run_command(&mut h, C::CopyStyle);
    h.state_mut().tools.options.text.size = 40.0;
    text_layer(&mut h, (980.0, 180.0), "8 March");
    run_command(&mut h, C::PasteStyle);
    settle(&mut h);
    assert!(doc(&h).active_layer().unwrap().props.effects.any_enabled());
    // Brightness/Contrast over everything.
    h.state_mut().new_adjustment_layer(C::BrightnessContrast);
    change(&mut h, |d| {
        let layer = d.active_layer_mut().unwrap();
        if let photogon_core::LayerKind::Adjustment(a) = &mut layer.props.kind {
            **a = photogon_core::adjust::Adjustment::BrightnessContrast {
                brightness: 15,
                contrast: 20,
                legacy: false,
            };
        }
    });
    assert!(
        count(&h, |p| p[..3].iter().all(|v| *v > 240)) > 8_000,
        "words"
    );
    show(&h, "poster.png");
}

/// https://www.adobe.com/in/creativecloud/roc/blog/design/make-flyer-in-photoshop.html
#[test]
fn flyer() {
    // A5 with 3 mm more on every side, for four inks.
    let page = NewDocument {
        name: "Flyer".into(),
        width: 1819.0 / 2.0,
        height: 2551.0 / 2.0,
        dpi: 150.0,
        mode: NewMode::Cmyk,
        ..NewDocument::default()
    };
    let mut h = super::common::harness();
    h.state_mut().settings.look.task_bar = false;
    let made = page.create([[0, 0, 0, 255], [255; 4]]);
    h.state_mut().new_untitled(made);
    settle(&mut h);
    assert_eq!(doc(&h).info.mode, ColorMode::Cmyk);
    let file = answers(&mut h, "flyer-photo.png");
    let picture = photo("food.png", 910, 700);
    photogon_core::io::export(&picture, &file, photogon_core::io::ExportFormat::Png).unwrap();
    run_command(&mut h, C::PlaceFile);
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    // A box for the words, and the words.
    h.state_mut().foreground = [180, 30, 40, 255];
    choose(&mut h, Tool::Rectangle);
    drag(&mut h, (90.0, 760.0), (820.0, 1160.0));
    h.state_mut().foreground = [255; 4];
    h.state_mut().tools.options.text.size = 96.0;
    text_layer(&mut h, (130.0, 900.0), "Fresh daily");
    settle(&mut h);
    show(&h, "flyer.png");
    // A PDF with 3 mm bleed and crop marks, through Export As.
    let pdf = answers(&mut h, "flyer.pdf");
    run_command(&mut h, C::Export);
    frames(&mut h);
    if let Some(Dialog::Export(e)) = &mut h.state_mut().dialog {
        e.choose(ExportKind::Pdf);
    }
    frames(&mut h);
    set(&mut h, "Bleed", "3");
    click(&mut h, "Crop Marks");
    click(&mut h, "Export…");
    settle(&mut h);
    frames(&mut h);
    let bytes = std::fs::read(&pdf).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.starts_with("%PDF"), "{:?}", &bytes[..20]);
    assert!(text.contains("/TrimBox"), "cut marks have their box");
    let spaces: Vec<&str> = text
        .split("/ColorSpace")
        .skip(1)
        .map(|t| &t[..60])
        .collect();
    assert!(
        text.contains("/DeviceCMYK") || text.contains("/ICCBased"),
        "{spaces:?}"
    );
    std::fs::remove_file(pdf).unwrap();
    std::fs::remove_file(file).unwrap();
}
