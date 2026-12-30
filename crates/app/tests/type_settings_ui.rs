//! The Type bar, the Character panel and the formatting keys (0.3 Phase 7).

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, text_layer, with_document};
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;
use photogon::tools::text_format::{self, Change};
use photogon_core::LayerKind;
use photogon_core::doc::{AntiAlias, AutoKern, Caps, CharStyle, TextAlign, TextSpec};

const CTRL_SHIFT: Modifiers = Modifiers {
    alt: false,
    ctrl: true,
    shift: true,
    mac_cmd: false,
    command: true,
};

fn spec(h: &App) -> TextSpec {
    let doc = &h.state().tab().unwrap().doc;
    match &doc.active_layer().unwrap().props.kind {
        LayerKind::Text(s) => (**s).clone(),
        _ => panic!("the active layer is not text"),
    }
}

fn type_text(h: &mut App, text: &str) {
    h.input_mut().events.push(Event::Text(text.into()));
    h.step();
    h.step();
}

fn press(h: &mut App, mods: Modifiers, key: Key) {
    h.key_press_modifiers(mods, key);
    h.step();
    h.step();
}

fn typing(text: &str) -> App {
    let mut h = with_document(600, 400);
    choose(&mut h, Tool::Text);
    drag(&mut h, (60.0, 200.0), (60.0, 200.0));
    h.run_steps(4);
    type_text(&mut h, text);
    h
}

fn pick(h: &mut App, menu: &str, entry: &str) {
    // The options bar comes before Properties, which has some of the same.
    h.get_all_by_label(menu).next().unwrap().click();
    h.run_steps(3);
    h.get_by_label(entry).click();
    h.run_steps(3);
}

#[test]
fn the_bar_sets_style_smoothing_and_orientation() {
    let mut h = typing("Styles");
    press(&mut h, Modifiers::COMMAND, Key::A);
    h.state_mut().tools.options.text.family = String::new();
    let id = h.state().tools.text.as_ref().unwrap().layer;
    photogon::tools::update_text(h.state_mut(), id, |s| s.family = "Fira Sans".into());
    h.run_steps(3);
    pick(&mut h, "Font style", "SemiBold");
    assert_eq!(spec(&h).filled_at(0).face.as_deref(), Some("SemiBold"));
    pick(
        &mut h,
        "Anti-aliasing: how the edges of the letters are smoothed",
        "Crisp",
    );
    assert_eq!(spec(&h).anti_alias, AntiAlias::Crisp);
    h.get_by_label("Switch between horizontal and vertical text")
        .click();
    h.run_steps(3);
    assert!(spec(&h).vertical);
}

#[test]
fn leading_and_kerning_come_from_the_character_panel() {
    use photogon::workspace::layout::PanelId as P;
    let mut h = typing("AVA");
    press(&mut h, Modifiers::COMMAND, Key::A);
    common::only_panel(&mut h, P::Character);
    common::type_into(&mut h, "Leading", "30");
    let dpi = h.state().tab().unwrap().doc.info.dpi;
    let leading = spec(&h).filled_at(0).leading.unwrap();
    assert!((leading - 30.0 / 72.0 * dpi).abs() < 0.01, "{leading}");
    common::type_into(&mut h, "Leading", "auto");
    assert_eq!(spec(&h).filled_at(0).leading, Some(0.0));
    pick(&mut h, "Kerning", "Optical (basic)");
    assert_eq!(spec(&h).filled_at(1).auto_kern, Some(AutoKern::Optical));
    h.get_by_label("Faux Bold").click();
    h.run_steps(3);
    assert_eq!(spec(&h).filled_at(1).bold, Some(true));
}

#[test]
fn formatting_keys_work_while_typing() {
    let mut h = typing("keys");
    press(&mut h, Modifiers::COMMAND, Key::A);
    press(&mut h, CTRL_SHIFT, Key::B);
    assert!(h.state().tools.text.is_some(), "still typing");
    assert_eq!(spec(&h).filled_at(0).bold, Some(true));
    press(&mut h, CTRL_SHIFT, Key::B);
    assert_eq!(spec(&h).filled_at(0).bold, Some(false));
    press(&mut h, CTRL_SHIFT, Key::K);
    assert_eq!(spec(&h).filled_at(0).caps, Some(Caps::All));
    press(&mut h, CTRL_SHIFT, Key::C);
    assert_eq!(spec(&h).align, TextAlign::Center);
    let before = spec(&h).filled_at(0).size.unwrap();
    press(&mut h, CTRL_SHIFT, Key::Period);
    assert!(spec(&h).filled_at(0).size.unwrap() > before);
    press(&mut h, Modifiers::ALT, Key::ArrowRight);
    assert_eq!(spec(&h).filled_at(0).tracking, Some(20.0));
}

#[test]
fn the_panels_set_up_the_next_text_before_there_is_any() {
    let mut h = with_document(800, 600);
    let next = text_format::shown_or_next(h.state());
    assert!(next.id.is_none());
    let change = Change {
        chars: CharStyle {
            size: Some(64.0),
            caps: Some(Caps::All),
            ..CharStyle::default()
        },
        ..Change::default()
    };
    text_format::apply(h.state_mut(), None, &change);
    text_format::paragraph(h.state_mut(), None, |p| p.indent_left = 20.0);
    text_layer(&mut h, (120.0, 200.0), "caps");
    let shown = text_format::shown(h.state()).unwrap();
    assert_eq!(shown.spec.size, 64.0);
    assert_eq!(shown.style.caps, Some(Caps::All));
    assert_eq!(shown.spec.para_style(0).indent_left, 20.0);
}
