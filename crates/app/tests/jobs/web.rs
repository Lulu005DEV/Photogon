//! A web banner in two sizes and a logo made of shapes.

use egui::{Key, Modifiers};
use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon::tools::shape_options::DrawMode;
use photogon_core::{Document, LayerKind};

use super::kit::*;

/// https://design.tutsplus.com/tutorials/how-to-make-an-effective-web-banner--cms-32610
#[test]
fn web_banner() {
    let mut h = open(Document::new(300, 600, Some([255; 4])));
    let file = answers(&mut h, "retro.png");
    let picture = photo("retro.png", 300, 420);
    photogon_core::io::export(&picture, &file, photogon_core::io::ExportFormat::Png).unwrap();
    run_command(&mut h, C::PlaceFile);
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    // A color under it and a brush over its edge, in one group.
    h.state_mut().foreground = [252, 241, 211, 255];
    run_command(&mut h, C::NewFillSolid);
    settle(&mut h);
    frames(&mut h);
    click(&mut h, "OK");
    settle(&mut h);
    run_command(&mut h, C::LowerLayer);
    settle(&mut h);
    let back: Vec<_> = doc(&h).root()[1..].to_vec();
    h.state_mut().tab_mut().unwrap().chosen = back;
    run_command(&mut h, C::GroupLayers);
    settle(&mut h);
    rename(&mut h, "Background picture");
    // The words and the button with its shadow.
    h.state_mut().foreground = [0, 0, 0, 255];
    h.state_mut().tools.options.text.size = 64.0;
    text_layer(&mut h, (60.0, 90.0), "Spring");
    h.state_mut().foreground = [216, 42, 46, 255];
    text_layer(&mut h, (75.0, 260.0), "SALE");
    h.state_mut().foreground = [255; 4];
    choose(&mut h, Tool::Rectangle);
    drag(&mut h, (77.0, 520.0), (222.0, 555.0));
    run_command(&mut h, C::StyleDropShadow);
    frames(&mut h);
    ok(&mut h);
    h.state_mut().foreground = [0, 0, 0, 255];
    h.state_mut().tools.options.text.size = 20.0;
    text_layer(&mut h, (20.0, 590.0), "Shop Now >");
    let names = |h: &App| -> Vec<String> {
        let ids = doc(h).root().iter();
        ids.map(|&i| doc(h).layer(i).unwrap().props.name.clone())
            .collect()
    };
    let copy = doc(&h).root()[2..].to_vec();
    h.state_mut().tab_mut().unwrap().chosen = copy;
    run_command(&mut h, C::GroupLayers);
    settle(&mut h);
    rename(&mut h, "Copy");
    assert_eq!(names(&h).len(), 3, "{:?}", names(&h));
    show(&h, "banner.png");
    // The second size gets the group from the first.
    run_command(&mut h, C::CopyLayers);
    add(&mut h, Document::new(500, 350, Some([255, 99, 75, 255])));
    run_command(&mut h, C::PasteLayers);
    settle(&mut h);
    assert!(names(&h).contains(&"Copy".to_owned()));
    show(&h, "banner-wide.png");
    std::fs::remove_file(file).unwrap();
}

/// https://www.creativebloq.com/how-to/make-a-logo-in-photoshop
#[test]
fn logo() {
    let mut h = open(Document::new(500, 500, Some([255; 4])));
    // An arrowhead drawn as a shape on the grid.
    run_command(&mut h, C::ViewGrid);
    run_command(&mut h, C::SnapGrid);
    h.state_mut().tools.options.shape.pen_mode = DrawMode::Shape;
    h.state_mut().foreground = [40, 90, 200, 255];
    choose(&mut h, Tool::Pen);
    let head = [
        (250.0, 50.0),
        (300.0, 200.0),
        (250.0, 150.0),
        (200.0, 200.0),
    ];
    for at in head.into_iter().chain([head[0]]) {
        click_apart(&mut h, at);
    }
    settle(&mut h);
    let kind = |h: &App| doc(h).active_layer().unwrap().props.kind.clone();
    assert!(matches!(kind(&h), LayerKind::Shape(_)));
    // A second one whose tip is pulled down with Direct Selection.
    run_command(&mut h, C::LayerViaCopy);
    settle(&mut h);
    choose(&mut h, Tool::DirectSelect);
    drag(&mut h, (250.0, 50.0), (250.0, 100.0));
    settle(&mut h);
    // Both in a group; three copies turned by a quarter each.
    let both = doc(&h).root()[1..].to_vec();
    h.state_mut().tab_mut().unwrap().chosen = both;
    run_command(&mut h, C::GroupLayers);
    settle(&mut h);
    for turn in 1..4 {
        run_command(&mut h, C::LayerViaCopy);
        settle(&mut h);
        if doc(&h).root().len() < 2 + turn {
            with(&mut h, C::DuplicateLayer, &[]);
        }
        run_command(&mut h, C::LayerClockwise);
        settle(&mut h);
        let id = active(&h);
        change(&mut h, |d| {
            let b = d.content_bounds(id);
            let (x, y) = (b.x + b.w / 2, b.y + b.h / 2);
            // The middle goes round the canvas' own.
            d.translate_layer(id, -(y - 250) + 250 - x, (x - 250) + 250 - y);
        });
    }
    assert_eq!(doc(&h).root().len(), 5);
    // A circle from its middle, a white box, words, all in the middle.
    h.state_mut().foreground = [20, 30, 60, 255];
    choose(&mut h, Tool::Ellipse);
    let (a, b) = (
        super::common::screen(&h, 250.0, 250.0),
        super::common::screen(&h, 320.0, 320.0),
    );
    mouse::drag_with(&mut h, a, b, Modifiers::ALT | Modifiers::SHIFT);
    settle(&mut h);
    let round = doc(&h).content_bounds(active(&h));
    assert!((round.w - round.h).abs() <= 1 && (round.x + round.w / 2 - 250).abs() <= 1);
    h.state_mut().foreground = [255; 4];
    choose(&mut h, Tool::Rectangle);
    drag(&mut h, (60.0, 215.0), (440.0, 285.0));
    h.state_mut().foreground = [20, 30, 60, 255];
    h.state_mut().tools.options.text.size = 56.0;
    text_layer(&mut h, (100.0, 270.0), "NORTH");
    run_command(&mut h, C::SelectAll);
    run_command(&mut h, C::AlignHCenter);
    settle(&mut h);
    let words = doc(&h).content_bounds(active(&h));
    assert!((words.x + words.w / 2 - 250).abs() <= 2, "{words:?}");
    show(&h, "logo.png");
}
