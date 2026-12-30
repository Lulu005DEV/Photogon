//! Properties for an adjustment layer: tabs for the adjustment and its mask,
//! the settings, and a row of buttons below them.

use egui::{Key, Ui};
use photogon_core::adjust::Adjustment;
use photogon_core::{Document, LayerId, LayerKind};

use super::adjust_session::Session;
use super::histogram_state::{Counted, State};
use super::{adjust, adjust_load, adjust_new, layer_props};
use crate::app::PhotogonApp;
use crate::commands::{Command as C, adjusting as kinds};
use crate::icons::{self, Icon};
use crate::session::Tab;

/// What the panel remembers while one adjustment layer is active.
#[derive(Default)]
pub struct Adjusting {
    of: Option<(u64, LayerId)>,
    pub session: Session,
    counts: State,
    /// The settings before the last change, for View Previous State.
    previous: Option<Adjustment>,
    /// The button for it, or the \ key, is held down.
    pressed: bool,
    pub key: bool,
}

impl Adjusting {
    /// Starts afresh when another layer is active.
    fn turn_to(&mut self, tab: u64, layer: LayerId) {
        if self.of != Some((tab, layer)) {
            let counts = std::mem::take(&mut self.counts);
            *self = Self {
                of: Some((tab, layer)),
                counts,
                ..Self::default()
            };
        }
    }

    /// The document as it looked before the last change, while that is asked
    /// for.
    pub fn view_previous(&self, tab: &Tab) -> Option<Document> {
        let (id, layer) = self.of?;
        let previous = self.previous.as_ref()?;
        if !(self.pressed || self.key) || id != tab.id || tab.doc.active != Some(layer) {
            return None;
        }
        let mut doc = tab.doc.clone();
        if let LayerKind::Adjustment(a) = &mut doc.layer_mut(layer)?.props.kind {
            **a = previous.clone();
        }
        Some(doc)
    }
}

/// The active layer if it is an adjustment and its settings are on show, not
/// its mask.
pub fn on_show(app: &PhotogonApp) -> Option<LayerId> {
    let tab = app.tab()?;
    let layer = tab.doc.active_layer()?;
    let own = matches!(layer.props.kind, LayerKind::Adjustment(_));
    (own && tab.mask_of != Some(layer.id)).then_some(layer.id)
}

/// Puts new settings into the layer, as part of one undo step.
pub fn change(app: &mut PhotogonApp, id: LayerId, to: Adjustment) {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let Some(LayerKind::Adjustment(now)) = tab.doc.layer(id).map(|l| &l.props.kind) else {
        return;
    };
    if **now == to {
        return;
    }
    if tab.gesture_start().is_none() {
        app.layer_panel.adjusting.previous = Some((**now).clone());
        tab.begin_gesture(&format!("Modify {} Layer", kinds::title(&to)));
    }
    if let Some(LayerKind::Adjustment(a)) = tab.doc.layer_mut(id).map(|l| &mut l.props.kind) {
        **a = to;
    }
}

fn tabs(app: &mut PhotogonApp, ui: &mut Ui, id: LayerId, a: &Adjustment) -> bool {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return false;
    };
    let masked = tab.doc.layer(id).is_some_and(|l| l.mask.is_some());
    let on_mask = masked && tab.mask_of == Some(id);
    ui.horizontal(|ui| {
        let picture = icons::adjustment_of(a);
        if icons::prim_button(ui, picture, kinds::title(a), !on_mask, 26.0).clicked() {
            tab.mask_of = None;
        }
        ui.add_enabled_ui(masked, |ui| {
            if icons::button(ui, Icon::Mask, "Masks", on_mask, 26.0).clicked() {
                tab.paint_mask(id);
            }
        });
        ui.strong(if on_mask { "Masks" } else { kinds::title(a) });
    });
    ui.separator();
    on_mask
}

/// Draws the panel if the active layer is an adjustment. False if it is not.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui) -> bool {
    let Some(tab) = app.tab() else {
        return false;
    };
    let Some(layer) = tab.doc.active_layer() else {
        return false;
    };
    let LayerKind::Adjustment(a) = &layer.props.kind else {
        return false;
    };
    let (id, mut settings, tab_id) = (layer.id, (**a).clone(), tab.id);
    app.layer_panel.adjusting.turn_to(tab_id, id);
    if tabs(app, ui, id, &settings) {
        layer_props::mask(app, ui);
        return true;
    }
    let mut state = std::mem::take(&mut app.layer_panel.adjusting);
    let counted = matches!(
        settings,
        Adjustment::Levels(_)
            | Adjustment::Curves(_)
            | Adjustment::Threshold { .. }
            | Adjustment::BrightnessContrast { .. }
    );
    let histogram = counted
        .then(|| {
            state.counts.poll();
            let tab = app.tab()?;
            let key = (
                tab.id,
                tab.history.state(),
                tab.history.applied(),
                Counted::Below(id),
            );
            state.counts.counts(ui.ctx(), &tab.doc, key).cloned()
        })
        .flatten();
    if state.session.wants_picture()
        && let Some(tab) = app.tab()
    {
        let colors = tab.colors();
        state.session.show_picture(&tab.doc.only_below(id), &colors);
    }
    if let Some(tab) = app.tab() {
        state.session.is_in(&tab.doc.info.mode);
    }
    let mut changed = adjust_new::version(ui, &mut settings);
    changed |= adjust::controls(ui, &mut settings, histogram.as_ref(), &mut state.session);
    changed |= adjust_load::answer_load(app.picker.as_mut(), &mut state.session, &mut settings);
    super::auto_options::sync(app, &mut state.session);
    app.layer_panel.adjusting = state;
    if changed {
        change(app, id, settings);
    }
    true
}

/// Whether Properties shows an adjustment, and so has a foot of buttons.
pub fn has_foot(app: &PhotogonApp) -> bool {
    app.tab().is_some_and(|t| {
        let on_mask = t.mask_of.is_some() && t.mask_of == t.doc.active;
        let layer = t.doc.active_layer();
        layer.is_some_and(|l| {
            matches!(l.props.kind, LayerKind::Adjustment(_)) && !(on_mask && l.mask.is_some())
        })
    })
}

/// The buttons that stay at the foot of the panel while the settings above
/// them scroll: clip, view previous state, reset, visibility and delete.
pub fn foot(app: &mut PhotogonApp, ui: &mut Ui) {
    let layer = app.tab().and_then(|t| t.doc.active_layer());
    let Some((id, LayerKind::Adjustment(now))) = layer.map(|l| (l.id, l.props.kind.clone())) else {
        return;
    };
    buttons(app, ui, id, &now);
}

fn buttons(app: &mut PhotogonApp, ui: &mut Ui, id: LayerId, now: &Adjustment) {
    const SIDE: f32 = 26.0;
    let Some(layer) = app.tab().and_then(|t| t.doc.layer(id)) else {
        return;
    };
    let (clipped, visible) = (layer.props.clipped, layer.props.visible);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
        let ctx = ui.ctx().clone();
        if icons::button(ui, Icon::Trash, "Delete this adjustment layer", false, SIDE).clicked() {
            app.run(&ctx, C::DeleteLayer);
        }
        let eye = if visible { Icon::Eye } else { Icon::EyeOff };
        if icons::button(ui, eye, "Toggle layer visibility", false, SIDE).clicked()
            && let Some(tab) = app.tab_mut()
        {
            tab.edit("Layer Visibility", |doc| {
                if let Some(l) = doc.layer_mut(id) {
                    l.props.visible = !visible;
                }
            });
        }
        let tip = "Reset to adjustment defaults";
        if icons::prim_button(ui, icons::RESET, tip, false, SIDE).clicked()
            && let Some(start) = kinds::starting(now, app.foreground, app.background)
        {
            app.layer_panel.adjusting.session.point = None;
            change(app, id, start);
        }
        previous(app, ui, SIDE);
        let tip = if clipped {
            "This adjustment affects the layer below. Click to affect all layers below"
        } else {
            "This adjustment affects all layers below. Click to clip to the layer below"
        };
        ui.add_enabled_ui(C::ToggleClipping.enabled(app), |ui| {
            if icons::prim_button(ui, icons::CLIP, tip, clipped, SIDE).clicked() {
                app.run(&ctx, C::ToggleClipping);
            }
        });
    });
}

fn previous(app: &mut PhotogonApp, ui: &mut Ui, side: f32) {
    let state = &mut app.layer_panel.adjusting;
    let tip = "View previous state: hold this button, or the \\ key";
    ui.add_enabled_ui(state.previous.is_some(), |ui| {
        let response = icons::prim_button(ui, icons::BEFORE, tip, state.pressed, side);
        state.pressed = response.is_pointer_button_down_on();
    });
}

/// Whether the \ key now shows the previous state instead of the mask.
pub fn owns_backslash(app: &mut PhotogonApp, ctx: &egui::Context) -> bool {
    let owns = on_show(app).is_some() && app.layer_panel.adjusting.previous.is_some();
    app.layer_panel.adjusting.key = owns && ctx.input(|i| i.key_down(Key::Backslash));
    owns
}
