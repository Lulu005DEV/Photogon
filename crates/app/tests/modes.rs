//! Colour modes in the interface: Image > Mode, mode-aware commands, painting
//! colours and the colour panel.

#![allow(clippy::unwrap_used)]

mod common;

use common::{choose, drag, pixel, run_command, settle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;
use photogon_core::mode::{ColorMode, ModeRequest, PaletteKind};

fn mode(h: &common::App) -> ColorMode {
    h.state().tab().unwrap().doc.info.mode.clone()
}

fn undo(h: &mut common::App) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(h);
}

#[test]
fn grayscale_converts_undoes_and_greys_out_itself() {
    let mut h = with_document(80, 60);
    h.state_mut().foreground = [255, 0, 0, 255];
    run_command(&mut h, Command::ModeGray);
    assert_eq!(mode(&h), ColorMode::Gray);
    assert!(!Command::ModeGray.enabled(h.state()));
    assert!(Command::ModeRgb.enabled(h.state()));
    h.step();
    h.get_by_label("Gray");
    let fg = h.state().foreground;
    assert!(
        fg[0] == fg[1] && fg[1] == fg[2],
        "painting color is gray: {fg:?}"
    );
    undo(&mut h);
    assert_eq!(mode(&h), ColorMode::Rgb);
}

#[test]
fn brushing_in_grayscale_leaves_gray_pixels() {
    let mut h = with_document(200, 200);
    h.state_mut().foreground = [255, 0, 0, 255];
    run_command(&mut h, Command::ModeGray);
    choose(&mut h, Tool::Brush);
    drag(&mut h, (40.0, 100.0), (160.0, 100.0));
    let p = pixel(&h, 100, 100);
    assert!(p[0] == p[1] && p[1] == p[2] && p[0] < 100, "{p:?}");
}

#[test]
fn colour_adjustments_are_unavailable_where_they_make_no_sense() {
    let mut h = with_document(60, 60);
    assert!(Command::HueSaturation.enabled(h.state()));
    run_command(&mut h, Command::ModeGray);
    for c in [
        Command::HueSaturation,
        Command::Vibrance,
        Command::ColorBalance,
    ] {
        assert!(!c.enabled(h.state()), "{c:?}");
    }
    assert!(Command::Levels.enabled(h.state()) && Command::GaussianBlur.enabled(h.state()));
    run_command(&mut h, Command::ModeRgb);
    h.state_mut().tab_mut().unwrap().edit("Index", |doc| {
        doc.convert_mode(&ModeRequest::Indexed {
            colors: 8,
            kind: PaletteKind::Uniform,
            dither: false,
        })
        .unwrap();
    });
    for c in [
        Command::Levels,
        Command::GaussianBlur,
        Command::HueSaturation,
    ] {
        assert!(!c.enabled(h.state()), "{c:?} in Indexed");
    }
    assert!(!Command::ModeIndexed.enabled(h.state()));
}

#[test]
fn indexed_bitmap_and_duotone_ask_for_options_first() {
    let mut h = with_document(60, 60);
    // Bitmap and Duotone are made from Grayscale.
    run_command(&mut h, Command::ModeGray);
    for command in [
        Command::ModeIndexed,
        Command::ModeBitmap,
        Command::ModeDuotone,
    ] {
        run_command(&mut h, command);
        h.step();
        assert!(
            matches!(h.state().dialog, Some(Dialog::Mode(_))),
            "{command:?}"
        );
        h.state_mut().dialog = None;
    }
}

#[test]
fn the_indexed_dialog_converts_flattens_and_undoes() {
    let mut h = with_document(60, 60);
    run_command(&mut h, Command::NewLayer);
    assert_eq!(h.state().tab().unwrap().doc.layer_count(), 2);
    let ctx = h.ctx.clone();
    h.state_mut().convert_mode(
        &ctx,
        ModeRequest::Indexed {
            colors: 16,
            kind: PaletteKind::Adaptive,
            dither: true,
        },
    );
    settle(&mut h);
    assert!(matches!(mode(&h), ColorMode::Indexed(_)));
    assert_eq!(h.state().tab().unwrap().doc.layer_count(), 1);
    assert!(
        h.state().status.contains("flattened"),
        "{}",
        h.state().status
    );
    undo(&mut h);
    assert_eq!(mode(&h), ColorMode::Rgb);
    assert_eq!(h.state().tab().unwrap().doc.layer_count(), 2);
}

#[test]
fn file_info_reports_the_mode() {
    let mut h = with_document(40, 40);
    run_command(&mut h, Command::ModeCmyk);
    let tab = h.state().tab().unwrap();
    let lines = photogon::commands::file_info_lines(&tab.doc, "x");
    assert!(lines.iter().any(|l| l.contains("CMYK Color")), "{lines:?}");
}
