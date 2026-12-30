//! Image > Duplicate: the whole picture again, in a tab of its own.

use egui::{Context, TextEdit};

use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub struct DuplicateImage {
    from: u64,
    was: String,
    pub name: String,
    /// The copy has one layer, with everything visible merged into it.
    pub merged: bool,
    /// Whether there is anything to merge.
    many: bool,
}

/// A tab's name without the ending of its file.
pub fn stem(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, end)) if !stem.is_empty() && end.len() <= 8 && !end.contains(' ') => stem,
        _ => name,
    }
}

impl DuplicateImage {
    pub fn new(app: &PhotogonApp) -> Option<Self> {
        let tab = app.tab()?;
        Some(Self {
            from: tab.id,
            was: tab.name.clone(),
            name: format!("{} copy", stem(&tab.name)),
            merged: false,
            many: tab.doc.layers().count() > 1,
        })
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut DuplicateImage) -> Outcome {
    let choice = frame(ctx, "Duplicate Image", "OK", |ui| {
        ui.weak(format!("Duplicate “{}”", d.was));
        ui.horizontal(|ui| {
            let label = ui.label("As");
            let edit = TextEdit::singleline(&mut d.name).desired_width(240.0);
            ui.add(edit).labelled_by(label.id);
        });
        let merge = egui::Checkbox::new(&mut d.merged, "Duplicate Merged Layers Only");
        ui.add_enabled(d.many, merge)
            .on_hover_text("The copy gets one layer with everything visible in it");
    });
    match choice {
        Some(true) => {
            create(app, d);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn create(app: &mut PhotogonApp, d: &DuplicateImage) {
    let Some(tab) = app.tabs.iter().find(|t| t.id == d.from) else {
        return;
    };
    let mut doc = tab.doc.clone();
    if d.merged {
        doc.merge_visible();
    }
    app.new_untitled(doc);
    if let Some(tab) = app.tab_mut() {
        tab.mark_unsaved();
        if !d.name.trim().is_empty() {
            tab.name = d.name.trim().to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::stem;

    #[test]
    fn file_endings_are_left_off_and_other_dots_are_kept() {
        assert_eq!(stem("beach.png"), "beach");
        assert_eq!(stem("Untitled 1"), "Untitled 1");
        assert_eq!(stem("v1.2 final draft"), "v1.2 final draft");
        assert_eq!(stem(".hidden"), ".hidden");
    }
}
