//! 0.3 Phase 20: getting a picture ready for a printer.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, run_command, settle, temp_path, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::IRect;
use photogon_core::cms::Shows;
use photogon_core::mode::{ColorMode, ModeRequest};

/// Cyan on the left and yellow on the right.
fn inks() -> App {
    let mut h = with_document(200, 120);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("Inks", |doc| {
        doc.convert_mode(&ModeRequest::Cmyk).unwrap();
        for (x, ink) in [
            (0, [0.0, 1.0, 1.0, 1.0, 1.0]),
            (100, [1.0, 1.0, 0.0, 1.0, 1.0]),
        ] {
            let half = IRect::new(x, 0, 100, 120);
            let layer = doc.active_layer_mut().unwrap();
            layer.write_whole(half, &vec![ink; half.area()]);
        }
    });
    settle(&mut h);
    h
}

#[test]
fn a_pdf_for_a_printer_is_one_choice_away() {
    let mut h = inks();
    let path = temp_path("press.pdf");
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    run_command(&mut h, Command::SaveCopy);
    settle(&mut h);
    h.get_by_label("Save PDF");
    h.get_by_label("Standard").click();
    settle(&mut h);
    h.get_by_label("PDF/X-4").click();
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    let bytes = std::fs::read(&path).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("/GTS_PDFX") && text.contains("PDF/X-4"));
    assert!(text.contains("/DeviceCMYK"));
}

#[test]
fn trap_is_a_step_and_only_for_cmyk() {
    let mut h = inks();
    run_command(&mut h, Command::Trap);
    settle(&mut h);
    h.get_by_label("Width");
    h.get_by_label("OK").click();
    settle(&mut h);
    let layer = h.state().tab().unwrap().doc.active_layer().unwrap();
    let edge = layer.read_whole(IRect::new(98, 60, 4, 1));
    let both = edge.iter().filter(|p| p[0] < 0.1 && p[2] < 0.1).count();
    assert_eq!(both, 1, "yellow goes one pixel under the cyan: {edge:?}");
    assert_eq!(edge[0][2], 1.0, "and no further");
    let rgb = with_document(20, 20);
    let mode = &rgb.state().tab().unwrap().doc.info.mode;
    assert_eq!(*mode, ColorMode::Rgb);
    assert!(!Command::Trap.enabled(rgb.state()));
}

#[test]
fn proof_setup_changes_what_the_screen_shows_and_nothing_else() {
    let mut h = inks();
    let before = h.state().tab().unwrap().doc.clone();
    for (command, shows) in [
        (Command::ProofYellow, Shows::Plate(2)),
        (Command::ProofPress, Shows::Everything),
    ] {
        run_command(&mut h, command);
        settle(&mut h);
        let tab = h.state().tab().unwrap();
        assert!(tab.proof.proof_colours, "{command:?}");
        assert_eq!(tab.proof.proof.shows, shows, "{command:?}");
    }
    run_command(&mut h, Command::ProofSetup);
    settle(&mut h);
    h.get_by_label("Customize Proof Condition");
    h.get_by_label("Cancel").click();
    settle(&mut h);
    let after = &h.state().tab().unwrap().doc;
    let all = before.canvas();
    assert_eq!(
        photogon_core::composite::render_whole(&before, all),
        photogon_core::composite::render_whole(after, all)
    );
}

#[test]
fn looking_at_one_channel_ends_when_the_mode_changes() {
    let mut h = inks();
    run_command(&mut h, Command::ShowChannel4);
    settle(&mut h);
    let plate = |h: &App| h.state().tab().unwrap().proof.plate;
    assert!(plate(&h).is_some(), "the black alone");
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("Mode", |doc| doc.convert_mode(&ModeRequest::Rgb).unwrap());
    assert_eq!(plate(&h), None);
    run_command(&mut h, Command::ShowChannel1);
    assert!(plate(&h).is_some());
    run_command(&mut h, Command::Undo);
    settle(&mut h);
    assert_eq!(plate(&h), None);
    let mode = &h.state().tab().unwrap().doc.info.mode;
    assert_eq!(*mode, ColorMode::Cmyk);
}
