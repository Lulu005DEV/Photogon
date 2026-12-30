//! Color Range: pick colours from a preview, widen or narrow them with
//! Fuzziness, and the matching pixels become the selection.

use crate::widgets::Slider;
use egui::{Context, Ui};
use photogon_core::Rgba8;
use photogon_core::adjust::hue_limits::Reach;
use photogon_core::segment::{Image, Range, colour_range};
use photogon_core::select::{self, Coverage, SelectOp};

use super::preview::{Preview, ViewMode};
use super::{Outcome, beside_canvas};
use crate::app::PhotogonApp;
use crate::icons::signed_dropper;
use crate::session::Tab;

pub struct RangeDialog {
    preview: Preview,
    range: Range,
    /// What a click on the picture does with the color there.
    dropper: Reach,
    /// 0 to `MOST`.
    fuzziness: u32,
    invert: bool,
    mask: Vec<u8>,
    stale: bool,
}

/// The most Fuzziness goes to.
const MOST: u32 = 200;

const CHOICES: [Range; 9] = [
    Range::Sampled(Vec::new()),
    Range::Hue(0),
    Range::Hue(1),
    Range::Hue(2),
    Range::Hue(3),
    Range::Hue(4),
    Range::Hue(5),
    Range::Shadows,
    Range::Highlights,
];

impl RangeDialog {
    /// Starts with the color `first`, as if it had been picked.
    pub fn new(tab: &Tab, first: Rgba8) -> Self {
        let mut preview = Preview::new(&tab.doc, &tab.colors());
        preview.mode = ViewMode::Selection;
        let n = preview.image.w * preview.image.h;
        Self {
            preview,
            range: Range::Sampled(vec![[0, 1, 2].map(|i| f32::from(first[i]) / 255.0)]),
            dropper: Reach::Set,
            fuzziness: 40,
            invert: false,
            mask: vec![0; n],
            stale: true,
        }
    }

    fn settings(&self) -> (Range, f32, bool) {
        (
            self.range.clone(),
            self.fuzziness as f32 / MOST as f32,
            self.invert,
        )
    }

    /// A color was clicked on. Shift adds it to those there are, Alt takes it
    /// away, and otherwise the chosen eyedropper decides.
    pub fn pick(&mut self, color: [f32; 3], shift: bool, alt: bool) {
        let reach = match (shift, alt) {
            (true, _) => Reach::Add,
            (_, true) => Reach::Subtract,
            _ => self.dropper,
        };
        let apart = |a: &[f32; 3]| (0..3).map(|i| (a[i] - color[i]).abs()).fold(0.0, f32::max);
        match (&mut self.range, reach) {
            (Range::Sampled(list), Reach::Add) => list.push(color),
            (Range::Sampled(list), Reach::Subtract) => list.retain(|c| apart(c) > 0.12),
            _ => self.range = Range::Sampled(vec![color]),
        }
        self.stale = true;
    }

    fn droppers(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (reach, sign, tip) in [
                (Reach::Set, "", "Pick a color, here or on the canvas"),
                (Reach::Add, "+", "Add to the colors (Shift)"),
                (Reach::Subtract, "–", "Take away from the colors (Alt)"),
            ] {
                let on = self.dropper == reach;
                if signed_dropper(ui, sign, tip, on).clicked() {
                    self.dropper = reach;
                }
            }
        });
    }

    fn update(&mut self) {
        let (range, fuzz, invert) = self.settings();
        self.mask = coverage_of(&self.preview.image, &range, fuzz, invert);
        self.preview.changed();
        self.stale = false;
    }
}

fn coverage_of(image: &Image, range: &Range, fuzz: f32, invert: bool) -> Vec<u8> {
    let mut mask = colour_range(image, range, fuzz);
    if invert {
        mask.iter_mut().for_each(|v| *v = 255 - *v);
    }
    mask
}

fn range_combo(ui: &mut Ui, dialog: &mut RangeDialog) -> bool {
    let mut changed = false;
    crate::widgets::ComboBox::from_label("Range")
        .selected_text(dialog.range.label())
        .show_ui(ui, |ui| {
            for choice in CHOICES {
                let on = std::mem::discriminant(&choice) == std::mem::discriminant(&dialog.range)
                    && (!matches!(choice, Range::Hue(_)) || choice == dialog.range);
                if ui.selectable_label(on, choice.label()).clicked() {
                    dialog.range = choice;
                    changed = true;
                }
            }
        });
    changed
}

fn body(ui: &mut Ui, dialog: &mut RangeDialog) {
    let mut changed = range_combo(ui, dialog);
    let slider = Slider::new(&mut dialog.fuzziness, 0..=MOST).text("Fuzziness");
    changed |= ui.add(slider).changed();
    ui.horizontal(|ui| {
        dialog.droppers(ui);
        changed |= ui.checkbox(&mut dialog.invert, "Invert").changed();
    });
    let before = dialog.preview.mode;
    dialog.preview.mode_combo(ui);
    dialog.stale |= changed || before != dialog.preview.mode;
    if dialog.stale {
        dialog.update();
    }
    let mask = dialog.mask.clone();
    if let Some(((x, y), add)) = dialog.preview.show(ui, &mask) {
        let color = dialog.preview.image.at(x, y);
        let alt = ui.input(|i| i.modifiers.alt);
        dialog.pick(color, add, alt);
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut RangeDialog) -> Outcome {
    // Not over everything: clicks on the canvas pick colors too.
    let choice = beside_canvas(ctx, "Color Range", 320.0, |ui| body(ui, dialog));
    match choice {
        Some(true) => {
            let (range, fuzz, invert) = dialog.settings();
            app.edit_job_missing(
                ctx,
                "Color Range",
                "no pixels are of that color.",
                move |doc| {
                    if matches!(&range, Range::Sampled(list) if list.is_empty()) {
                        return None;
                    }
                    let canvas = doc.canvas();
                    let image = Image::from_doc(doc, canvas);
                    let data = coverage_of(&image, &range, fuzz, invert);
                    if data.iter().all(|&v| v == 0) {
                        return None;
                    }
                    select::apply(doc, Coverage { rect: canvas, data }, SelectOp::Replace, 0.0);
                    Some(Vec::new())
                },
            );
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
