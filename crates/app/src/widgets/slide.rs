//! A slider with its name in front and its number behind. In a narrow panel
//! the slider goes under them. A range with a zero inside it is filled from
//! there, not from its left end. Built and used the way egui's own is.

use std::ops::RangeInclusive;

use egui::emath::Numeric;
use egui::{Align, Color32, DragValue, Layout, Response, SliderClamping, Ui, Widget};

use super::rail::{colored, from_zero};
use super::{CONTROL, NAMES, name_first};

type Get<'a> = Box<dyn FnMut(Option<f64>) -> f64 + 'a>;
type Format<'a> = Box<dyn Fn(f64, RangeInclusive<usize>) -> String + 'a>;

pub struct Slider<'a> {
    value: Get<'a>,
    range: RangeInclusive<f64>,
    name: String,
    suffix: String,
    whole: bool,
    logarithmic: bool,
    smallest: Option<f64>,
    decimals: (usize, Option<usize>),
    clamping: SliderClamping,
    show_value: bool,
    format: Option<Format<'a>>,
    track: Vec<Color32>,
}

impl<'a> Slider<'a> {
    pub fn new<Num: Numeric>(value: &'a mut Num, range: RangeInclusive<Num>) -> Self {
        let whole = Num::INTEGRAL;
        Self {
            value: Box::new(move |set| {
                if let Some(v) = set {
                    *value = Num::from_f64(v);
                }
                value.to_f64()
            }),
            range: range.start().to_f64()..=range.end().to_f64(),
            name: String::new(),
            suffix: String::new(),
            whole,
            logarithmic: false,
            smallest: None,
            decimals: (0, whole.then_some(0)),
            clamping: SliderClamping::Always,
            show_value: true,
            format: None,
            track: Vec::new(),
        }
    }

    pub fn text(mut self, name: impl ToString) -> Self {
        self.name = name.to_string();
        self
    }

    pub fn suffix(mut self, suffix: impl ToString) -> Self {
        self.suffix = suffix.to_string();
        self
    }

    pub fn logarithmic(mut self, yes: bool) -> Self {
        self.logarithmic = yes;
        self
    }

    pub fn smallest_positive(mut self, value: f64) -> Self {
        self.smallest = Some(value);
        self
    }

    pub fn max_decimals(mut self, most: usize) -> Self {
        self.decimals.1 = Some(most);
        self
    }

    pub fn fixed_decimals(mut self, count: usize) -> Self {
        self.decimals = (count, Some(count));
        self
    }

    pub fn clamping(mut self, how: SliderClamping) -> Self {
        self.clamping = how;
        self
    }

    pub fn show_value(mut self, yes: bool) -> Self {
        self.show_value = yes;
        self
    }

    pub fn custom_formatter(
        mut self,
        format: impl Fn(f64, RangeInclusive<usize>) -> String + 'a,
    ) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    /// The rail shows what the value does: colors at even distances from its
    /// low end to its high end.
    pub fn track(mut self, colors: &[Color32]) -> Self {
        self.track = colors.to_vec();
        self
    }

    /// The slider itself, `width` wide.
    fn rail(&mut self, ui: &mut Ui, width: f32) -> Response {
        let (low, high) = (*self.range.start(), *self.range.end());
        let both_ways = low < 0.0 && high > 0.0;
        let value = &mut self.value;
        let mut slider = egui::Slider::from_get_set(low..=high, value)
            .show_value(false)
            .logarithmic(self.logarithmic)
            .clamping(self.clamping)
            .trailing_fill(!both_ways);
        if self.whole {
            slider = slider.integer();
        }
        if let Some(smallest) = self.smallest {
            slider = slider.smallest_positive(smallest);
        }
        let response = ui
            .scope(|ui| {
                ui.spacing_mut().slider_width = width;
                ui.add(slider)
            })
            .inner;
        if self.track.len() > 1 {
            colored(ui, &response, (self.value)(None), low..=high, &self.track);
        } else if both_ways && !self.logarithmic {
            from_zero(ui, &response, (self.value)(None), low..=high);
        }
        response
    }

    fn number(&mut self, ui: &mut Ui) -> Response {
        let speed = if self.whole {
            1.0
        } else {
            (self.range.end() - self.range.start()) / 400.0
        };
        let mut number = DragValue::from_get_set(&mut self.value)
            .speed(speed)
            .suffix(&self.suffix)
            .min_decimals(self.decimals.0);
        if self.clamping != SliderClamping::Never {
            number = number
                .range(self.range.clone())
                .clamp_existing_to_range(self.clamping == SliderClamping::Always);
        }
        if let Some(most) = self.decimals.1 {
            number = number.max_decimals(most);
        }
        if let Some(format) = &self.format {
            number = number.custom_formatter(format);
        }
        super::first_field::leave_space(ui);
        let number = ui.add(number);
        super::first_field::offer(ui, &number);
        number
    }

    fn row(mut self, ui: &mut Ui, column: bool) -> Response {
        let label = (!self.name.is_empty()).then(|| name_first(ui, &self.name, column));
        let mut width = ui.spacing().slider_width;
        if column {
            width = (ui.available_width() - 62.0).clamp(60.0, 260.0);
        }
        let rail = self.rail(ui, width);
        let number = self.show_value.then(|| self.number(ui));
        named(rail, number, label)
    }

    /// Name and number on one line, the slider below them over the full width.
    fn two_lines(mut self, ui: &mut Ui) -> Response {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let (label, number) = ui
                .horizontal(|ui| {
                    let label = ui.label(&self.name);
                    let number = self.show_value.then(|| {
                        let rest = Layout::right_to_left(Align::Center);
                        ui.with_layout(rest, |ui| self.number(ui)).inner
                    });
                    (label, number)
                })
                .inner;
            let width = ui.available_width();
            named(self.rail(ui, width), number, Some(label))
        })
        .inner
    }
}

/// One response for the slider and its number, both read out under the name.
fn named(rail: Response, number: Option<Response>, label: Option<Response>) -> Response {
    let by = label.map(|l| l.id);
    let rail = match by {
        Some(id) => rail.labelled_by(id),
        None => rail,
    };
    let Some(number) = number else {
        return rail;
    };
    let number = number.labelled_by(by.unwrap_or(rail.id));
    if number.gained_focus() || number.has_focus() || number.lost_focus() {
        number | rail
    } else {
        rail | number
    }
}

impl Widget for Slider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let column = !self.name.is_empty() && !ui.layout().is_horizontal();
        if !column {
            return self.row(ui, false);
        }
        if ui.available_width() < NAMES + CONTROL {
            return self.two_lines(ui);
        }
        ui.horizontal(|ui| self.row(ui, true)).inner
    }
}
