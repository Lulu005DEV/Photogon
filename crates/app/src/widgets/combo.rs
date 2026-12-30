//! A drop-down list with its name in front. Built and used the way egui's own
//! is.

use egui::{InnerResponse, Ui, WidgetText};

use super::name_first;

pub struct ComboBox<'a> {
    name: &'a str,
    list: egui::ComboBox<'a>,
}

impl<'a> ComboBox<'a> {
    pub fn from_label(name: &'a str) -> Self {
        let list = egui::ComboBox::from_id_salt(name).truncate();
        Self { name, list }
    }

    pub fn selected_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.list = self.list.selected_text(text.into());
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.list = self.list.width(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.list = self.list.height(height);
        self
    }

    pub fn show_ui<R>(
        self,
        ui: &mut Ui,
        contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        let column = !ui.layout().is_horizontal();
        let show = |ui: &mut Ui| {
            let label = name_first(ui, self.name, column);
            let shown = self.list.show_ui(ui, contents);
            InnerResponse::new(shown.inner, shown.response.labelled_by(label.id))
        };
        if column {
            ui.horizontal(show).inner
        } else {
            show(ui)
        }
    }
}
