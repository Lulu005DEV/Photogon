//! The licenses: Photogon's own, those of the libraries in it, and what it
//! owes to other projects.

use egui::{Id, RichText, ScrollArea, TextStyle, Ui};

use crate::dialogs::last_line;

const TEXTS: [(&str, &str); 3] = [
    ("Photogon", include_str!("../../../../../LICENSE")),
    ("Libraries", include_str!("../../../../../THIRD-PARTY.txt")),
    ("Thanks", include_str!("../../../../../NOTICE.md")),
];

/// Shows them. True once the reader goes back.
pub fn show(ui: &mut Ui) -> bool {
    ui.set_width(640.0);
    ui.heading("Licenses");
    ui.add_space(6.0);
    let shown = Id::unique("which licenses");
    let mut which: usize = ui.data(|d| d.get_temp(shown)).unwrap_or(0);
    ui.horizontal(|ui| {
        for (i, (name, _)) in TEXTS.iter().enumerate() {
            ui.selectable_value(&mut which, i, *name);
        }
    });
    ui.data_mut(|d| d.insert_temp(shown, which));
    ui.add_space(4.0);
    let (name, text) = TEXTS[which.min(TEXTS.len() - 1)];
    let lines: Vec<&str> = text.lines().collect();
    let height = ui.text_style_height(&TextStyle::Monospace);
    ScrollArea::both()
        .id_salt(("licenses", name))
        .max_height(380.0)
        .auto_shrink(false)
        .show_rows(ui, height, lines.len(), |ui, range| {
            for line in &lines[range] {
                let text = RichText::new(*line).monospace();
                ui.add(egui::Label::new(text).extend());
            }
        });
    last_line(ui, |ui| ui.button("Back").clicked())
}
