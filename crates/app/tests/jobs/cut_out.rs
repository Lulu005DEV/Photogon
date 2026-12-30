//! A product cut out along a path, and a mockup that follows the cloth.

use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon::workspace::layout::PanelId;
use photogon_core::blend::BlendMode;
use photogon_core::filter::fx::FxKind;
use photogon_core::io::psd;

use super::common::panels::panel_menu;
use super::kit::*;

/// https://pathedits.com/blogs/tips/how-to-create-a-clipping-path-in-photoshop-2021
#[test]
fn product_cut_out() {
    let mut h = open(photo("product.png", 900, 700));
    // 1 and 2: the Pen tool in Path mode, all round the thing.
    choose(&mut h, Tool::Pen);
    for (from, to) in [
        ((450.0, 150.0), (560.0, 150.0)),
        ((680.0, 350.0), (680.0, 450.0)),
        ((450.0, 560.0), (340.0, 560.0)),
        ((220.0, 350.0), (220.0, 250.0)),
        ((450.0, 150.0), (450.0, 150.0)),
    ] {
        drag(&mut h, from, to);
    }
    assert!(doc(&h).paths[0].subpaths[0].closed);
    // 3 and 4: a name for it, and the clipping path.
    only_panels(&mut h, &[PanelId::Paths, PanelId::Layers]);
    let row = egui_kittest::kittest::Queryable::get_by_label(&h, "Work Path");
    let at = row.rect().center();
    mouse::double_click(&mut h, at);
    frames(&mut h);
    egui_kittest::kittest::Queryable::get_by_label(&h, "Name").type_text("shoe");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    panel_menu(&mut h, PanelId::Paths, "Clipping Path…");
    ok(&mut h);
    let path = &doc(&h).paths[0];
    assert!(path.name.contains("shoe"), "{}", path.name);
    assert_eq!(path.clipping, Some(0.0));
    // 5 and 6: Layer 0, a selection one pixel smaller, a mask from it.
    run_command(&mut h, C::LayerFromBackground);
    frames(&mut h);
    ok(&mut h);
    panel_menu(&mut h, PanelId::Paths, "Make Selection…");
    set(&mut h, "Feather Radius", "0");
    ok(&mut h);
    with(&mut h, C::Contract, &[("Radius", "1")]);
    run_command(&mut h, C::MaskRevealSelection);
    settle(&mut h);
    assert_eq!(pixel(&h, 20, 20)[3], 0);
    assert_eq!(pixel(&h, 450, 350)[3], 255);
    // Layout programs find the path in the file.
    let (bytes, _) = psd::to_bytes(doc(&h)).unwrap();
    let back = psd::from_bytes(&bytes).unwrap().doc;
    assert_eq!(back.paths[0].clipping, Some(0.0));
    show(&h, "product.png");
}

/// https://shotkit.com/displacement-map-photoshop/
#[test]
fn mockup() {
    let mut h = open(photo("cloth.png", 1000, 700));
    // 1 to 6: the green channel as a picture of its own, softened and saved.
    only_panel(&mut h, PanelId::Channels);
    click(&mut h, "Green");
    run_command(&mut h, C::ChannelDuplicate);
    set(&mut h, "As", "Displacement Map");
    let list = egui_kittest::kittest::Queryable::get_by_role_and_label(
        &h,
        egui::Role::ComboBox,
        "Document",
    );
    list.click();
    frames(&mut h);
    click(&mut h, "New");
    ok(&mut h);
    with(&mut h, C::GaussianBlur, &[("Radius (px)", "3")]);
    let map = answers(&mut h, "displacement-map.psd");
    photogon_core::io::psd::save(doc(&h), &map).unwrap();
    h.state_mut().close_tab(1);
    settle(&mut h);
    click(&mut h, "RGB composite");
    // 7: text as a smart object.
    h.state_mut().foreground = [170, 20, 30, 255];
    h.state_mut().tools.options.text.size = 190.0;
    text_layer(&mut h, (120.0, 430.0), "PHOTOGON");
    run_command(&mut h, C::ConvertToSmart);
    settle(&mut h);
    // 8: Displace with the saved map, which can be changed again later.
    filter(&mut h, FxKind::Displace);
    click(&mut h, "Choose…");
    settle(&mut h);
    ok(&mut h);
    let id = active(&h);
    assert!(doc(&h).is_smart(id), "the filter can be opened again");
    // 9: Multiply.
    change(&mut h, |d| {
        d.active_layer_mut().unwrap().props.blend = BlendMode::Multiply;
    });
    assert!(count(&h, |p| p[0] > 90 && p[1] < 60) > 5_000, "red letters");
    show(&h, "mockup.png");
    std::fs::remove_file(map).unwrap();
}
