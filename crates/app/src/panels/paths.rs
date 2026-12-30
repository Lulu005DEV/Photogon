//! The Paths panel: saved paths, the Work Path, and the outline or vector
//! mask of the active layer, each with a small picture; and a row of buttons.

use egui::{Sense, Ui, vec2};

use super::dock::to_the_right;
use super::path_rows::row;
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::dialogs::{Dialog, PathDialog};
use crate::icons::{self, Icon, paths};
use crate::tools::path_actions as actions;
use crate::tools::path_place::Place;

/// Which row was clicked.
enum Picked {
    Saved(usize),
    Vector(photogon_core::LayerId),
    Shape,
    Nothing,
}

fn list(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tabs.get(app.current) else {
        return;
    };
    let canvas = (tab.doc.width.max(1) as f32, tab.doc.height.max(1) as f32);
    let pen = &app.tools.pen;
    let place = pen.place(tab);
    let here = |p: Place| p == place && !(pen.unchosen && matches!(p, Place::Saved(_)));
    let vector = tab.doc.active_layer().and_then(|l| {
        let path = l.vector_mask_path()?;
        Some((l.id, path))
    });
    let shape = crate::tools::path_place::active_shape(tab)
        .and_then(|id| Some((id, Place::Shape(id).read(&tab.doc)?)));
    let paths = tab.doc.paths.clone();
    let mut picked = None;
    let mut rename = None;
    let empty = paths.is_empty() && vector.is_none() && shape.is_none();
    if empty {
        ui.weak("No paths yet. Draw one with the Pen tool.");
    }
    for (i, path) in paths.iter().enumerate() {
        let response = row(ui, path, here(Place::Saved(i)), path.work, canvas);
        if response.double_clicked() {
            rename = Some(i);
        }
        if response.clicked() {
            picked = Some(Picked::Saved(i));
        }
    }
    if let Some((id, path)) = &vector
        && row(ui, path, here(Place::Vector(*id)), true, canvas).clicked()
    {
        picked = Some(Picked::Vector(*id));
    }
    if let Some((id, path)) = &shape
        && row(ui, path, here(Place::Shape(*id)), true, canvas).clicked()
    {
        picked = Some(Picked::Shape);
    }
    // The empty space below the list puts every path aside.
    let rest = vec2(ui.available_width(), 18.0);
    let (_, blank) = ui.allocate_exact_size(rest, Sense::click());
    if blank.clicked() && !empty {
        picked = Some(Picked::Nothing);
    }
    if let Some(index) = rename {
        let old = &paths[index];
        let name = if old.work {
            actions::next_name(app)
        } else {
            old.name.clone()
        };
        app.dialog = Some(Dialog::Path(PathDialog::Save { index, name }));
    }
    let (Some(picked), Some(tab)) = (picked, app.tabs.get_mut(app.current)) else {
        return;
    };
    let pen = &mut app.tools.pen;
    match picked {
        Picked::Saved(i) => pen.choose(tab, i),
        Picked::Nothing => pen.choose_none(tab),
        Picked::Vector(id) => {
            pen.finish();
            tab.vector_of = Some(id);
        }
        Picked::Shape => {
            pen.finish();
            tab.vector_of = None;
            pen.off_shape = None;
        }
    }
}

/// Opens the dialog of a button; Alt with the button does the same.
pub fn ask_selection(app: &mut PhotogonApp) {
    if let Some(path) = actions::current(app) {
        app.dialog = Some(Dialog::Path(PathDialog::Selection {
            path,
            feather: 0.0,
            anti_alias: true,
            op: photogon_core::select::SelectOp::Replace,
        }));
    }
}

pub fn ask_stroke(app: &mut PhotogonApp) {
    app.dialog = Some(Dialog::Path(PathDialog::Stroke {
        with: actions::StrokeWith::Brush,
        pressure: false,
    }));
}

pub fn ask_work_path(app: &mut PhotogonApp) {
    app.dialog = Some(Dialog::Path(PathDialog::Work { tolerance: 2.0 }));
}

/// The buttons at the foot of the panel.
pub fn footer(app: &mut PhotogonApp, ui: &mut Ui) {
    let path = actions::current(app);
    let any = path.is_some();
    let tab = app.tab();
    let selected = tab.is_some_and(|t| t.doc.selection.is_some());
    let chosen = tab.is_some_and(|t| app.tools.pen.current(t).is_some());
    let unmasked = tab
        .and_then(|t| t.doc.active_layer())
        .is_some_and(|l| l.props.vector_mask.is_none());
    let alt = ui.input(|i| i.modifiers.alt);
    let button = |ui: &mut Ui, on: bool, prims: &[icons::Prim], tip: &str| {
        ui.add_enabled_ui(on, |ui| {
            icons::prim_button(ui, prims, tip, false, 26.0).clicked()
        })
        .inner
    };
    ui.horizontal(|ui| {
        to_the_right(ui, 7, 26.0);
        if button(ui, any, paths::FILL, "Fill path with foreground color") {
            actions::fill(app);
        }
        if button(ui, any, paths::STROKE, "Stroke path with brush") {
            if alt {
                ask_stroke(app);
            } else {
                actions::stroke(app, actions::StrokeWith::Brush, false);
            }
        }
        if button(ui, any, paths::SELECT, "Load path as a selection") {
            if alt {
                ask_selection(app);
            } else if let Some(p) = &path {
                let op = photogon_core::select::SelectOp::Replace;
                actions::select(app, p, op, 0.0, true);
            }
        }
        if button(ui, selected, paths::WORK, "Make work path from selection") {
            if alt {
                ask_work_path(app);
            } else {
                actions::from_selection(app, 2.0);
            }
        }
        if button(ui, any && unmasked, Icon::Mask.prims(), "Add mask")
            && let Some(p) = &path
        {
            actions::mask(app, p);
        }
        if button(ui, true, Icon::Plus.prims(), "New path") {
            actions::add(app);
        }
        if button(ui, chosen, Icon::Trash.prims(), "Delete path") {
            actions::delete(app);
        }
    });
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    if app.tab().is_none() {
        return;
    }
    list(app, ui);
    ui.horizontal_wrapped(|ui| {
        let keep = Command::DefineCustomShape;
        if ui
            .add_enabled(keep.enabled(app), egui::Button::new("Save as custom shape"))
            .on_hover_text("Adds the outline to the Shapes panel")
            .clicked()
        {
            app.run(ui.ctx(), keep);
        }
    });
    egui::CollapsingHeader::new("Transform by numbers").show(ui, |ui| {
        super::path_numbers::show(app, ui);
    });
}
