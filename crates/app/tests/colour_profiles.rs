//! Assign, convert and soft proof from the interface.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::{pixel, run_command, settle, with_document};
use photogon::canvas::renderer::Renderer;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon_core::cms::{Intent, Profile, ProofSetup, ViewSettings};
use photogon_core::{Document, TileCoord};

fn icc_set(h: &common::App) -> bool {
    h.state().tab().unwrap().doc.info.icc.is_some()
}

#[test]
fn the_profile_commands_open_their_dialogs() {
    let mut h = with_document(60, 60);
    for command in [Command::AssignProfile, Command::ConvertProfile] {
        run_command(&mut h, command);
        h.step();
        assert!(
            matches!(h.state().dialog, Some(Dialog::Profile(_))),
            "{command:?}"
        );
        h.state_mut().dialog = None;
    }
    // Proof Setup has a window of its own.
    run_command(&mut h, Command::ProofSetup);
    h.step();
    assert!(matches!(h.state().dialog, Some(Dialog::Proof(_))));
}

#[test]
fn assign_and_convert_are_undoable_steps() {
    let mut h = with_document(60, 60);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("Paint", |doc| {
        let id = doc.active.unwrap();
        doc.layer_mut(id).unwrap().pixels.write_rect(
            photogon_core::IRect::new(0, 0, 60, 60),
            &vec![[1.0, 0.0, 0.0, 1.0]; 3600],
        );
    });
    let ctx = h.ctx.clone();
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("Assign Profile", |doc| {
            doc.assign_profile(Some(&Profile::display_p3())).unwrap();
        });
    assert!(icc_set(&h));
    assert_eq!(
        pixel(&h, 5, 5),
        [255, 0, 0, 255],
        "assign keeps the numbers"
    );
    let _ = ctx;
    h.state_mut().tab_mut().unwrap().undo();
    assert!(!icc_set(&h));
    // Convert runs as a background job, as one undo step.
    let ctx = h.ctx.clone();
    h.state_mut().edit_job(&ctx, "Convert to Profile", |doc| {
        doc.convert_profile(&Profile::display_p3(), Intent::RelativeColorimetric)
            .is_ok()
    });
    settle(&mut h);
    let p = pixel(&h, 5, 5);
    assert!(icc_set(&h) && p[0] < 245 && p[1] > 30, "{p:?}");
    h.state_mut().tab_mut().unwrap().undo();
    assert_eq!(pixel(&h, 5, 5), [255, 0, 0, 255]);
    assert!(!icc_set(&h));
}

#[test]
fn proof_toggles_are_per_window_and_in_the_view_menu_state() {
    let mut h = with_document(40, 40);
    let tab = h.state().tab().unwrap();
    assert!(!tab.proof.proof_colours && !tab.proof.gamut_warning);
    run_command(&mut h, Command::ProofColours);
    run_command(&mut h, Command::GamutWarning);
    let tab = h.state().tab().unwrap();
    assert!(tab.proof.proof_colours && tab.proof.gamut_warning);
    assert!(h.state().status.contains("Gamut warning on"));
    run_command(&mut h, Command::ProofColours);
    assert!(!h.state().tab().unwrap().proof.proof_colours);
    // They are view settings, so they are not an undo step.
    assert!(!h.state().tab().unwrap().history.can_undo());
}

fn render_one(view: ViewSettings, doc: Document) -> [u8; 4] {
    let ctx = egui::Context::default();
    let mut renderer = Renderer::new(&ctx);
    let first = TileCoord::of(0, 0);
    assert!(renderer.submit(1, doc, vec![(first, first.rect())], view, 0, false));
    for _ in 0..1000 {
        if let Some(done) = renderer.finished().pop() {
            assert!(done.warning.is_none(), "{:?}", done.warning);
            return done.tiles[0].image.as_raw()[..4].try_into().unwrap();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("nothing was rendered");
}

#[test]
fn the_tile_renderer_applies_profile_and_proof() {
    let press = Profile::press_cmyk().unwrap();
    let proof = ProofSetup::new(press, Intent::RelativeColorimetric);
    let plain = ViewSettings::new(proof.clone());
    let green = || Document::new(8, 8, Some([0, 255, 0, 255]));
    assert_eq!(render_one(plain.clone(), green()), [0, 255, 0, 255]);
    let mut gamut = plain.clone();
    gamut.gamut_warning = true;
    assert_eq!(render_one(gamut, green()), [128, 128, 128, 255]);
    let mut proofed = plain.clone();
    proofed.proof_colours = true;
    let shown = render_one(proofed, green());
    assert!(
        shown[1] < 235 && shown[0] > 20,
        "printed green is duller: {shown:?}"
    );
    let mut p3 = green();
    p3.assign_profile(Some(&Profile::display_p3())).unwrap();
    let shown = render_one(plain, p3);
    assert!(
        shown[0] < 5 && shown[1] > 250,
        "P3 green is clipped on sRGB: {shown:?}"
    );
}
