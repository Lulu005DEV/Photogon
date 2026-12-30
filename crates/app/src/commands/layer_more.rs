//! Picking and arranging layers from the keyboard, stepping through blend
//! modes, and matting.

use egui::Context;
use photogon_core::{LayerId, LayerKind};

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, Makes, NewLayer, Tidy};
use crate::session::Tab;
use crate::workspace::layout::PanelId;

/// The layers the picking keys walk through, top first: those listed in the
/// panel that are switched on.
fn walk(tab: &Tab) -> Vec<LayerId> {
    let rows = tab.doc.rows().into_iter().map(|r| r.id);
    rows.filter(|&id| tab.doc.is_shown(id)).collect()
}

/// The next listed layer up or down from `from`, round the end.
fn next(tab: &Tab, from: LayerId, up: bool) -> Option<LayerId> {
    let list = walk(tab);
    let count = list.len();
    let Some(at) = list.iter().position(|&id| id == from) else {
        return if up { list.first() } else { list.last() }.copied();
    };
    let to = if up { at + count - 1 } else { at + 1 };
    list.get(to % count).copied()
}

pub(super) fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let Some(tab) = app.tab() else {
        return false;
    };
    let targets = tab.targets();
    let layer = tab.doc.active_layer();
    let background = layer.is_some_and(|l| l.is_background());
    match command {
        C::NewGroupDialog | C::FindLayers | C::TidyLayers => true,
        C::IsolateLayers => layer.is_some() || app.layer_panel.filter.only.is_some(),
        C::GroupFromLayers => targets.iter().any(|&id| !tab.doc.is_background(id)),
        C::BringToFront | C::SendToBack => targets.iter().any(|&id| !tab.doc.is_background(id)),
        C::ReverseLayers => {
            let parent = targets.first().map(|&id| tab.doc.parent_of(id));
            targets.len() > 1
                && targets
                    .iter()
                    .all(|&id| !tab.doc.is_background(id) && Some(tab.doc.parent_of(id)) == parent)
        }
        C::SelectLinked => layer.is_some_and(|l| l.props.link != 0),
        C::RenameLayer => layer.is_some() && !background,
        C::Defringe | C::RemoveBlackMatte | C::RemoveWhiteMatte => layer.is_some_and(|l| {
            matches!(l.props.kind, LayerKind::Raster) && !background && !l.props.locks.pixels
        }),
        C::SmartViaCopy => layer.is_some_and(|l| tab.doc.is_smart(l.id)),
        _ => layer.is_some(),
    }
}

impl PhotogonApp {
    pub(super) fn run_layer_more(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        match command {
            C::BlendNext | C::BlendPrevious => return self.step_blend(command == C::BlendNext),
            C::NewGroupDialog => {
                let dialog = NewLayer::group(self, Makes::Group);
                self.dialog = Some(Dialog::NewLayer(dialog));
                return;
            }
            C::GroupFromLayers => {
                let dialog = NewLayer::group(self, Makes::GroupOfLayers);
                self.dialog = Some(Dialog::NewLayer(dialog));
                return;
            }
            C::Defringe => {
                self.dialog = Some(Dialog::Defringe { width: 1 });
                return;
            }
            C::RemoveBlackMatte | C::RemoveWhiteMatte => {
                let white = command == C::RemoveWhiteMatte;
                let matte = if white { [255; 4] } else { [0, 0, 0, 255] };
                let targets = self.tab().map(|t| t.targets()).unwrap_or_default();
                self.edit_job(ctx, command.label(), move |doc| {
                    targets
                        .iter()
                        .fold(false, |done, &id| doc.remove_matte(id, matte) | done)
                });
                return;
            }
            C::RenameLayer => {
                let layer = self.tab().and_then(|t| t.doc.active_layer());
                let renaming = layer.map(|l| (l.id, l.props.name.clone()));
                self.open_panel(PanelId::Layers);
                self.layer_panel.renaming = renaming;
                return;
            }
            C::FindLayers => {
                self.open_panel(PanelId::Layers);
                self.layer_panel.filter.wanted = true;
                return;
            }
            C::IsolateLayers => {
                self.open_panel(PanelId::Layers);
                let picked = self.tab().map(|t| t.targets());
                let only = &mut self.layer_panel.filter.only;
                *only = if only.is_some() { None } else { picked };
                return;
            }
            C::TidyLayers => {
                if let Some(tab) = self.tab() {
                    self.dialog = Some(Dialog::Tidy(Tidy::new(&tab.doc)));
                }
                return;
            }
            C::DeselectLayers => {
                if let Some(tab) = self.tab_mut() {
                    tab.finish_gesture();
                    tab.doc.active = None;
                    tab.chosen.clear();
                    tab.mask_of = None;
                }
                return;
            }
            _ => {}
        }
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let targets = tab.targets();
        let Some(active) = tab.doc.active else {
            return;
        };
        match command {
            C::BringToFront | C::SendToBack => {
                let front = command == C::BringToFront;
                tab.edit(command.label(), |doc| doc.to_end(&targets, front));
            }
            C::ReverseLayers => {
                tab.edit("Reverse Layers", |doc| doc.reverse_layers(&targets));
            }
            C::SelectLinked => tab.chosen = tab.doc.with_links(&targets),
            C::HideLayers => {
                let on = !tab.doc.active_layer().is_some_and(|l| l.props.visible);
                tab.edit("Layer Visibility", |doc| {
                    for id in targets {
                        if let Some(l) = doc.layer_mut(id) {
                            l.props.visible = on;
                        }
                    }
                });
            }
            C::SmartViaCopy => {
                tab.edit(command.label(), |doc| doc.smart_via_copy(active));
            }
            _ => pick(tab, command, active),
        }
    }
}

/// Alt+[ and ] and the like: moves or extends what is picked.
fn pick(tab: &mut Tab, command: Command, active: LayerId) {
    use Command as C;
    let to = match command {
        C::SelectAbove | C::AddAbove => next(tab, active, true),
        C::SelectBelow | C::AddBelow => next(tab, active, false),
        C::SelectTop => walk(tab).first().copied(),
        _ => walk(tab).last().copied(),
    };
    let Some(to) = to else {
        return;
    };
    let mut chosen = Vec::new();
    if matches!(command, C::AddAbove | C::AddBelow) {
        chosen = tab.targets();
    }
    if !chosen.contains(&to) {
        chosen.push(to);
    }
    (tab.chosen, tab.doc.active) = (chosen, Some(to));
}
