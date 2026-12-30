//! Portrait retouch, a photo composite and a raw photo.

use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon_core::blend::BlendMode;
use photogon_core::doc::LayerKind;

use super::kit::*;

/// https://www.photoshopessentials.com/?p=913
#[test]
fn portrait_retouch() {
    let mut h = open(photo("portrait.png", 900, 1100));
    // 1 to 4: a copy of the Background, and blemishes clicked away.
    with(&mut h, C::DuplicateLayer, &[("As", "Spot Healing")]);
    change(&mut h, |d| {
        let spot = photogon_core::IRect::new(440, 700, 9, 9);
        let dark = vec![[60, 20, 20, 255]; 81];
        d.active_layer_mut().unwrap().write_canvas8(spot, &dark);
    });
    assert_eq!(pixel(&h, 444, 704), [60, 20, 20, 255]);
    choose(&mut h, Tool::SpotHeal);
    h.state_mut().tools.options.touch.spot.size = 26.0;
    drag(&mut h, (444.0, 704.0), (445.0, 704.0));
    settle(&mut h);
    assert_ne!(pixel(&h, 444, 704), [60, 20, 20, 255], "healed");
    // 5 to 9: High Pass 24, blurred by a third of that, Linear Light, Invert.
    with(&mut h, C::DuplicateLayer, &[("As", "Smooth Skin")]);
    with(&mut h, C::HighPass, &[("Radius (px)", "24")]);
    with(&mut h, C::GaussianBlur, &[("Radius (px)", "8")]);
    change(&mut h, |d| {
        d.active_layer_mut().unwrap().props.blend = BlendMode::LinearLight;
    });
    run_command(&mut h, C::Invert);
    settle(&mut h);
    // 10 and 11: Blend If with split sliders, in Blending Options.
    run_command(&mut h, C::BlendingOptions);
    frames(&mut h);
    assert!(sees(&h, "This Layer blend range"));
    ok(&mut h);
    // 12 to 16: a black mask, white where the skin is, half opacity.
    run_command(&mut h, C::MaskHideAll);
    settle(&mut h);
    let before = pixel(&h, 450, 600);
    brush(&mut h, 220.0, 0.2, [255; 4]);
    drag(&mut h, (380.0, 560.0), (520.0, 640.0));
    settle(&mut h);
    change(&mut h, |d| {
        d.active_layer_mut().unwrap().props.opacity = 0.5
    });
    let _ = before;
    assert!(doc(&h).active_layer().unwrap().mask.is_some());
    show(&h, "portrait.png");
}

/// https://pressbooks.library.torontomu.ca/photoshopped/chapter/tutorial4/
#[test]
fn composite() {
    let mut h = open(photo("street.png", 1200, 800));
    // Part 1: something placed, turned, cut out along a curved path.
    let file = answers(&mut h, "plate.png");
    let plate = photo("food.png", 600, 600);
    photogon_core::io::export(&plate, &file, photogon_core::io::ExportFormat::Png).unwrap();
    run_command(&mut h, C::PlaceFile);
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    rename(&mut h, "Croissant");
    change(&mut h, |d| {
        d.active_layer_mut().unwrap().props.opacity = 0.4
    });
    run_command(&mut h, C::TransformRotate);
    set(&mut h, "Angle", "75");
    click(&mut h, "Apply (Enter)");
    settle(&mut h);
    change(&mut h, |d| {
        d.active_layer_mut().unwrap().props.opacity = 1.0
    });
    choose(&mut h, Tool::CurvaturePen);
    let rim = [
        (600.0, 200.0),
        (780.0, 400.0),
        (600.0, 600.0),
        (420.0, 400.0),
        (600.0, 200.0),
    ];
    for at in rim {
        click_apart(&mut h, at);
    }
    let path = doc(&h).paths[0].clone();
    assert!(path.subpaths[0].closed && path.work);
    use photogon::tools::path_actions;
    use photogon_core::select::SelectOp;
    path_actions::select(h.state_mut(), &path, SelectOp::Replace, 0.0, true);
    run_command(&mut h, C::MaskRevealSelection);
    settle(&mut h);
    assert!(doc(&h).active_layer().unwrap().mask.is_some());
    // Levels and Color Balance clipped to it.
    for command in [C::Levels, C::ColorBalance] {
        h.state_mut().new_adjustment_layer(command);
        run_command(&mut h, C::ToggleClipping);
        settle(&mut h);
        assert!(doc(&h).active_layer().unwrap().props.clipped);
    }
    // A soft shadow under it: the color picked with Alt, ~ to take some off.
    pick(&mut h, "Croissant");
    h.state_mut().new_layer_below();
    settle(&mut h);
    brush(&mut h, 250.0, 0.0, [20, 20, 30, 255]);
    h.state_mut().tools.options.brush.opacity = 0.16;
    drag(&mut h, (650.0, 640.0), (800.0, 620.0));
    // Part 2: Curves made by Auto with colors found in the picture.
    pick(&mut h, "Croissant");
    h.state_mut().new_adjustment_layer(C::Curves);
    run_command(&mut h, C::ToggleClipping);
    only_panel(&mut h, photogon::workspace::layout::PanelId::Properties);
    settle(&mut h);
    frames(&mut h);
    click(&mut h, "Options…");
    frames(&mut h);
    assert!(sees(&h, "Find Dark & Light Colors"), "{}", labels(&h));
    click(&mut h, "Find Dark & Light Colors");
    settle(&mut h);
    let kind = &doc(&h).active_layer().unwrap().props.kind;
    let LayerKind::Adjustment(a) = kind else {
        panic!("a Curves layer is active");
    };
    let straight = photogon_core::adjust::straight_curves();
    assert_ne!(**a, photogon_core::adjust::Adjustment::Curves(straight));
    // Its shadow: the mask as a selection, filled, squashed, blurred.
    pick(&mut h, "Croissant");
    let id = active(&h);
    change(&mut h, |d| {
        photogon_core::select::load_mask(d, id, SelectOp::Replace);
    });
    h.state_mut().new_layer_below();
    run_command(&mut h, C::FillForeground);
    run_command(&mut h, C::Deselect);
    with(&mut h, C::GaussianBlur, &[("Radius (px)", "7")]);
    change(&mut h, |d| {
        let p = &mut d.active_layer_mut().unwrap().props;
        (p.blend, p.opacity) = (BlendMode::Multiply, 0.6);
    });
    show(&h, "composite.png");
    std::fs::remove_file(file).unwrap();
}

/// https://photography.tutsplus.com/tutorials/how-to-build-a-basic-photo-post-processing-workflow-with-adobe-camera-raw--cms-37944
#[test]
fn raw_photo() {
    let mut h = open(photo("raw.png", 1200, 800));
    let before = pixel(&h, 600, 700);
    run_command(&mut h, C::CameraRawFilter);
    settle(&mut h);
    frames(&mut h);
    // The groups the tutorial walks through are all there.
    for group in [
        "Light",
        "Color",
        "Effects",
        "Curve",
        "Color Grading",
        "Detail",
        "Optics",
        "Geometry",
    ] {
        assert!(sees(&h, group), "{group}");
    }
    for (name, value) in [("Shadows", "40"), ("Highlights", "-30"), ("Contrast", "15")] {
        set(&mut h, name, value);
    }
    click(&mut h, "OK");
    settle(&mut h);
    frames(&mut h);
    assert_ne!(pixel(&h, 600, 700), before);
    show(&h, "raw.png");
}
