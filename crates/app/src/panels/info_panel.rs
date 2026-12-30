//! The Info panel: what is under the pointer, what is selected, the pinned
//! colour samplers, the measuring line and facts about the document.

use egui::{Color32, Grid, Sense, Ui, vec2};
use photogon_core::color::Rgba8;
use photogon_core::select;
use photogon_core::units::Unit;

use crate::app::PhotogonApp;
use crate::canvas::ticks::label;
use crate::panels::seen::Seen;
use crate::session::Tab;

/// The colours last read, so a still pointer costs nothing.
#[derive(Default)]
pub struct Sample {
    key: Option<(u64, u64, usize, bool)>,
    hover: Option<((i32, i32), Seen)>,
    pinned: Vec<Seen>,
}

impl Sample {
    /// Brings the readings up to date for this tab, state and pointer.
    fn refresh(&mut self, tab: &Tab, hover: Option<(i32, i32)>, inks: bool) {
        let key = (tab.id, tab.history.state(), tab.history.applied(), inks);
        let stale = self.key != Some(key);
        if stale {
            self.key = Some(key);
            self.hover = None;
            let pins = tab.doc.extras.marks.samplers.iter();
            self.pinned = pins.filter_map(|&p| Seen::at(&tab.doc, p, inks)).collect();
        }
        self.hover = match (hover, self.hover) {
            (Some(at), Some((last, c))) if last == at => Some((last, c)),
            (Some(at), _) => Seen::at(&tab.doc, at, inks).map(|c| (at, c)),
            (None, _) => None,
        };
    }
}

fn swatch(ui: &mut Ui, c: Rgba8) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    let fill = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 255);
    ui.painter().rect_filled(rect, 2.0, fill);
}

/// Numbers too long for the panel, such as four inks and a hex code, below
/// each other.
fn in_lines(text: String) -> String {
    match text.chars().count() {
        0..32 => text,
        _ => text.replace("   ", "\n"),
    }
}

/// A pixel position as the ruler's unit writes it.
fn spot(unit: Unit, per: f64, (x, y): (f32, f32)) -> String {
    let (x, y) = (f64::from(x) * per, f64::from(y) * per);
    format!("{}, {} {}", label(x, unit), label(y, unit), unit.short())
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let unit = app.settings.guides.ruler_unit;
    let hover = app.tools.hover;
    let ways = app.settings.panels.info;
    let Some(tab) = app.tabs.get(app.current) else {
        ui.weak("No document");
        return;
    };
    let whole = hover.map(|(x, y)| (x.floor() as i32, y.floor() as i32));
    app.workspace
        .info
        .refresh(tab, whole, Seen::wants_inks(ways));
    let sample = &app.workspace.info;
    let per = unit.per_pixel(f64::from(tab.doc.info.dpi));
    Grid::new("info-grid")
        .num_columns(2)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            ui.weak("Pointer");
            match hover {
                Some(h) => ui.label(spot(unit, per, h)),
                None => ui.weak("Not over the picture"),
            };
            ui.end_row();
            ui.weak("Color");
            ui.horizontal(|ui| match sample.hover {
                Some((_, c)) => {
                    swatch(ui, c.color);
                    ui.label(in_lines(c.both(ways)));
                }
                None => {
                    ui.weak("-");
                }
            });
            ui.end_row();
            if let Some(r) = select::bounds(&tab.doc) {
                ui.weak("Selection");
                let at = spot(unit, per, (r.x as f32, r.y as f32));
                let by = spot(unit, per, (r.w as f32, r.h as f32));
                ui.label(format!("at {at}  size {by}"));
                ui.end_row();
            }
            for (i, (&p, c)) in tab
                .doc
                .extras
                .marks
                .samplers
                .iter()
                .zip(&sample.pinned)
                .enumerate()
            {
                ui.weak(format!("Sampler {}", i + 1));
                ui.horizontal(|ui| {
                    swatch(ui, c.color);
                    ui.label(format!("{}, {}  {}", p.0, p.1, c.both(ways)));
                });
                ui.end_row();
            }
            if let Some(ruler) = tab.doc.extras.marks.ruler {
                ui.weak("Ruler");
                let length = f64::from(ruler.length()) * per;
                ui.label(format!(
                    "{} {}  at {:.1} degrees",
                    label(length, unit),
                    unit.short(),
                    ruler.angle()
                ));
                ui.end_row();
            }
            ui.weak("Document");
            ui.label(format!(
                "{} x {} px  {} dpi",
                tab.doc.width, tab.doc.height, tab.doc.info.dpi
            ));
            ui.end_row();
            ui.weak("Mode");
            ui.label(format!(
                "{}  {} bit",
                tab.doc.info.mode.short(),
                tab.doc.depth.bits()
            ));
            ui.end_row();
            if let Some(layer) = tab.doc.active_layer() {
                ui.weak("Layer");
                let b = tab.doc.content_bounds(layer.id);
                ui.label(format!("{}  {} x {} px", layer.props.name, b.w, b.h));
                ui.end_row();
            }
        });
}
