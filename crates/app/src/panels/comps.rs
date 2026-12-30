//! Layer comps: save how the layers are arranged and switch between them.

use egui::{TextEdit, Ui};

use crate::app::PhotogonApp;

/// What a comp remembers, in the order of the three tick boxes.
const PARTS: [(&str, &str); 3] = [
    ("Visibility", "Which layers are shown"),
    ("Position", "Where the layers sit"),
    (
        "Appearance",
        "Opacity, blend mode, fill, style and Blend If",
    ),
];

/// Keeps the layers as they are now under `name`.
pub fn add(app: &mut PhotogonApp, name: &str) {
    let parts = app.layer_panel.comps.skip.map(|s| !s);
    if let Some(tab) = app.tabs.get_mut(app.current) {
        let id = tab.edit("New Layer Comp", |doc| doc.add_comp(name, parts));
        app.layer_panel.comps.selected = Some(id);
    }
}

/// The name the next comp gets if none is typed.
pub fn next_name(app: &PhotogonApp) -> String {
    let next = app.tab().map_or(0, |t| t.doc.extras.next_comp) + 1;
    format!("Layer Comp {next}")
}

/// The chosen comp, if it is still there, and its place in the list.
pub fn chosen(app: &PhotogonApp) -> Option<(u32, usize)> {
    let id = app.layer_panel.comps.selected?;
    let comps = &app.tab()?.doc.extras.comps;
    comps.iter().position(|c| c.id == id).map(|at| (id, at))
}

/// Applies the comp `by` places further on, going round at the ends.
pub fn step(app: &mut PhotogonApp, by: isize) {
    let at = chosen(app).map(|c| c.1 as isize);
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let count = tab.doc.extras.comps.len() as isize;
    if count == 0 {
        return;
    }
    let next = at.map_or(0, |a| (a + by).rem_euclid(count)) as usize;
    let id = tab.doc.extras.comps[next].id;
    app.layer_panel.comps.selected = Some(id);
    tab.edit("Apply Layer Comp", |doc| doc.apply_comp(id));
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let panel = &mut app.layer_panel.comps;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        ui.weak("No document");
        return;
    };
    let comps: Vec<(u32, String, [bool; 3])> = tab
        .doc
        .extras
        .comps
        .iter()
        .map(|c| {
            (
                c.id,
                c.name.clone(),
                [c.visibility, c.position, c.appearance],
            )
        })
        .collect();
    if comps.is_empty() {
        ui.weak("No comps yet. Arrange the layers, then press New Comp.");
    }
    for (id, name, parts) in &comps {
        let tip = PARTS
            .iter()
            .zip(parts)
            .filter(|(_, on)| **on)
            .map(|((p, _), _)| *p)
            .collect::<Vec<_>>()
            .join(", ");
        let here = panel.selected == Some(*id);
        let row = ui.selectable_label(here, name).on_hover_text(format!(
            "Click to apply. Saved: {}",
            if tip.is_empty() { "nothing" } else { &tip }
        ));
        if row.clicked() {
            panel.selected = Some(*id);
            let id = *id;
            tab.edit("Apply Layer Comp", |doc| doc.apply_comp(id));
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        let edit = TextEdit::singleline(&mut panel.name).hint_text("Comp name");
        ui.add(edit.desired_width(110.0));
    });
    ui.horizontal(|ui| {
        for ((label, tip), skip) in PARTS.iter().zip(&mut panel.skip) {
            let mut on = !*skip;
            if ui.checkbox(&mut on, *label).on_hover_text(*tip).changed() {
                *skip = !on;
            }
        }
    });
    let parts = panel.skip.map(|s| !s);
    let valid = parts.iter().any(|&p| p);
    ui.horizontal_wrapped(|ui| {
        let add = egui::Button::new("New Comp");
        if ui.add_enabled(valid, add).clicked() {
            let typed = panel.name.trim();
            let name = if typed.is_empty() {
                format!("Layer Comp {}", tab.doc.extras.next_comp + 1)
            } else {
                typed.to_owned()
            };
            let id = tab.edit("New Layer Comp", |doc| doc.add_comp(&name, parts));
            panel.selected = Some(id);
            panel.name.clear();
        }
        let Some(id) = panel.selected.filter(|s| comps.iter().any(|c| c.0 == *s)) else {
            return;
        };
        if ui.button("Update Comp").clicked() {
            tab.edit("Update Layer Comp", |doc| doc.update_comp(id));
        }
        let rename = egui::Button::new("Rename Comp");
        if ui
            .add_enabled(!panel.name.trim().is_empty(), rename)
            .clicked()
        {
            let name = panel.name.trim().to_owned();
            tab.edit("Rename Layer Comp", |doc| doc.rename_comp(id, &name));
            panel.name.clear();
        }
        if ui.button("Delete Comp").clicked() {
            tab.edit("Delete Layer Comp", |doc| doc.remove_comp(id));
            panel.selected = None;
        }
    });
}
