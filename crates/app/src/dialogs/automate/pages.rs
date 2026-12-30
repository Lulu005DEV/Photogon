//! Contact Sheet and PDF Presentation.

use egui::{ComboBox, Context, DragValue, Grid, Ui};
use photogon_core::automate::{Sheet, contact_sheet};
use photogon_core::io::slides::{Change, Slides, presentation};

use crate::app::PhotogonApp;
use crate::dialogs::file_list::FileList;
use crate::dialogs::{Outcome, frame_sized};
use crate::panels::named;

/// A number with its name before it.
fn number(ui: &mut Ui, name: &str, value: DragValue<'_>) {
    let label = ui.label(name);
    ui.add(value).labelled_by(label.id);
}

#[derive(Default)]
pub struct SheetDialog {
    pub list: FileList,
    pub how: Sheet,
    centimetres: bool,
}

pub(in crate::dialogs) fn sheet(
    app: &mut PhotogonApp,
    ctx: &Context,
    d: &mut SheetDialog,
) -> Outcome {
    let choice = frame_sized(ctx, "Contact Sheet", "OK", 460.0, |ui| {
        d.list.show(app, ui, 120.0);
        ui.separator();
        paper(ui, &mut d.how, &mut d.centimetres);
        ui.separator();
        rooms(ui, &mut d.how);
        ui.separator();
        ui.horizontal(|ui| {
            let mut on = d.how.names.is_some();
            let mut size = d.how.names.unwrap_or(12.0);
            ui.checkbox(&mut on, "Use Filename as Caption");
            ui.add_enabled_ui(on, |ui| {
                let value = DragValue::new(&mut size).range(4.0..=72.0).suffix(" pt");
                number(ui, "Font Size", value);
            });
            d.how.names = on.then_some(size);
        });
        let pages = d.list.files.len().div_ceil(d.how.on_a_page());
        ui.weak(match pages {
            0 => "No pictures yet".to_owned(),
            1 => "1 page".to_owned(),
            n => format!("{n} pages, each a document of its own"),
        });
    });
    match choice {
        Some(true) if !d.list.has(1) => Outcome::Keep,
        Some(true) => {
            let (files, how) = (std::mem::take(&mut d.list.files), d.how);
            let fonts = app.fonts.shared();
            app.jobs.spawn(ctx, "Contact Sheet", move || {
                let pages = files.len().div_ceil(how.on_a_page());
                let made: Vec<_> = (0..pages)
                    .map(|p| contact_sheet(&files, &how, p, &fonts))
                    .collect();
                Box::new(move |app: &mut PhotogonApp| {
                    let mut notes = Vec::new();
                    for (n, (doc, more)) in made.into_iter().enumerate() {
                        notes.extend(more);
                        if let Some(doc) = doc {
                            app.new_named(doc, Some(format!("ContactSheet-{:03}", n + 1)));
                            if let Some(tab) = app.tab_mut() {
                                tab.mark_unsaved();
                            }
                        }
                    }
                    app.warn("Contact Sheet", notes);
                })
            });
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn paper(ui: &mut Ui, how: &mut Sheet, cm: &mut bool) {
    ui.strong("Document");
    ui.horizontal(|ui| {
        let by = if *cm { 2.54 } else { 1.0 };
        for (name, value) in [("Width", &mut how.width), ("Height", &mut how.height)] {
            let mut v = *value * by;
            let field = DragValue::new(&mut v).range(0.5..=300.0).speed(0.05);
            number(ui, name, field.max_decimals(2));
            *value = v / by;
        }
        let shown = if *cm { "Centimeters" } else { "Inches" };
        let combo = ComboBox::from_id_salt("sheet-unit")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(cm, false, "Inches");
                ui.selectable_value(cm, true, "Centimeters");
            });
        named::combo(combo.response, "Units");
        let field = DragValue::new(&mut how.dpi).range(30.0..=1200.0);
        number(ui, "Resolution", field.max_decimals(0).suffix(" ppi"));
    });
    ui.checkbox(&mut how.flat, "Flatten All Layers");
}

fn rooms(ui: &mut Ui, how: &mut Sheet) {
    ui.strong("Thumbnails");
    ui.horizontal(|ui| {
        ui.label("Place");
        ui.radio_value(&mut how.across, true, "Across First");
        ui.radio_value(&mut how.across, false, "Down First");
    });
    ui.horizontal(|ui| {
        number(
            ui,
            "Columns",
            DragValue::new(&mut how.columns).range(1..=100),
        );
        number(ui, "Rows", DragValue::new(&mut how.rows).range(1..=100));
    });
    ui.checkbox(&mut how.turn, "Rotate for Best Fit");
    ui.horizontal(|ui| {
        let mut auto = how.gap.is_none();
        let mut gap = how.gap.unwrap_or(0.1);
        ui.checkbox(&mut auto, "Use Auto-Spacing");
        ui.add_enabled_ui(!auto, |ui| {
            let field = DragValue::new(&mut gap).range(0.0..=5.0).speed(0.01);
            number(ui, "Spacing", field.max_decimals(2).suffix(" in"));
        });
        how.gap = (!auto).then_some(gap);
    });
}

#[derive(Default)]
pub struct SlidesDialog {
    pub list: FileList,
    pub how: Slides,
}

pub(in crate::dialogs) fn slides(
    app: &mut PhotogonApp,
    ctx: &Context,
    d: &mut SlidesDialog,
) -> Outcome {
    let choice = frame_sized(ctx, "PDF Presentation", "Save…", 460.0, |ui| {
        d.list.show(app, ui, 130.0);
        ui.separator();
        output(ui, &mut d.how);
        ui.separator();
        showing(ui, &mut d.how);
    });
    match choice {
        Some(true) if !d.list.has(1) => Outcome::Keep,
        Some(true) => {
            let kinds: [(&str, &[&str]); 1] = [("PDF", &["pdf"])];
            let Some(path) = app.picker.save(None, "Presentation.pdf", &kinds) else {
                return Outcome::Keep;
            };
            let path = path.with_extension("pdf");
            let (files, how) = (std::mem::take(&mut d.list.files), d.how);
            let fonts = app.fonts.clone();
            app.jobs.spawn(ctx, "PDF Presentation", move || {
                let done = presentation(&files, &how, &mut fonts.library())
                    .and_then(|(bytes, notes)| Ok((std::fs::write(&path, bytes)?, notes)));
                Box::new(move |app: &mut PhotogonApp| match done {
                    Ok(((), notes)) => {
                        app.status = format!("Saved {}", crate::files::file_name(&path));
                        app.warn("PDF Presentation", notes);
                    }
                    Err(e) => app.warn("The PDF could not be made", vec![e.to_string()]),
                })
            });
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn output(ui: &mut Ui, how: &mut Slides) {
    ui.strong("Output Options");
    ui.horizontal(|ui| {
        ui.label("Save as");
        ui.radio_value(&mut how.show, false, "Multi-Page Document");
        ui.radio_value(&mut how.show, true, "Presentation");
    });
    ui.horizontal(|ui| {
        let backs = [([255; 3], "White"), ([128; 3], "Gray"), ([0; 3], "Black")];
        let now = backs.iter().find(|b| b.0 == how.back).map_or("", |b| b.1);
        let combo = ComboBox::from_id_salt("slides-back")
            .selected_text(now)
            .show_ui(ui, |ui| {
                for (back, name) in backs {
                    ui.selectable_value(&mut how.back, back, name);
                }
            });
        named::combo(combo.response, "Background");
        ui.label("Background");
        let field = DragValue::new(&mut how.size).range(4.0..=72.0);
        number(ui, "Font Size", field.suffix(" pt"));
    });
    ui.label("Include");
    Grid::new("slides-include").show(ui, |ui| {
        ui.checkbox(&mut how.name, "Filename");
        ui.add_enabled_ui(how.name, |ui| {
            ui.checkbox(&mut how.ending, "Extension");
        });
        ui.checkbox(&mut how.title, "Title");
        ui.end_row();
        ui.checkbox(&mut how.author, "Author");
        ui.checkbox(&mut how.copyright, "Copyright");
        ui.end_row();
    });
}

fn showing(ui: &mut Ui, how: &mut Slides) {
    ui.strong("Presentation Options");
    ui.add_enabled_ui(how.show, |ui| {
        ui.horizontal(|ui| {
            let mut on = how.every.is_some();
            let mut seconds = how.every.unwrap_or(5.0);
            ui.checkbox(&mut on, "Advance Every");
            ui.add_enabled_ui(on, |ui| {
                let field = DragValue::new(&mut seconds).range(1.0..=600.0);
                let field = ui.add(field.max_decimals(0).suffix(" s"));
                field.on_hover_text("Seconds for each page");
            });
            how.every = on.then_some(seconds);
        });
        let now = Change::ALL.iter().find(|c| c.0 == how.change);
        let combo = ComboBox::from_label("Transition")
            .selected_text(now.map_or("", |c| c.1))
            .show_ui(ui, |ui| {
                for (change, name) in Change::ALL {
                    ui.selectable_value(&mut how.change, change, name);
                }
            });
        combo
            .response
            .on_hover_text("Shown by Acrobat; many other PDF programs leave it out");
    });
}
