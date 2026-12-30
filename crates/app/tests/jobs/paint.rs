//! A drawing from sketch to finished picture.

use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon_core::blend::BlendMode;
use photogon_core::filter::fx::FxKind;
use photogon_core::{Document, LayerKind};

use super::kit::*;

/// https://design.tutsplus.com/tutorials/how-to-draw-in-photoshop--cms-36853
#[test]
fn digital_painting() {
    // The reference is made simple with Cutout, in the Filter Gallery.
    let mut h = open(photo("bird.png", 500, 350));
    run_command(&mut h, C::ImageFlipHorizontal);
    run_command(&mut h, C::FilterGallery);
    settle(&mut h);
    frames(&mut h);
    let cutout = egui_kittest::kittest::Queryable::get_by_label_contains(&h, "Cutout");
    cutout.click();
    settle(&mut h);
    click(&mut h, "OK");
    settle(&mut h);
    show(&h, "painting-reference.png");
    // Line art on a layer of its own: one closed outline.
    add(&mut h, Document::new(1250, 875, Some([255; 4])));
    run_command(&mut h, C::NewLayer);
    rename(&mut h, "Line art");
    brush(&mut h, 9.0, 1.0, [30, 20, 20, 255]);
    let ring: Vec<(f32, f32)> = (0..=60)
        .map(|i| {
            let a = i as f32 / 60.0 * std::f32::consts::TAU;
            (620.0 + 260.0 * a.cos(), 430.0 + 170.0 * a.sin())
        })
        .collect();
    super::common::trace(&mut h, &ring);
    settle(&mut h);
    // The inside: the wand outside of it, turned round, filled below.
    choose(&mut h, Tool::Wand);
    drag(&mut h, (30.0, 30.0), (30.0, 30.0));
    run_command(&mut h, C::InvertSelection);
    h.state_mut().new_layer_below();
    rename(&mut h, "Bird mask");
    h.state_mut().foreground = [90, 130, 190, 255];
    choose(&mut h, Tool::Fill);
    drag(&mut h, (620.0, 430.0), (620.0, 430.0));
    run_command(&mut h, C::Deselect);
    settle(&mut h);
    assert_eq!(pixel(&h, 620, 430), [90, 130, 190, 255]);
    assert_eq!(pixel(&h, 40, 40), [255; 4]);
    // A second color on a clipped layer, smudged by the Mixer Brush.
    run_command(&mut h, C::NewLayer);
    run_command(&mut h, C::ToggleClipping);
    brush(&mut h, 120.0, 1.0, [220, 190, 120, 255]);
    drag(&mut h, (300.0, 520.0), (950.0, 520.0));
    choose(&mut h, Tool::MixerBrush);
    drag(&mut h, (400.0, 460.0), (800.0, 470.0));
    settle(&mut h);
    assert_eq!(pixel(&h, 40, 520), [255; 4], "clipped to the bird");
    // Shadows on a white layer that multiplies.
    run_command(&mut h, C::NewLayer);
    run_command(&mut h, C::ToggleClipping);
    h.state_mut().foreground = [255; 4];
    run_command(&mut h, C::FillForeground);
    change(&mut h, |d| {
        d.active_layer_mut().unwrap().props.blend = BlendMode::Multiply;
    });
    brush(&mut h, 150.0, 0.3, [190, 190, 120, 255]);
    drag(&mut h, (380.0, 560.0), (860.0, 560.0));
    settle(&mut h);
    // A tree, copied, blurred behind it, on a sky.
    pick(&mut h, "Background");
    h.state_mut().foreground = [190, 215, 240, 255];
    run_command(&mut h, C::NewFillGradient);
    settle(&mut h);
    h.state_mut().dialog = None;
    let kind = &doc(&h).active_layer().unwrap().props.kind;
    assert!(matches!(kind, LayerKind::Fill(_)));
    run_command(&mut h, C::NewLayer);
    filter(&mut h, FxKind::Tree);
    click(&mut h, "OK");
    settle(&mut h);
    with(&mut h, C::GaussianBlur, &[("Radius (px)", "2")]);
    run_command(&mut h, C::SelectAll);
    show(&h, "painting.png");
    // Everything as one picture, smaller, as a PNG.
    run_command(&mut h, C::CopyMerged);
    settle(&mut h);
    run_command(&mut h, C::Paste);
    settle(&mut h);
    let bounds = doc(&h).content_bounds(active(&h));
    assert_eq!((bounds.w, bounds.h), (1250, 875));
}
