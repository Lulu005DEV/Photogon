//! Linking, aligning, distributing, locking and the layer clipboard.

use photogon_core::doc::{Align, Distribute};
use photogon_core::select;

use super::Command;
use crate::app::PhotogonApp;

fn align_of(command: Command) -> Option<Align> {
    use Command as C;
    Some(match command {
        C::AlignLeft => Align::Left,
        C::AlignHCenter => Align::HCenter,
        C::AlignRight => Align::Right,
        C::AlignTop => Align::Top,
        C::AlignVCenter => Align::VCenter,
        C::AlignBottom => Align::Bottom,
        _ => return None,
    })
}

fn distribute_of(command: Command) -> Option<Distribute> {
    use Command as C;
    Some(match command {
        C::DistributeHCenters => Distribute::HCenters,
        C::DistributeVCenters => Distribute::VCenters,
        C::DistributeHSpacing => Distribute::HSpacing,
        C::DistributeVSpacing => Distribute::VSpacing,
        _ => return None,
    })
}

impl PhotogonApp {
    pub(super) fn run_arrange_command(&mut self, command: Command) {
        use Command as C;
        let clip = self.layer_clip.clone();
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let targets = tab.targets();
        if let Some(how) = align_of(command) {
            // With a selection, layers line up with it instead of each other.
            let reference = select::bounds(&tab.doc);
            tab.edit("Align Layers", |doc| {
                doc.align_layers(&targets, how, reference)
            });
            return;
        }
        if let Some(how) = distribute_of(command) {
            tab.edit("Distribute Layers", |doc| {
                doc.distribute_layers(&targets, how)
            });
            return;
        }
        match command {
            C::LinkLayers => {
                tab.edit("Link Layers", |doc| doc.link_layers(&targets));
            }
            C::UnlinkLayers => {
                tab.edit("Unlink Layers", |doc| doc.unlink_layers(&targets));
            }
            C::LockTransparency | C::LockPixels | C::LockPosition | C::LockAll => {
                self.toggle_lock(command);
            }
            C::SelectAllLayers => {
                // Every layer but the Background, as in Photoshop.
                let rows = tab.doc.rows();
                let mut all: Vec<_> = rows.iter().map(|r| r.id).collect();
                if all.len() > 1 {
                    all.retain(|&id| !tab.doc.is_background(id));
                }
                if tab.doc.active.is_none_or(|id| !all.contains(&id)) {
                    tab.doc.active = all.first().copied();
                }
                tab.chosen = all;
            }
            C::CopyLayers => {
                let copied = tab.doc.copy_layers(&targets);
                self.layer_clip = copied;
            }
            C::PasteLayers => {
                if let Some(clip) = clip {
                    tab.edit("Paste Layers", |doc| doc.paste_layers(&clip));
                }
            }
            _ => {}
        }
    }

    /// Switches one kind of lock on for every selected layer, or off when all
    /// of them already have it.
    fn toggle_lock(&mut self, command: Command) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let targets = tab.targets();
        let flag = |l: &photogon_core::doc::Locks| match command {
            Command::LockTransparency => l.transparency,
            Command::LockPixels => l.pixels,
            Command::LockPosition => l.position,
            _ => l.all(),
        };
        let all_on = targets
            .iter()
            .filter_map(|&id| tab.doc.layer(id))
            .all(|l| flag(&l.props.locks));
        tab.edit("Layer Lock", |doc| {
            for &id in &targets {
                let Some(layer) = doc.layer_mut(id) else {
                    continue;
                };
                let locks = &mut layer.props.locks;
                match command {
                    Command::LockTransparency => locks.transparency = !all_on,
                    Command::LockPixels => locks.pixels = !all_on,
                    Command::LockPosition => locks.position = !all_on,
                    _ => locks.set_all(!all_on),
                }
            }
        });
    }
}

/// Availability of the commands above.
pub(super) fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let Some(tab) = app.tab() else {
        return false;
    };
    let count = tab.targets().len();
    match command {
        C::AlignLeft
        | C::AlignHCenter
        | C::AlignRight
        | C::AlignTop
        | C::AlignVCenter
        | C::AlignBottom => count > 1 || (count == 1 && tab.doc.selection.is_some()),
        C::DistributeHCenters
        | C::DistributeVCenters
        | C::DistributeHSpacing
        | C::DistributeVSpacing => count > 2,
        C::LinkLayers => count > 1,
        C::UnlinkLayers => tab
            .targets()
            .iter()
            .any(|&id| tab.doc.layer(id).is_some_and(|l| l.props.link != 0)),
        C::PasteLayers => app.layer_clip.is_some(),
        _ => count > 0,
    }
}
