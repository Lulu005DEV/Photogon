//! The left side of the style window: the pages, each effect with a tick
//! box, and the fx menu below them.

use egui::Ui;
use photogon_core::doc::{BevelTexture, LayerEffects, Light};

use super::Page;
use super::kinds::Kind;
use crate::icons::{self, Icon};

/// What the list needs besides the style.
pub struct List<'a> {
    pub fx: &'a mut LayerEffects,
    pub page: &'a mut Page,
    /// Settings a new effect starts with.
    pub defaults: &'a LayerEffects,
    /// Only effects the style has are listed.
    pub used_only: &'a mut bool,
}

impl List<'_> {
    pub fn show(&mut self, ui: &mut Ui) {
        for (page, name) in [
            (Page::Styles, "Styles"),
            (Page::Blending, "Blending Options"),
        ] {
            if ui.selectable_label(*self.page == page, name).clicked() {
                *self.page = page;
            }
        }
        ui.separator();
        for kind in Kind::ALL {
            let count = kind.count(self.fx);
            if count == 0 && *self.used_only {
                continue;
            }
            for copy in 0..count.max(1) {
                self.row(ui, kind, copy, count);
            }
            if kind == Kind::Bevel {
                self.below_bevel(ui, "Contour", Page::Contour);
                self.below_bevel(ui, "Texture", Page::Texture);
            }
        }
    }

    fn add(&mut self, kind: Kind) -> usize {
        kind.add_as(self.defaults, self.fx)
    }

    /// The tick switches the effect on or off; the name opens its page, and
    /// switches it on if it was not there.
    fn row(&mut self, ui: &mut Ui, kind: Kind, copy: usize, count: usize) {
        ui.horizontal(|ui| {
            let mut on = kind.enabled(self.fx, copy);
            let tick = ui.checkbox(&mut on, "");
            let here = *self.page == Page::Effect(kind, copy);
            let text = ui.selectable_label(here, kind.name(copy, count));
            let ticked = tick.changed();
            tick.labelled_by(text.id);
            if count == 0 && (ticked || text.clicked()) {
                let at = self.add(kind);
                if text.clicked() {
                    *self.page = Page::Effect(kind, at);
                }
                return;
            }
            if text.clicked() {
                *self.page = Page::Effect(kind, copy);
            }
            if ticked {
                kind.set_enabled(self.fx, copy, on);
            }
            if kind.multiple() && copy + 1 >= count {
                let side = egui::Layout::right_to_left(egui::Align::Center);
                ui.with_layout(side, |ui| {
                    let tip = format!("Add another {}", kind.label());
                    if icons::button(ui, Icon::Plus, &tip, false, 18.0).clicked() {
                        *self.page = Page::Effect(kind, self.add(kind));
                    }
                });
            }
        });
    }

    fn below_bevel(&mut self, ui: &mut Ui, name: &str, page: Page) {
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            let bevel = self.fx.bevel.as_ref();
            let mut on = bevel.is_some_and(|b| match page {
                Page::Contour => b.contour_on,
                _ => b.texture.as_ref().is_some_and(|t| t.enabled),
            });
            let tick = ui.checkbox(&mut on, "");
            let text = ui.selectable_label(*self.page == page, name);
            let ticked = tick.changed();
            tick.labelled_by(text.id);
            if !ticked && !text.clicked() {
                return;
            }
            // Opening the page switches it on, as its name would.
            let on = on || text.clicked();
            if self.fx.bevel.is_none() {
                self.add(Kind::Bevel);
            }
            if let Some(b) = &mut self.fx.bevel {
                match page {
                    Page::Contour => b.contour_on = on,
                    _ => b.texture.get_or_insert_with(BevelTexture::default).enabled = on,
                }
            }
            if text.clicked() {
                *self.page = page;
            }
        });
    }

    /// The fx menu, the arrows and the bin.
    pub fn foot(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let menu = icons::button(ui, Icon::Effects, "Effects menu", false, 24.0);
            egui::Popup::menu(&menu).show(|ui| self.menu(ui));
            let here = match *self.page {
                Page::Effect(kind, i) if i < kind.count(self.fx) => Some((kind, i)),
                _ => None,
            };
            let count = here.map_or(0, |(k, _)| k.count(self.fx));
            for (up, icon, tip) in [
                (true, Icon::Up, "Move this copy up"),
                (false, Icon::Down, "Move this copy down"),
            ] {
                let to = here.and_then(|(_, i)| if up { i.checked_sub(1) } else { Some(i + 1) });
                let to = to.filter(|&to| to < count);
                ui.add_enabled_ui(to.is_some(), |ui| {
                    if icons::button(ui, icon, tip, false, 24.0).clicked()
                        && let (Some((kind, i)), Some(to)) = (here, to)
                    {
                        kind.shift(self.fx, i, to);
                        *self.page = Page::Effect(kind, to);
                    }
                });
            }
            ui.add_enabled_ui(here.is_some(), |ui| {
                if icons::button(ui, Icon::Trash, "Delete this effect", false, 24.0).clicked()
                    && let Some((kind, i)) = here
                {
                    kind.remove(self.fx, i);
                    *self.page = Page::Effect(kind, i.saturating_sub(1));
                }
            });
        });
    }

    fn menu(&mut self, ui: &mut Ui) {
        for kind in Kind::ALL {
            let free = kind.multiple() || kind.count(self.fx) == 0;
            let button = egui::Button::new(format!("{}…", kind.label()));
            if ui.add_enabled(free, button).clicked() {
                *self.page = Page::Effect(kind, self.add(kind));
                ui.close();
            }
        }
        ui.separator();
        let mut all = !*self.used_only;
        if ui.checkbox(&mut all, "Show All Effects").changed() {
            *self.used_only = !all;
            ui.close();
        }
        if ui.button("Delete Hidden Effects").clicked() {
            for (kind, i) in Kind::list(self.fx).into_iter().rev() {
                if !kind.enabled(self.fx, i) {
                    kind.remove(self.fx, i);
                }
            }
            ui.close();
        }
        if ui.button("Clear All Effects").clicked() {
            *self.fx = LayerEffects::default();
            ui.close();
        }
    }
}

/// The settings of the selected effect.
pub fn controls(
    ui: &mut Ui,
    fx: &mut LayerEffects,
    (kind, i): (Kind, usize),
    light: &mut Light,
    library: &[photogon_core::fill::Pattern],
) {
    use super::{controls as c, controls_more as m};
    let stroked = fx.stroke.iter().any(|s| s.enabled);
    match kind {
        Kind::Bevel => {
            for e in fx.bevel.iter_mut() {
                m::bevel(ui, e, light, stroked);
            }
        }
        Kind::Stroke => c::stroke(ui, &mut fx.stroke[i], library),
        Kind::InnerShadow => c::shadow(ui, &mut fx.inner_shadow[i], light, true),
        Kind::InnerGlow => fx.inner_glow.iter_mut().for_each(|e| c::glow(ui, e, true)),
        Kind::Satin => fx.satin.iter_mut().for_each(|e| m::satin(ui, e, light)),
        Kind::ColorOverlay => m::color_overlay(ui, &mut fx.color_overlay[i]),
        Kind::GradientOverlay => m::gradient_overlay(ui, &mut fx.gradient_overlay[i]),
        Kind::PatternOverlay => {
            for e in fx.pattern_overlay.iter_mut() {
                m::pattern_overlay(ui, e, library);
            }
        }
        Kind::OuterGlow => fx.outer_glow.iter_mut().for_each(|e| c::glow(ui, e, false)),
        Kind::DropShadow => c::shadow(ui, &mut fx.drop_shadow[i], light, false),
    }
}
