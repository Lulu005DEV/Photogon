//! The View menu.

use egui::Ui;

use super::{gutter, item, items, toggle};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::workspace::screen::ScreenMode;

const PROOF_NOTE: &str = "Shows the colors as the proof device would print them, with the screen assumed to be sRGB. The math is tested; it has not been judged on a calibrated monitor.";
const GAMUT_NOTE: &str = "Marks colors the proof device cannot print in gray. The math is tested; it has not been judged on a calibrated monitor.";
const SMART_NOTE: &str = "Basic: while you move layers, edges and middles line up with other layers and the picture, with pink lines to show it. There is no spacing readout.";

/// A switch in the menu, marked while it is on.
fn switch(app: &mut PhotogonApp, ui: &mut Ui, command: Command, hint: &str) {
    let on = crate::commands::is_on(command, &app.settings.guides).unwrap_or(false);
    toggle(app, ui, command, on, hint);
}

pub fn view_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    gutter(ui);
    items(
        app,
        ui,
        &[
            C::ZoomIn,
            C::ZoomOut,
            C::ZoomFit,
            C::ZoomLayers,
            C::ZoomActual,
            C::ZoomDouble,
            C::PrintSize,
        ],
    );
    let flipped = app.tab().is_some_and(|t| t.view.flip);
    toggle(app, ui, C::ViewFlip, flipped, FLIP_NOTE);
    let tiled = app.tab().is_some_and(|t| t.view.tiled);
    toggle(app, ui, C::PatternPreview, tiled, TILED_NOTE);
    item(app, ui, C::ViewResetRotation);
    channels(app, ui);
    ui.separator();
    let (proof, gamut) = app.tab().map_or((false, false), |t| {
        (t.proof.proof_colours, t.proof.gamut_warning)
    });
    proofs(app, ui);
    toggle(app, ui, C::ProofColours, proof, PROOF_NOTE);
    toggle(app, ui, C::GamutWarning, gamut, GAMUT_NOTE);
    ui.separator();
    switch(app, ui, C::ViewExtras, EXTRAS_NOTE);
    ui.menu_button("Show", |ui| {
        gutter(ui);
        for c in [
            C::ShowLayerEdges,
            C::ShowSelectionEdges,
            C::ShowTargetPath,
            C::ViewGrid,
            C::ViewGuides,
            C::ShowNotes,
            C::ShowSlices,
            C::ShowPixelGrid,
        ] {
            switch(app, ui, c, "");
        }
        switch(app, ui, C::SmartGuides, SMART_NOTE);
    });
    switch(
        app,
        ui,
        C::ViewRulers,
        "Rulers along the top and left. Right-click one to change its unit.",
    );
    ui.separator();
    switch(
        app,
        ui,
        C::SnapOn,
        "Pulls tools onto guides, the grid and the rest.",
    );
    ui.menu_button("Snap To", |ui| {
        gutter(ui);
        for c in [
            C::SnapGuides,
            C::SnapGrid,
            C::SnapLayers,
            C::SnapSlices,
            C::SnapBounds,
        ] {
            switch(app, ui, c, "");
        }
    });
    ui.separator();
    switch(app, ui, C::LockGuides, "");
    items(
        app,
        ui,
        &[
            C::NewGuide,
            C::NewGuideLayout,
            C::GuidesFromShape,
            C::ClearGuides,
        ],
    );
    ui.separator();
    screen_items(app, ui);
}

const EXTRAS_NOTE: &str =
    "Hides selection edges, guides, the grid, paths and notes together, without removing them.";
const TILED_NOTE: &str =
    "Repeats the picture all round, to see how it does as a pattern. Edit the one in the middle.";
const FLIP_NOTE: &str = "Mirrors the picture on screen only.";

/// What Proof Colors imitates.
fn proofs(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    ui.menu_button("Proof Setup", |ui| {
        gutter(ui);
        item(app, ui, C::ProofSetup);
        let saved = app.settings.proofs.clone();
        for one in &saved {
            if ui.button(&one.name).clicked() {
                app.proof_with(one);
                ui.close();
            }
        }
        ui.separator();
        for (i, command) in [
            C::ProofPress,
            C::ProofCyan,
            C::ProofMagenta,
            C::ProofYellow,
            C::ProofBlack,
            C::ProofCmy,
            C::ProofScreen,
            C::ProofProtanopia,
            C::ProofDeuteranopia,
        ]
        .into_iter()
        .enumerate()
        {
            if i > 5 && i != 8 {
                ui.separator();
            }
            let on = app.tab().is_some_and(|t| {
                crate::color_settings::proof::ready(command)
                    .is_some_and(|s| crate::color_settings::proof::is_now(t, &s))
            });
            toggle(app, ui, command, on, "");
        }
    });
}

/// The channels of a Multichannel picture, and which one is shown alone.
fn sheets(doc: &photogon_core::Document) -> (Option<usize>, Vec<String>) {
    let layers = || doc.root().iter().filter_map(|id| doc.layer(*id));
    let shown: Vec<_> = layers().map(|l| l.props.visible).collect();
    let alone = shown.iter().filter(|v| **v).count() == 1;
    let at = shown.iter().position(|v| *v).filter(|_| alone);
    (at, layers().map(|l| l.props.name.clone()).collect())
}

/// The whole picture, or one of its colour channels.
fn channels(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    ui.menu_button("Channel", |ui| {
        gutter(ui);
        let (now, names) = app.tab().map_or((None, Vec::new()), |t| {
            if crate::panels::sheets::has(&t.doc) {
                return sheets(&t.doc);
            }
            let plates = photogon_core::mode::plates_for(&t.doc.info.mode);
            let now = t.proof.plate;
            let at = now.and_then(|p| plates.iter().position(|&q| q == p));
            let names = plates.iter().map(|p| p.label().to_owned()).collect();
            (at, names)
        });
        toggle(app, ui, C::ShowComposite, now.is_none(), "");
        let each = [
            C::ShowChannel1,
            C::ShowChannel2,
            C::ShowChannel3,
            C::ShowChannel4,
        ];
        for (i, command) in each.into_iter().enumerate() {
            if let Some(name) = names.get(i) {
                super::toggle_named(app, ui, command, name, now == Some(i));
            }
        }
    });
}

const COMPARE_NOTE: &str = "The picture as it was opened beside the picture as it is now. Editing waits while it is on. Escape or Done ends it.";

fn screen_items(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    ui.menu_button("Screen Mode", |ui| {
        gutter(ui);
        let now = app.workspace.screen.mode;
        for (mode, command) in [
            (ScreenMode::Standard, C::ScreenStandard),
            (ScreenMode::FullWithMenus, C::ScreenFullMenus),
            (ScreenMode::Full, C::ScreenFull),
        ] {
            toggle(app, ui, command, now == mode, "");
        }
        ui.weak("F cycles through them. Escape leaves full screen.");
    });
    let comparing = app.workspace.compare.is_some();
    toggle(app, ui, C::QuickCompare, comparing, COMPARE_NOTE);
    ui.menu_button("Interface Size", |ui| {
        items(app, ui, &[C::UiLarger, C::UiSmaller, C::UiReset]);
        ui.weak(format!("Now {}%", (app.settings.ui_scale * 100.0).round()));
    });
}
