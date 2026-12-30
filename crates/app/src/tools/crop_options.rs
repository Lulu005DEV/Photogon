//! Crop settings: aspect ratio, and what happens to new areas.

use egui::{ComboBox, DragValue, Ui};

use super::crop;
use super::crop_guides::{Guides, When};
use crate::app::PhotogonApp;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Ratio {
    #[default]
    Free,
    /// The picture's own shape.
    Original,
    Square,
    FourThree,
    ThreeTwo,
    SixteenNine,
    FiveFour,
    Custom,
}

impl Ratio {
    pub const ALL: [Self; 8] = [
        Self::Free,
        Self::Original,
        Self::Square,
        Self::FourThree,
        Self::ThreeTwo,
        Self::SixteenNine,
        Self::FiveFour,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Original => "Original ratio",
            Self::Square => "1 : 1",
            Self::FourThree => "4 : 3",
            Self::ThreeTwo => "3 : 2",
            Self::SixteenNine => "16 : 9",
            Self::FiveFour => "5 : 4",
            Self::Custom => "Custom",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CropOptions {
    pub ratio: Ratio,
    /// Width and height of a custom ratio.
    pub custom: (f32, f32),
    /// Swap width and height of the ratio.
    pub portrait: bool,
    /// Fill the new areas the crop makes (basic).
    pub fill: bool,
    /// The box moves over a still picture, instead of the picture moving
    /// under a still box.
    pub classic: bool,
    /// Without Classic Mode, the box goes to the middle of the window after
    /// each change.
    pub auto_center: bool,
    pub guides: Guides,
    pub guides_when: When,
    /// Which way round the triangle and the spiral are, 0 to 3.
    pub guides_turn: u8,
}

impl Default for CropOptions {
    fn default() -> Self {
        Self {
            ratio: Ratio::Free,
            custom: (5.0, 7.0),
            portrait: false,
            fill: false,
            classic: false,
            auto_center: true,
            guides: Guides::Thirds,
            guides_when: When::Always,
            guides_turn: 0,
        }
    }
}

impl CropOptions {
    /// Width divided by height, for a picture of `size`; None when free.
    pub fn ratio_for(&self, size: (u32, u32)) -> Option<f32> {
        let (w, h) = match self.ratio {
            Ratio::Free => return None,
            Ratio::Original => (size.0 as f32, size.1 as f32),
            Ratio::Square => (1.0, 1.0),
            Ratio::FourThree => (4.0, 3.0),
            Ratio::ThreeTwo => (3.0, 2.0),
            Ratio::SixteenNine => (16.0, 9.0),
            Ratio::FiveFour => (5.0, 4.0),
            Ratio::Custom => self.custom,
        };
        let (w, h) = if self.portrait && self.ratio != Ratio::Original {
            (h, w)
        } else {
            (w, h)
        };
        (w > 0.0 && h > 0.0).then_some(w / h)
    }
}

/// The list of ratios.
pub fn ratio_list(app: &mut PhotogonApp, ui: &mut Ui, id: &str) -> egui::Response {
    let options = &mut app.tools.options.crop;
    let mut changed = false;
    let response = ComboBox::from_id_salt(id)
        .selected_text(options.ratio.label())
        .show_ui(ui, |ui| {
            for ratio in Ratio::ALL {
                changed |= ui
                    .selectable_value(&mut options.ratio, ratio, ratio.label())
                    .changed();
            }
        })
        .response;
    if changed {
        crop::refit(app);
    }
    response
}

/// The ratio list, a custom ratio and the portrait switch.
pub fn ratio_controls(app: &mut PhotogonApp, ui: &mut Ui) {
    let label = ui.label("Ratio");
    ratio_list(app, ui, "crop-ratio").labelled_by(label.id);
    let options = &mut app.tools.options.crop;
    let mut changed = false;
    if options.ratio == Ratio::Custom {
        let (w, h) = &mut options.custom;
        changed |= ui.add(DragValue::new(w).range(0.1..=999.0)).changed();
        ui.label(":");
        changed |= ui.add(DragValue::new(h).range(0.1..=999.0)).changed();
    }
    if !matches!(options.ratio, Ratio::Free | Ratio::Original) {
        changed |= ui
            .checkbox(&mut options.portrait, "Upright")
            .on_hover_text("Swap width and height of the ratio")
            .changed();
    }
    if changed {
        crop::refit(app);
    }
}
