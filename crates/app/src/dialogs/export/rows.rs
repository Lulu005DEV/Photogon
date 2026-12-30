//! The sizes an export is written at: one row for each file.

use egui::{ComboBox, DragValue, TextEdit, Ui};
use photogon_core::io::Resize;
use photogon_core::io::sizes::Size;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Original,
    Percent,
    Width,
    Height,
    Fit,
}

impl Mode {
    const ALL: [Self; 5] = [
        Self::Original,
        Self::Percent,
        Self::Width,
        Self::Height,
        Self::Fit,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Original => "Original size",
            Self::Percent => "Scale (%)",
            Self::Width => "Width (pixels)",
            Self::Height => "Height (pixels)",
            Self::Fit => "Fit inside (pixels)",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SizeRow {
    pub mode: Mode,
    /// The percentage, the width, the height, or the width of the box.
    pub value: u32,
    /// The height of the box, for Fit inside.
    pub box_height: u32,
    /// What the user typed for the file name ending; `None` means the
    /// suggestion for this size.
    pub suffix: Option<String>,
}

impl SizeRow {
    pub fn original() -> Self {
        Self {
            mode: Mode::Original,
            value: 100,
            box_height: 1024,
            suffix: None,
        }
    }

    /// A row to add: half size, which makes a thumbnail next to the original.
    pub fn half() -> Self {
        Self {
            mode: Mode::Percent,
            value: 50,
            ..Self::original()
        }
    }

    pub fn resize(&self) -> Resize {
        match self.mode {
            Mode::Original => Resize::Original,
            Mode::Percent => Resize::Percent(self.value),
            Mode::Width => Resize::Width(self.value),
            Mode::Height => Resize::Height(self.value),
            Mode::Fit => Resize::Fit {
                width: self.value,
                height: self.box_height,
            },
        }
    }

    pub fn size(&self) -> Size {
        Size {
            resize: self.resize(),
            suffix: self
                .suffix
                .clone()
                .unwrap_or_else(|| self.resize().suffix()),
        }
    }

    /// Picks sensible numbers when the kind changes.
    fn switch(&mut self, to: Mode, (w, h): (u32, u32)) {
        self.mode = to;
        self.value = match to {
            Mode::Original => 100,
            Mode::Percent => 50,
            Mode::Width => w,
            Mode::Height => h,
            Mode::Fit => w.max(h),
        };
        self.box_height = if to == Mode::Fit {
            w.max(h)
        } else {
            self.box_height
        };
        self.suffix = None;
    }
}

/// One row. Returns true if its remove button was pressed.
pub fn row_ui(
    ui: &mut Ui,
    n: usize,
    row: &mut SizeRow,
    original: (u32, u32),
    several: bool,
    estimate: &str,
) -> bool {
    let mut remove = false;
    ui.horizontal(|ui| {
        let name = ui.label(format!("Size {}", n + 1));
        let shown = row.mode.label();
        ComboBox::from_id_salt(("export-size", n))
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for mode in Mode::ALL {
                    if ui
                        .selectable_label(row.mode == mode, mode.label())
                        .clicked()
                    {
                        row.switch(mode, original);
                    }
                }
            })
            .response
            .labelled_by(name.id);
        match row.mode {
            Mode::Original => {}
            Mode::Fit => {
                let w = ui.label("Box width");
                ui.add(DragValue::new(&mut row.value).range(1..=30_000))
                    .labelled_by(w.id);
                let h = ui.label("height");
                ui.add(DragValue::new(&mut row.box_height).range(1..=30_000))
                    .labelled_by(h.id);
            }
            _ => {
                let amount = ui.label("Amount");
                ui.add(DragValue::new(&mut row.value).range(1..=30_000))
                    .labelled_by(amount.id);
            }
        }
        if several && ui.button("Remove").clicked() {
            remove = true;
        }
    });
    if several {
        ui.horizontal(|ui| {
            let ending = ui.label("File name ending");
            let mut text = row.suffix.clone().unwrap_or_else(|| row.resize().suffix());
            if ui
                .add(TextEdit::singleline(&mut text).desired_width(120.0))
                .labelled_by(ending.id)
                .changed()
            {
                row.suffix = Some(text);
            }
        });
    }
    let (w, h) = row.resize().size(original.0, original.1);
    ui.weak(format!("{w} × {h} pixels. {estimate}"));
    remove
}
