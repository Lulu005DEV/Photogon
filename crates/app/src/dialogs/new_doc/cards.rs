//! The left side of New Document: tabs of sizes to choose from.

use egui::{Align2, FontId, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use photogon_core::units::Unit;

use super::NewDocument;
use crate::app::PhotogonApp;
use crate::dialogs::presets::GROUPS;
use crate::theme;

const RECENT: usize = 0;
const SAVED: usize = 1;

struct Card {
    name: String,
    width: f64,
    height: f64,
    unit: Unit,
    dpi: f32,
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, d: &mut NewDocument, height: f32) {
    ui.horizontal(|ui| {
        let names = ["Recent", "Saved"]
            .into_iter()
            .chain(GROUPS.iter().map(|g| g.0));
        for (n, name) in names.enumerate() {
            ui.selectable_value(&mut d.tab, n, name);
        }
    });
    ui.separator();
    let cards = list(app, d);
    let mut gone = None;
    ScrollArea::vertical()
        .id_salt("cards")
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if cards.is_empty() {
                ui.weak(
                    "Nothing here yet. \"Save Preset\" on the right keeps the size shown there.",
                );
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (n, card) in cards.iter().enumerate() {
                    let here = (d.width, d.height, d.unit, d.dpi)
                        == (card.width, card.height, card.unit, card.dpi);
                    let response = draw(ui, card, here);
                    if response.clicked() {
                        d.use_size(card.width, card.height, card.unit, card.dpi);
                    }
                    if d.tab == SAVED {
                        response.context_menu(|ui| {
                            if ui.button("Delete Preset").clicked() {
                                gone = Some(n);
                                ui.close();
                            }
                        });
                    }
                }
            });
        });
    if let Some(n) = gone {
        app.settings.new_saved.remove(n);
    }
}

fn list(app: &PhotogonApp, d: &NewDocument) -> Vec<Card> {
    let own = |s: &super::SavedSize| Card {
        name: s.name.clone(),
        width: s.width,
        height: s.height,
        unit: s.unit,
        dpi: s.dpi,
    };
    let pixels = |name: &str, (w, h): (u32, u32)| Card {
        name: name.to_owned(),
        width: f64::from(w),
        height: f64::from(h),
        unit: Unit::Pixels,
        dpi: 72.0,
    };
    match d.tab {
        RECENT => {
            let clip = d.clipboard.map(|size| pixels("Clipboard", size));
            let first = pixels("Default 1920 × 1080", (1920, 1080));
            clip.into_iter()
                .chain([first])
                .chain(app.settings.new_recent.iter().map(own))
                .collect()
        }
        SAVED => app.settings.new_saved.iter().map(own).collect(),
        n => GROUPS.get(n - 2).map_or_else(Vec::new, |g| {
            g.1.iter()
                .map(|p| Card {
                    name: p.name.to_owned(),
                    width: p.width,
                    height: p.height,
                    unit: p.unit,
                    dpi: p.dpi,
                })
                .collect()
        }),
    }
}

fn draw(ui: &mut Ui, card: &Card, here: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(126.0, 112.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, here, card.name.as_str())
    });
    let painter = ui.painter();
    let fill = if here {
        theme::accent_deep()
    } else if response.hovered() {
        theme::hover()
    } else {
        ui.visuals().faint_bg_color
    };
    painter.rect_filled(rect, 5.0, fill);
    if here {
        painter.rect_stroke(
            rect,
            5.0,
            Stroke::new(1.0, theme::accent()),
            StrokeKind::Inside,
        );
    }
    // A little page of the right shape.
    let share = (card.width / card.height) as f32;
    let page = if share > 1.0 {
        vec2(46.0, (46.0 / share).max(6.0))
    } else {
        vec2((46.0 * share).max(6.0), 46.0)
    };
    let page = Rect::from_center_size(pos2(rect.center().x, rect.top() + 34.0), page);
    painter.rect_stroke(
        page,
        1.0,
        Stroke::new(1.3, theme::text()),
        StrokeKind::Middle,
    );
    let line = |y: f32, text: &str, size: f32, color| {
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.to_owned(),
            FontId::proportional(size),
            color,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 10.0);
        let galley = painter.layout_job(job);
        let at =
            Align2::CENTER_TOP.anchor_size(pos2(rect.center().x, rect.top() + y), galley.size());
        painter.galley(at.min, galley, color);
    };
    line(66.0, &card.name, 12.0, theme::text());
    let size = |v: f64| {
        let text = format!("{v:.2}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    let detail = format!(
        "{} × {} {} @ {:.0} ppi",
        size(card.width),
        size(card.height),
        card.unit.short(),
        card.dpi
    );
    line(86.0, &detail, 10.0, theme::text_dim());
    response.on_hover_text(detail)
}
