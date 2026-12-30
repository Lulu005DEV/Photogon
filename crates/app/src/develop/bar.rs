//! The tools at the right edge, and what stands below the picture.

use egui::{Align, Button, Layout, RichText, Ui};

use super::Answer;
use super::session::{Compare, Goal, Kit, Session};
use crate::icons::{self, Icon};
use crate::theme;

/// The tools with their icons, names and keys.
pub(super) const KITS: [(Kit, Icon, &str); 9] = [
    (Kit::Edit, Icon::Adjust, "Edit (E)"),
    (Kit::Crop, Icon::Crop, "Crop (C)"),
    (Kit::Heal, Icon::SpotHeal, "Heal (B)"),
    (Kit::RedEye, Icon::RedEye, "Red Eye (Shift+E)"),
    (Kit::Mask, Icon::Mask, "Masking (M)"),
    (Kit::Presets, Icon::Effects, "Presets (Shift+P)"),
    (Kit::Snapshots, Icon::Image, "Snapshots (Shift+S)"),
    (Kit::Zoom, Icon::Zoom, "Zoom (Z)"),
    (Kit::Hand, Icon::Hand, "Hand (H)"),
];

impl Session {
    /// The filter cannot make a layer larger or smaller, and has no file to
    /// keep snapshots in.
    pub(super) fn has(&self, kit: Kit) -> bool {
        self.is_raw() || !matches!(kit, Kit::Crop | Kit::Snapshots)
    }

    pub fn take_kit(&mut self, kit: Kit) {
        if !self.has(kit) {
            return;
        }
        self.photo_mut().settle();
        let crop = |k| k == Kit::Crop;
        if crop(self.kit) != crop(kit) {
            self.fitted = true;
            let now = self.photo().now.crop;
            self.crop.wish = now;
        }
        self.kit = kit;
        (self.pick, self.line, self.dragging) = (None, None, None);
        self.mask.adding = None;
        self.pressed = false;
    }
}

pub(super) fn tools(s: &mut Session, ui: &mut Ui) {
    ui.add_space(6.0);
    ui.vertical_centered(|ui| {
        for (kit, icon, name) in KITS {
            if kit == Kit::Zoom {
                ui.separator();
            }
            if s.has(kit) && icons::button(ui, icon, name, s.kit == kit, 32.0).clicked() {
                s.take_kit(kit);
            }
        }
    });
}

pub(super) fn bottom(s: &mut Session, ui: &mut Ui) -> Option<Answer> {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let answer = buttons(s, ui);
        ui.separator();
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| view(s, ui));
        answer
    })
    .inner
}

fn buttons(s: &Session, ui: &mut Ui) -> Option<Answer> {
    let mut out = None;
    let strong = |t: &str| Button::new(RichText::new(t).color(theme::accent()));
    if s.goal != Goal::Raw {
        let ready = s.photo().ready().is_some();
        if ui.add_enabled(ready, strong("OK")).clicked() {
            out = Some(Answer::Apply);
        }
        if ui.button("Cancel").clicked() {
            out = Some(Answer::Cancel);
        }
        return out;
    }
    let count = s.taken().len();
    let open = if count > 1 {
        format!("Open {count}")
    } else {
        "Open".into()
    };
    if ui.add(strong(&open)).clicked() {
        out = Some(Answer::Open { masks: false });
    }
    let masked = s.taken().iter().any(|i| !s.photos[*i].now.masks.is_empty());
    let tip = "Opens the picture with each mask as an alpha channel";
    if ui
        .add_enabled(masked, Button::new("Open with Masks"))
        .on_hover_text(tip)
        .on_disabled_hover_text(tip)
        .clicked()
    {
        out = Some(Answer::Open { masks: true });
    }
    if ui
        .button("Done")
        .on_hover_text("Keeps the settings beside the file (.xmp) without opening it")
        .clicked()
    {
        out = Some(Answer::Done);
    }
    if ui.button("Cancel").clicked() {
        out = Some(Answer::Cancel);
    }
    out
}

impl Session {
    /// The pictures the buttons work on.
    pub fn taken(&self) -> Vec<usize> {
        let chosen: Vec<usize> = (0..self.photos.len())
            .filter(|i| self.photos[*i].chosen)
            .collect();
        if chosen.is_empty() {
            vec![self.at]
        } else {
            chosen
        }
    }
}

fn view(s: &mut Session, ui: &mut Ui) {
    let name = if s.is_raw() {
        "Camera Raw"
    } else {
        "Camera Raw Filter"
    };
    ui.colored_label(theme::accent(), name);
    if s.is_raw() {
        ui.add(egui::Label::new(&s.photo().name).truncate());
    }
    ui.separator();
    if ui
        .button("Fit")
        .on_hover_text(crate::settings::keys("Ctrl+0"))
        .clicked()
    {
        s.fit();
    }
    if ui
        .button("100%")
        .on_hover_text(crate::settings::keys("Ctrl+Alt+0"))
        .clicked()
    {
        s.zoom_to(1.0);
    }
    ui.label(format!("{:.0}%", s.view.zoom * 100.0));
    ui.separator();
    let name = Compare::ALL.iter().find(|c| c.0 == s.compare);
    egui::ComboBox::from_id_salt("camera-raw-compare")
        .selected_text(name.map_or("", |c| c.1))
        .width(170.0)
        .show_ui(ui, |ui| {
            for (c, name) in Compare::ALL {
                if ui.selectable_value(&mut s.compare, c, name).clicked() {
                    s.fitted = true;
                    s.laid_out = (0.0, 0.0);
                }
            }
        })
        .response
        .on_hover_text("Q goes to the next one");
    ui.toggle_value(&mut s.before, "Before").on_hover_text("P");
    let (undo, redo) = s.photo().can();
    if ui.add_enabled(undo, Button::new("Undo")).clicked() {
        s.photo_mut().undo();
    }
    if ui.add_enabled(redo, Button::new("Redo")).clicked() {
        s.photo_mut().redo();
    }
    if s.photos.len() > 1 {
        ui.toggle_value(&mut s.strip, "Filmstrip")
            .on_hover_text("/");
    }
    if s.running {
        crate::widgets::busy(ui);
    }
}

impl Session {
    pub(super) fn zoom_to(&mut self, zoom: f32) {
        let middle = self.view.area.center();
        self.view.zoom_at(middle, zoom);
        self.fitted = false;
    }

    pub(super) fn swap_crop(&mut self) {
        self.crop.upright = !self.crop.upright;
        self.shape_crop();
    }
}
