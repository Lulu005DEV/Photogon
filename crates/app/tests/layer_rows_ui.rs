//! 0.3 Phase 5: the rows of the Layers panel. Picking, eyes, double-clicks,
//! mask thumbnails and dragging.

#![allow(clippy::unwrap_used)]

mod common;

use common::layer_rows::{blank, picture, rect, targets};
use common::mouse::{click_with, double_click, hold_drag, let_go};
use common::{App, run_command, settle};
use egui::{Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::workspace::layout::PanelId;
use photogon_core::IRect;
use photogon_core::doc::{MaskStart, add_mask};

const ALT: Modifiers = Modifiers::ALT;

fn shown(h: &App) -> Vec<String> {
    let doc = &h.state().tab().unwrap().doc;
    let on = doc.rows().into_iter().filter(|r| doc.is_shown(r.id));
    on.map(|r| doc.layer(r.id).unwrap().props.name.clone())
        .collect()
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

#[test]
fn the_empty_part_of_a_row_picks_the_layer_with_the_same_keys() {
    let (mut h, [one, two, three]) = picture();
    let at = blank(&h, "One");
    click_with(&mut h, at, Modifiers::NONE);
    assert_eq!(targets(&h), [one]);
    let at = blank(&h, "Three");
    click_with(&mut h, at, Modifiers::COMMAND);
    assert_eq!(targets(&h), [one, three]);
    click_with(&mut h, at, Modifiers::NONE);
    let at = blank(&h, "One");
    click_with(&mut h, at, Modifiers::SHIFT);
    assert_eq!(targets(&h), [one, two, three]);
}

#[test]
fn alt_click_on_an_eye_shows_one_layer_and_again_brings_the_rest_back() {
    let (mut h, _) = picture();
    let at = rect(&h, "Hide One").center();
    click_with(&mut h, at, Modifiers::NONE);
    assert_eq!(shown(&h), ["Three", "Two", "Background"]);
    let at = rect(&h, "Hide Two").center();
    click_with(&mut h, at, ALT);
    assert_eq!(shown(&h), ["Two"]);
    click_with(&mut h, at, ALT);
    assert_eq!(
        shown(&h),
        ["Three", "Two", "Background"],
        "One stays hidden as it was"
    );
}

#[test]
fn dragging_down_the_eyes_hides_several_layers_in_one_step() {
    let (mut h, _) = picture();
    let before = steps(&h);
    let (a, b) = (
        rect(&h, "Hide Three").center(),
        rect(&h, "Hide One").center(),
    );
    hold_drag(&mut h, a, b, PointerButton::Primary, Modifiers::NONE);
    let_go(&mut h, b, PointerButton::Primary);
    assert_eq!(shown(&h), ["Background"]);
    assert_eq!(steps(&h), before + 1);
    run_command(&mut h, Command::Undo);
    assert_eq!(shown(&h).len(), 4);
}

#[test]
fn double_clicks_rename_style_or_ask_by_where_they_land() {
    let (mut h, [_, two, _]) = picture();
    let name = rect(&h, "Two").center();
    double_click(&mut h, name);
    let renaming = h.state().layer_panel.renaming.clone();
    assert_eq!(renaming.map(|r| r.0), Some(two));
    // Tab commits and goes on to the layer below.
    h.key_press(Key::Tab);
    settle(&mut h);
    let next = h.state().layer_panel.renaming.clone();
    assert_eq!(next.map(|r| r.1), Some("One".to_owned()));
    h.key_press(Key::Escape);
    settle(&mut h);
    let at = blank(&h, "Two");
    double_click(&mut h, at);
    assert!(matches!(h.state().dialog, Some(Dialog::Style(_))));
    assert!(h.query_by_label("Advanced Blending").is_some());
    h.get_by_label("Cancel").click();
    settle(&mut h);
    let at = rect(&h, "Edit pixels of One").center();
    double_click(&mut h, at);
    assert!(matches!(h.state().dialog, Some(Dialog::Style(_))));
    h.get_by_label("Cancel").click();
    settle(&mut h);
    let at = blank(&h, "Background");
    double_click(&mut h, at);
    assert!(matches!(&h.state().dialog, Some(Dialog::NewLayer(d)) if d.from_background));
}

#[test]
fn a_text_thumbnail_selects_all_its_text() {
    let (mut h, _) = picture();
    common::text_layer(&mut h, (50.0, 380.0), "Hello");
    common::choose(&mut h, photogon::tools::Tool::Move);
    settle(&mut h);
    let id = h.state().tab().unwrap().doc.active.unwrap();
    let at = rect(&h, "Thumbnail of Hello").center();
    double_click(&mut h, at);
    let session = h.state().tools.text.as_ref().unwrap();
    assert_eq!((session.layer, session.selection()), (id, 0..5));
    assert_eq!(h.state().tools.current, photogon::tools::Tool::Text);
}

#[test]
fn an_adjustment_thumbnail_opens_properties() {
    let (mut h, _) = picture();
    h.state_mut().new_adjustment_layer(Command::Levels);
    settle(&mut h);
    let layout = &mut h.state_mut().settings.layout;
    layout.hide(PanelId::Properties);
    settle(&mut h);
    let at = rect(&h, "Thumbnail of Levels 1").center();
    double_click(&mut h, at);
    assert!(h.state().panel_visible(PanelId::Properties));
}

#[test]
fn mask_thumbnails_answer_to_shift_alt_and_ctrl() {
    let (mut h, [_, two, _]) = picture();
    let tab = h.state_mut().tab_mut().unwrap();
    tab.doc.active = Some(two);
    add_mask(&mut tab.doc, two, MaskStart::RevealAll);
    let left = IRect::new(0, 0, 300, 420);
    let hole = vec![0; left.area()];
    let layer = tab.doc.layer_mut(two).unwrap();
    layer.mask.as_mut().unwrap().write_rect(left, &hole);
    settle(&mut h);
    let at = rect(&h, "Edit mask of Two").center();
    let layer = |h: &App| h.state().tab().unwrap().doc.layer(two).unwrap().clone();
    click_with(&mut h, at, Modifiers::SHIFT);
    assert!(layer(&h).props.mask_disabled);
    click_with(&mut h, at, Modifiers::SHIFT);
    assert!(!layer(&h).props.mask_disabled);

    let aids = |h: &App| h.state().tab().unwrap().proof.aids;
    click_with(&mut h, at, ALT);
    assert_eq!(aids(&h).mask_alone, Some(two));
    click_with(&mut h, at, ALT);
    assert_eq!(aids(&h).mask_alone, None);
    click_with(&mut h, at, ALT);
    let other = blank(&h, "One");
    click_with(&mut h, other, Modifiers::NONE);
    assert_eq!(aids(&h).mask_alone, None, "another layer ends the view");

    click_with(&mut h, at, Modifiers::COMMAND);
    let selection = |h: &App, x, y| {
        let doc = &h.state().tab().unwrap().doc;
        doc.selection.as_ref().map_or(255, |s| s.get(x, y))
    };
    assert_eq!((selection(&h, 100, 50), selection(&h, 600, 50)), (0, 255));
    click_with(&mut h, at, Modifiers::COMMAND | ALT);
    let left = &h.state().tab().unwrap().doc.selection;
    assert!(
        left.as_ref().is_none_or(|s| s.get(600, 50) == 0),
        "Alt takes it away again"
    );
}
