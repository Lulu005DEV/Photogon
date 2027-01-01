//! Photogon's user interface.

pub mod app;
pub mod arrivals;
pub mod automate;
pub mod brushes;
mod caches;
pub mod canvas;
pub mod channel_edit;
pub mod color_picker;
pub mod color_settings;
pub mod commands;
pub mod develop;
pub mod dialogs;
pub mod files;
pub mod fonts;
mod frame_part;
pub mod gradients;
pub mod history_log;
pub mod history_source;
pub mod icons;
pub mod jobs;
#[cfg(target_os = "macos")]
pub mod mac;
mod masks;
pub mod memory;
pub mod menus;
pub mod models;
pub mod panels;
pub mod patterns;
pub mod pen;
pub mod preview;
mod quit;
pub mod recovery;
pub mod refining;
pub mod report;
pub mod screen;
pub mod session;
pub mod settings;
pub mod shape_library;
pub mod shell;
mod snapshots;
pub mod speed;
mod stacking;
pub mod stage;
mod style_library;
pub mod swatches;
mod tabs;
pub mod text_styles;
pub mod theme;
pub mod tools;
pub mod transforming;
pub mod updates;
pub mod widgets;
pub mod workspace;

pub use app::PhotogonApp;

impl eframe::App for PhotogonApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.take_arrivals(&ctx);
        pen::listen(self, &ctx, frame);
        report::watch(self, &ctx, frame);
        widgets::notice(self, &ctx);
        self.show(ui);
        self.run_file_requests(&ctx, Some(frame));
    }

    /// Writes the settings one last time. The system can also end the program
    /// without asking: then unsaved work is put where the next start offers it
    /// again.
    fn on_exit(&mut self) {
        self.sync_settings();
        self.keep_unsaved();
        self.hand_over();
    }
}
