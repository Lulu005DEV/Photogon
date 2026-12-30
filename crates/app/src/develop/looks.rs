//! Presets and snapshots.

use std::path::Path;

use egui::{Align, Button, Layout, TextEdit, Ui};
use photogon_core::develop::presets::{self, PRESETS, over};

use super::rows::{part, title};
use super::session::Session;

/// A line to type a name in and a button beside it.
fn named(s: &mut Session, ui: &mut Ui, hint: &str, button: &str) -> Option<String> {
    let mut done = false;
    ui.horizontal(|ui| {
        let edit = TextEdit::singleline(&mut s.side.name)
            .hint_text(hint)
            .desired_width(ui.available_width() - 70.0);
        let response = ui.add(edit);
        done = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let named = !s.side.name.trim().is_empty();
        done |= ui.add_enabled(named, Button::new(button)).clicked();
    });
    let name = s.side.name.trim().to_owned();
    (done && !name.is_empty()).then(|| {
        s.side.name.clear();
        name
    })
}

pub(super) fn presets(s: &mut Session, dir: Option<&Path>, ui: &mut Ui) {
    title(ui, "Presets");
    if let Some(dir) = dir {
        let dir = dir.join("develop");
        if !std::mem::replace(&mut s.side.looks_read, true) {
            s.side.looks = presets::saved(&dir);
        }
        if let Some(name) = named(s, ui, "Name", "Save") {
            if let Err(e) = presets::save(&dir, &name, &s.photo().now) {
                s.side.note = format!("Could not save the preset: {e}");
            }
            s.side.looks = presets::saved(&dir);
        }
        let mut gone = None;
        let mut taken = None;
        if !s.side.looks.is_empty() {
            part(ui, "YOURS");
        }
        for (name, d) in &s.side.looks {
            ui.horizontal(|ui| {
                if ui
                    .small_button("×")
                    .on_hover_text("Delete the preset")
                    .clicked()
                {
                    gone = Some(name.clone());
                }
                if ui.selectable_label(false, name).clicked() {
                    taken = Some(d.clone());
                }
            });
        }
        if let Some(name) = gone {
            presets::remove(&dir, &name);
            s.side.looks = presets::saved(&dir);
        }
        if let Some(d) = taken {
            *s.now() = over(&d, &s.photo().now);
        }
    }
    ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
        let mut group = "";
        for p in &PRESETS {
            if p.group != group {
                group = p.group;
                part(ui, &group.to_uppercase());
            }
            if ui.selectable_label(false, p.name).clicked() {
                let photo = s.photo();
                *s.now() = p.apply(&photo.now, &photo.start);
            }
        }
    });
}

pub(super) fn snapshots(s: &mut Session, ui: &mut Ui) {
    title(ui, "Snapshots");
    if let Some(name) = named(s, ui, "Name", "Save") {
        let now = s.photo().now.clone();
        s.photo_mut().snapshots.push((name, now));
    }
    let (mut gone, mut taken) = (None, None);
    for (i, (name, d)) in s.photo().snapshots.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui
                .small_button("×")
                .on_hover_text("Delete the snapshot")
                .clicked()
            {
                gone = Some(i);
            }
            if ui.selectable_label(*d == s.photo().now, name).clicked() {
                taken = Some(d.clone());
            }
        });
    }
    if let Some(i) = gone {
        s.photo_mut().snapshots.remove(i);
    }
    if let Some(d) = taken {
        *s.now() = d;
    }
    if s.photo().snapshots.is_empty() {
        ui.weak("A snapshot keeps the settings as they are now, to come back to.");
    }
}

impl Session {
    pub(super) fn new_snapshot(&mut self) {
        let p = self.photo_mut();
        let name = format!("Snapshot {}", p.snapshots.len() + 1);
        let now = p.now.clone();
        p.snapshots.push((name, now));
    }
}
