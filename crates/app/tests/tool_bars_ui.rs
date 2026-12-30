//! The options 0.3 added to the painting and retouching tools, each used on
//! a picture.

#![allow(clippy::unwrap_used)]

mod common;

use common::mouse::{hold_drag, let_go};
use common::{App, choose, click, drag, frames, pixel, screen, settle, steps, with_document};
use egui::{Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use photogon::tools::{EraserMode, Tool};
use photogon_core::blend::BlendMode;
use photogon_core::paint::{HealMode, SampleFrom, SpotType};
use photogon_core::{Layer, LayerId};

fn noise(x: i32, y: i32) -> i32 {
    let h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h >> 16) % 21) as i32 - 10
}

fn grey(v: i32) -> [u8; 4] {
    let v = v.clamp(0, 255) as u8;
    [v, v, v, 255]
}

/// A 640 by 420 document whose only layer is painted by `f`.
fn picture(f: impl Fn(i32, i32) -> [u8; 4]) -> App {
    let mut h = with_document(640, 420);
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    let layer = doc.active_layer_mut().unwrap();
    for y in 0..420 {
        for x in 0..640 {
            layer.pixels.set8(x, y, f(x, y));
        }
    }
    settle(&mut h);
    h
}

fn new_layer(h: &mut App) -> LayerId {
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    let layer = Layer::raster(doc.allocate_id(), "Repairs");
    let id = doc.insert_top(layer);
    doc.active = Some(id);
    settle(h);
    id
}

fn at(h: &App, id: LayerId, x: i32, y: i32) -> [u8; 4] {
    let doc = &h.state().tab().unwrap().doc;
    doc.layer(id).unwrap().pixels.get8(x, y)
}

/// Alt-click, which sets the source of the copying tools.
fn set_source(h: &mut App, x: f32, y: f32) {
    let p = screen(h, x, y);
    hold_drag(h, p, p, PointerButton::Primary, Modifiers::ALT);
    let_go(h, p, PointerButton::Primary);
}

#[test]
fn the_eraser_erases_as_a_pencil_and_a_block_and_back_to_history() {
    let mut h = picture(|_, _| [40, 90, 160, 255]);
    let id = new_layer(&mut h);
    choose(&mut h, Tool::Brush);
    let o = &mut h.state_mut().tools.options;
    (o.brush.size, o.brush.hardness) = (120.0, 1.0);
    h.state_mut().foreground = [200, 30, 30, 255];
    drag(&mut h, (100.0, 200.0), (540.0, 200.0));
    choose(&mut h, Tool::Eraser);
    h.state_mut().tools.options.eraser.size = 21.0;
    h.state_mut().tools.options.erasers.mode = EraserMode::Pencil;
    drag(&mut h, (150.0, 200.0), (150.0, 200.0));
    let soft = (120..180).filter(|&x| !matches!(at(&h, id, x, 200)[3], 0 | 255));
    assert_eq!(soft.count(), 0, "a hard edge");
    assert_eq!(at(&h, id, 150, 200)[3], 0);
    // The block is 16 screen pixels wide whatever the brush size.
    h.state_mut().tools.options.erasers.mode = EraserMode::Block;
    let scale = h.state().tab().unwrap().view.scale();
    drag(&mut h, (300.0, 200.0), (300.0, 200.0));
    let wide = (250..350).filter(|&x| at(&h, id, x, 200)[3] == 0).count();
    assert!(
        (wide as f32 - 16.0 / scale).abs() <= 1.5,
        "{wide} at {scale}"
    );
    assert!(h.query_by_label("Hardness").is_none(), "nothing to set");
    // Erase to History brings back the opened state: a clear layer was not
    // there, so on the picture itself a stroke of paint goes away again.
    let base = h.state().tab().unwrap().doc.root()[0];
    h.state_mut().tab_mut().unwrap().doc.active = Some(base);
    h.state_mut().tools.options.erasers.mode = EraserMode::Brush;
    choose(&mut h, Tool::Brush);
    drag(&mut h, (100.0, 350.0), (300.0, 350.0));
    assert_eq!(at(&h, base, 200, 350), [200, 30, 30, 255]);
    choose(&mut h, Tool::Eraser);
    h.state_mut().background = [9, 9, 9, 255];
    click(&mut h, "Erase to History");
    drag(&mut h, (180.0, 350.0), (220.0, 350.0));
    let p = at(&h, base, 200, 350);
    assert!(p != [200, 30, 30, 255] && p != [9, 9, 9, 255], "{p:?}");
}

#[test]
fn cloning_and_healing_onto_an_empty_layer_see_the_layers_below() {
    let mut h = picture(|x, y| grey(90 + x / 5 + noise(x, y)));
    let id = new_layer(&mut h);
    choose(&mut h, Tool::Stamp);
    h.get_by_label("Ignore Adjustment Layers");
    h.state_mut().tools.options.clone_scope.from = SampleFrom::Below;
    h.state_mut().tools.options.stamp.size = 40.0;
    set_source(&mut h, 100.0, 100.0);
    drag(&mut h, (500.0, 100.0), (500.0, 100.0));
    let v = i32::from(at(&h, id, 500, 100)[0]);
    assert!((v - 110).abs() < 14, "a copy of the dark side: {v}");
    choose(&mut h, Tool::Heal);
    h.state_mut().tools.options.heal.size = 40.0;
    drag(&mut h, (500.0, 300.0), (500.0, 300.0));
    let v = i32::from(at(&h, id, 500, 300)[0]);
    assert!((v - 190).abs() < 14, "healed to the tones around it: {v}");
    assert_eq!(at(&h, id, 300, 200)[3], 0);
}

#[test]
fn clone_and_heal_follow_their_modes() {
    let mut h = picture(|x, _| if x < 320 { grey(60) } else { grey(200) });
    choose(&mut h, Tool::Stamp);
    h.state_mut().tools.options.stamp.blend = BlendMode::Lighten;
    set_source(&mut h, 100.0, 100.0);
    drag(&mut h, (500.0, 100.0), (520.0, 100.0));
    assert_eq!(pixel(&h, 510, 100), grey(200), "dark over light, lightened");
    choose(&mut h, Tool::Heal);
    h.get_by_label("Mode");
    h.state_mut().tools.options.heal_mode = HealMode::Blend(BlendMode::Darken);
    drag(&mut h, (500.0, 300.0), (520.0, 300.0));
    assert!(pixel(&h, 510, 300)[0] <= 200);
    assert_eq!(h.state().tools.options.stamp.blend, BlendMode::Lighten);
}

#[test]
fn spot_healing_offers_its_types_and_can_mend_onto_another_layer() {
    let spot = |x: i32, y: i32| (x - 320).pow(2) + (y - 200).pow(2) < 90;
    for kind in SpotType::ALL {
        let mut h = picture(|x, y| {
            if spot(x, y) {
                grey(5)
            } else {
                grey(150 + noise(x, y))
            }
        });
        let id = new_layer(&mut h);
        choose(&mut h, Tool::SpotHeal);
        assert!(h.query_all_by_label("Type").count() > 0);
        click(&mut h, "Sample All Layers");
        let o = &mut h.state_mut().tools.options.touch;
        (o.spot_type, o.spot.size) = (kind.0, 30.0);
        drag(&mut h, (320.0, 200.0), (320.0, 200.0));
        let p = at(&h, id, 320, 200);
        assert!(p[3] == 255 && p[0] > 120, "{}: {p:?}", kind.1);
    }
}

#[test]
fn patch_fills_the_selection_with_a_pattern() {
    let mut h = picture(|_, _| grey(140));
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (200.0, 150.0), (400.0, 280.0));
    choose(&mut h, Tool::Patch);
    h.get_by_label("Transparent");
    click(&mut h, "Use Pattern");
    settle(&mut h);
    assert_eq!(steps(&h), 2);
    let seen: Vec<u8> = (220..380).map(|x| pixel(&h, x, 200)[0]).collect();
    let (low, high) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
    assert!(high - low > 10, "a pattern shows: {low} to {high}");
    assert_eq!(pixel(&h, 100, 200), grey(140));
}

#[test]
fn the_touch_up_bars_have_photoshops_names_and_ticks() {
    let mut h = picture(|_, _| grey(140));
    let all = |h: &mut App, tool: Tool, labels: &[&str]| {
        choose(h, tool);
        frames(h);
        for l in labels {
            assert!(h.query_all_by_label(l).count() > 0, "{}: {l}", tool.label());
        }
    };
    all(
        &mut h,
        Tool::Blur,
        &["Mode", "Strength", "Sample All Layers"],
    );
    all(
        &mut h,
        Tool::Sharpen,
        &["Mode", "Sample All Layers", "Protect Detail"],
    );
    all(
        &mut h,
        Tool::Smudge,
        &["Mode", "Strength", "Finger Painting"],
    );
    all(&mut h, Tool::Dodge, &["Range", "Exposure", "Protect Tones"]);
    all(&mut h, Tool::Burn, &["Range", "Exposure", "Protect Tones"]);
    all(&mut h, Tool::Sponge, &["Mode", "Flow", "Vibrance"]);
    all(&mut h, Tool::HistoryBrush, &["Source", "Mode", "Opacity"]);
    all(&mut h, Tool::PatternStamp, &["Mode", "Pattern", "Aligned"]);
    all(
        &mut h,
        Tool::Pencil,
        &["Pressure for Size", "Pressure for Opacity"],
    );
    all(&mut h, Tool::Fill, &["Anti-alias", "Mode", "Tolerance"]);
    choose(&mut h, Tool::Dodge);
    frames(&mut h);
    assert!(h.query_by_label("Strength").is_none());
}

#[test]
fn finger_painting_smears_the_foreground_color() {
    let mut h = picture(|_, _| [255; 4]);
    h.state_mut().foreground = [255, 0, 0, 255];
    choose(&mut h, Tool::Smudge);
    click(&mut h, "Finger Painting");
    drag(&mut h, (200.0, 200.0), (320.0, 200.0));
    let p = pixel(&h, 210, 200);
    assert!(p[0] > 240 && p[1] < 200, "{p:?}");
}
