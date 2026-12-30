//! The adjustments added in 0.2, through their dialogs.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, pixel, run_command, settle, temp_path};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon_core::Document;

fn coloured(rgb: [u8; 3]) -> App {
    let mut h = common::harness();
    let doc = Document::new(100, 100, Some([rgb[0], rgb[1], rgb[2], 255]));
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

fn press(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

fn set(h: &mut App, label: &str, value: f64) {
    h.get_by_role_and_label(egui::Role::Slider, label)
        .set_value_accesskit(value);
    settle(h);
}

fn in_dialog(h: &App) -> bool {
    matches!(h.state().dialog, Some(Dialog::Effect(_)))
}

#[test]
fn photo_filter_previews_commits_and_undoes_in_one_step() {
    let mut h = coloured([128, 128, 128]);
    run_command(&mut h, Command::PhotoFilter);
    assert!(in_dialog(&h));
    set(&mut h, "Density", 100.0);
    let warm = pixel(&h, 50, 50);
    assert!(warm[0] > warm[2], "an orange filter warms gray: {warm:?}");
    press(&mut h, "OK");
    assert_eq!(pixel(&h, 50, 50), warm);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 50, 50), [128, 128, 128, 255]);
}

#[test]
fn monochrome_channel_mixer_makes_colour_grey() {
    let mut h = coloured([200, 60, 60]);
    run_command(&mut h, Command::ChannelMixer);
    press(&mut h, "Monochrome");
    press(&mut h, "OK");
    let p = pixel(&h, 50, 50);
    assert!(p[0] == p[1] && p[1] == p[2], "{p:?}");
    assert_ne!(p[0], 200);
}

#[test]
fn replace_color_shifts_the_hue_of_the_chosen_colour() {
    let mut h = coloured([200, 50, 50]);
    h.state_mut().foreground = [200, 50, 50, 255];
    run_command(&mut h, Command::ReplaceColor);
    h.get_by_role_and_label(egui::Role::Slider, "Fuzziness");
    set(&mut h, "Hue", 120.0);
    press(&mut h, "OK");
    let p = pixel(&h, 50, 50);
    assert!(p[1] > p[0], "red turned green: {p:?}");
}

#[test]
fn selective_color_has_nine_colours_and_four_inks() {
    let mut h = coloured([200, 50, 50]);
    run_command(&mut h, Command::SelectiveColor);
    for name in [
        "Reds", "Yellows", "Greens", "Cyans", "Blues", "Magentas", "Whites", "Neutrals", "Blacks",
    ] {
        h.get_by_role_and_label(egui::Role::RadioButton, &format!("Colors: {name}"));
    }
    for ink in ["Cyan", "Magenta", "Yellow", "Black"] {
        h.get_by_role_and_label(egui::Role::Slider, ink);
    }
    set(&mut h, "Cyan", 100.0);
    let p = pixel(&h, 50, 50);
    assert!(p[0] < 200, "cyan ink removes red from a red: {p:?}");
    press(&mut h, "Cancel");
    assert_eq!(pixel(&h, 50, 50), [200, 50, 50, 255]);
}

const INVERTING_CUBE: &str =
    "LUT_3D_SIZE 2\n1 1 1\n0 1 1\n1 0 1\n0 0 1\n1 1 0\n0 1 0\n1 0 0\n0 0 0\n";

#[test]
fn colour_lookup_loads_a_cube_file_and_refuses_a_bad_one() {
    let mut h = coloured([200, 50, 50]);
    let good = temp_path("invert.cube");
    std::fs::write(&good, INVERTING_CUBE).unwrap();
    h.state_mut().picker = Box::new(FixedPicker(good));
    run_command(&mut h, Command::ColorLookup);
    assert_eq!(pixel(&h, 50, 50), [200, 50, 50, 255], "no table yet");
    press(&mut h, "Load .cube or .3dl…");
    h.get_by_label("Table: invert.cube");
    let p = pixel(&h, 50, 50);
    assert!(p[0] < 80 && p[1] > 190, "the table inverts: {p:?}");
    press(&mut h, "OK");
    assert_eq!(pixel(&h, 50, 50), p);

    let mut h = coloured([200, 50, 50]);
    let bad = temp_path("broken.cube");
    std::fs::write(&bad, "this is not a color table").unwrap();
    h.state_mut().picker = Box::new(FixedPicker(bad));
    run_command(&mut h, Command::ColorLookup);
    press(&mut h, "Load .cube or .3dl…");
    h.get_by_label_contains("Could not use that file");
    assert_eq!(pixel(&h, 50, 50), [200, 50, 50, 255]);
}

#[test]
fn hue_saturation_edits_one_colour_range_at_a_time() {
    let mut h = coloured([220, 40, 40]);
    run_command(&mut h, Command::HueSaturation);
    press(&mut h, "Edit: Blues");
    set(&mut h, "Hue", 90.0);
    assert_eq!(
        pixel(&h, 50, 50),
        [220, 40, 40, 255],
        "a blue edit leaves red"
    );
    press(&mut h, "Edit: Reds");
    set(&mut h, "Hue", 120.0);
    let p = pixel(&h, 50, 50);
    assert!(p[1] > p[0], "the red range moved to green: {p:?}");
    press(&mut h, "OK");
}

#[test]
fn black_and_white_has_six_sliders_and_a_tint() {
    let mut h = coloured([200, 120, 60]);
    run_command(&mut h, Command::BlackWhite);
    for name in ["Reds", "Yellows", "Greens", "Cyans", "Blues", "Magentas"] {
        h.get_by_role_and_label(egui::Role::Slider, name);
    }
    let grey = pixel(&h, 50, 50);
    assert!(grey[0] == grey[1] && grey[1] == grey[2], "{grey:?}");
    press(&mut h, "Tint");
    let tinted = pixel(&h, 50, 50);
    assert!(tinted[0] > tinted[2], "sepia tint: {tinted:?}");
    press(&mut h, "OK");
}

#[test]
fn levels_auto_stretches_and_presets_and_eyedroppers_are_offered() {
    let mut h = coloured([60, 60, 60]);
    h.state_mut().foreground = [200, 200, 200, 255];
    common::choose(&mut h, photogon::tools::Tool::RectSelect);
    common::drag(&mut h, (50.0, 0.0), (100.0, 100.0));
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    run_command(&mut h, Command::Levels);
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::ComboBox, "Preset");
    for name in ["black", "gray", "white"] {
        h.get_by_label_contains(&format!("Set {name} point"));
    }
    press(&mut h, "Auto");
    assert!(pixel(&h, 10, 50)[0] < 10, "{:?}", pixel(&h, 10, 50));
    assert!(pixel(&h, 90, 50)[0] > 245, "{:?}", pixel(&h, 90, 50));
    press(&mut h, "Cancel");
    assert_eq!(pixel(&h, 10, 50), [60, 60, 60, 255]);
}

#[test]
fn the_automatic_commands_apply_at_once_as_one_undo_step() {
    for command in [Command::AutoTone, Command::AutoContrast, Command::Equalize] {
        let mut h = coloured([60, 60, 60]);
        h.state_mut().foreground = [200, 200, 200, 255];
        common::choose(&mut h, photogon::tools::Tool::RectSelect);
        common::drag(&mut h, (50.0, 0.0), (100.0, 100.0));
        run_command(&mut h, Command::FillForeground);
        run_command(&mut h, Command::Deselect);
        run_command(&mut h, command);
        assert!(h.state().dialog.is_none(), "{}", command.label());
        assert_ne!(pixel(&h, 10, 50), [60, 60, 60, 255], "{}", command.label());
        run_command(&mut h, Command::Undo);
        assert_eq!(pixel(&h, 10, 50), [60, 60, 60, 255], "{}", command.label());
    }
}

#[test]
fn the_black_eyedropper_sets_the_black_point_from_a_click_on_the_picture() {
    let mut h = coloured([90, 90, 90]);
    run_command(&mut h, Command::Levels);
    settle(&mut h);
    assert_eq!(pixel(&h, 50, 50), [90, 90, 90, 255]);
    h.get_by_label_contains("Set black point").click();
    settle(&mut h);
    let at = common::screen(&h, 90.0, 90.0);
    common::mouse::click_at(&mut h, at, egui::PointerButton::Primary);
    settle(&mut h);
    assert_eq!(
        pixel(&h, 50, 50),
        [0, 0, 0, 255],
        "90 became the black point"
    );
    press(&mut h, "OK");
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 50, 50), [90, 90, 90, 255]);
}
