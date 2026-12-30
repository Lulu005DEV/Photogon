//! Preferences (Ctrl+K): a list of pages at the left, the chosen page beside
//! it. Every change shows at once; Cancel puts everything back.

mod general;
mod look;
mod pictures;
mod rows;
mod view;

use egui::{Context, Id, Modal, ScrollArea, Ui, vec2};

use super::{Dialog, Outcome, shortcuts};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::settings::{Keymap, Settings};
use crate::tools::Options;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Interface,
    Workspace,
    Tools,
    HistoryLog,
    FileHandling,
    Export,
    Performance,
    Models,
    Cursors,
    Transparency,
    Units,
    Guides,
    Type,
    Shortcuts,
}

impl Page {
    pub const ALL: [(Self, &'static str); 15] = [
        (Self::General, "General"),
        (Self::Interface, "Interface"),
        (Self::Workspace, "Workspace"),
        (Self::Tools, "Tools"),
        (Self::HistoryLog, "History Log"),
        (Self::FileHandling, "File Handling"),
        (Self::Export, "Export"),
        (Self::Performance, "Performance"),
        (Self::Models, "Image Processing"),
        (Self::Cursors, "Cursors"),
        (Self::Transparency, "Transparency & Gamut"),
        (Self::Units, "Units & Rulers"),
        (Self::Guides, "Guides, Grid & Slices"),
        (Self::Type, "Type"),
        (Self::Shortcuts, "Keyboard Shortcuts"),
    ];

    fn title(self) -> &'static str {
        Self::ALL.iter().find(|p| p.0 == self).map_or("", |p| p.1)
    }
}

/// How everything was when the dialog opened.
struct Before {
    settings: Settings,
    keymap: Keymap,
    options: Options,
}

/// What the dialog remembers between frames.
#[derive(Default)]
pub struct Preferences {
    pub page: Page,
    pub search: String,
    /// The command waiting for its new key press.
    pub capturing: Option<Command>,
    /// What the last shortcut change did, for example which command lost a key.
    pub note: Option<String>,
    before: Option<Box<Before>>,
}

impl PhotogonApp {
    pub fn open_preferences(&mut self, page: Page) {
        self.dialog = Some(Dialog::Preferences(Preferences {
            page,
            ..Preferences::default()
        }));
    }
}

const SIZE: egui::Vec2 = vec2(500.0, 400.0);

pub fn show(app: &mut PhotogonApp, ctx: &Context, prefs: &mut Preferences) -> Outcome {
    if prefs.before.is_none() {
        prefs.before = Some(Box::new(Before {
            settings: app.settings.clone(),
            keymap: app.keymap.clone(),
            options: app.tools.options.clone(),
        }));
    }
    shortcuts::capture(app, ctx, prefs);
    let mut choice = None;
    let modal = Modal::new(Id::unique("preferences")).show(ctx, |ui| {
        ui.heading("Preferences");
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(170.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                    for (page, name) in Page::ALL {
                        if ui.selectable_label(prefs.page == page, name).clicked() {
                            prefs.page = page;
                            prefs.capturing = None;
                        }
                    }
                });
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width(SIZE.x);
                ui.strong(prefs.page.title());
                ui.separator();
                // A page of its own for each, so that they do not share a
                // scroll position.
                ScrollArea::vertical()
                    .id_salt(prefs.page.title())
                    .max_height(SIZE.y)
                    .min_scrolled_height(SIZE.y)
                    .auto_shrink([false, false])
                    .show(ui, |ui| page(app, ctx, ui, prefs));
            });
            ui.add_space(6.0);
            choice = ui.vertical(|ui| super::choice(ui, "OK")).inner;
        });
    });
    super::note_rect(ctx, modal.response.rect);
    if super::frame::given_up(&modal) {
        choice = Some(false);
    }
    match choice {
        Some(true) => Outcome::Close,
        Some(false) => {
            if let Some(before) = prefs.before.take() {
                app.settings = before.settings;
                app.keymap = before.keymap;
                app.tools.options = before.options;
                app.apply_history_limit();
                app.settings.look.apply(ctx);
            }
            Outcome::Close
        }
        None => Outcome::Keep,
    }
}

fn page(app: &mut PhotogonApp, ctx: &Context, ui: &mut Ui, prefs: &mut Preferences) {
    match prefs.page {
        Page::General => general::general(app, ctx, ui),
        Page::Interface => general::interface(app, ctx, ui),
        Page::Workspace => general::workspace(app, ui),
        Page::Tools => view::tools(app, ui),
        Page::HistoryLog => general::history_log(app, ui),
        Page::FileHandling => pictures::files(app, ui),
        Page::Export => pictures::export(app, ui),
        Page::Performance => pictures::performance(app, ui),
        Page::Models => crate::models::page::show(app, ui),
        Page::Cursors => view::cursors(app, ui),
        Page::Transparency => view::transparency(app, ui),
        Page::Units => view::units(app, ui),
        Page::Guides => view::guides(app, ui),
        Page::Type => view::typing(app, ui),
        Page::Shortcuts => shortcuts::section(app, ui, prefs),
    }
}
