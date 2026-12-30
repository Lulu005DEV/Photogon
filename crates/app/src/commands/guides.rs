//! Rulers, guides, the grid and snapping.

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, GuideLayout, NewGuideDialog};
use crate::settings::GuideSettings;
use photogon_core::doc::Guide;
use photogon_core::transform::transform_bounds_whole;

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let idle = !app.jobs.is_busy() && app.transform.is_none();
    match command {
        C::NewGuide | C::NewGuideLayout => idle && app.tab().is_some(),
        C::GuidesFromShape => idle && app.tab().is_some_and(|t| t.doc.active.is_some()),
        C::ClearGuides => {
            idle && app
                .tab()
                .is_some_and(|t| !t.doc.extras.marks.guides.is_empty())
        }
        // Switches that belong to the interface work with or without a picture.
        _ => true,
    }
}

/// Whether a switch is on, for the check mark in the menu. `None` for the
/// commands that are not switches.
pub fn is_on(command: Command, s: &GuideSettings) -> Option<bool> {
    use Command as C;
    Some(match command {
        C::ViewRulers => s.rulers,
        C::ViewGuides => s.show_guides,
        C::LockGuides => s.lock_guides,
        C::ViewGrid => s.show_grid,
        C::SnapOn => s.snap,
        C::SnapGuides => s.snap_to.guides,
        C::SnapGrid => s.snap_to.grid,
        C::SnapLayers => s.snap_to.layers,
        C::SnapSlices => s.snap_to.slices,
        C::SnapBounds => s.snap_to.bounds,
        C::SmartGuides => s.smart_guides,
        C::ViewExtras => s.extras,
        C::ShowLayerEdges => s.show.layer_edges,
        C::ShowSelectionEdges => s.show.selection_edges,
        C::ShowTargetPath => s.show.target_path,
        C::ShowNotes => s.show.notes,
        C::ShowSlices => s.show.slices,
        C::ShowPixelGrid => s.show.pixel_grid,
        _ => return None,
    })
}

impl PhotogonApp {
    pub(super) fn run_guide_command(&mut self, command: Command) {
        use Command as C;
        match command {
            C::NewGuide => self.dialog = Some(Dialog::NewGuide(NewGuideDialog::for_app(self))),
            C::NewGuideLayout => {
                self.dialog = Some(Dialog::GuideLayout(GuideLayout::default()));
            }
            C::GuidesFromShape => self.guides_from_shape(),
            C::ClearGuides => {
                if let Some(tab) = self.tab_mut() {
                    tab.edit("Clear Guides", |doc| doc.extras.marks.guides.clear());
                }
            }
            _ => self.toggle_guide_setting(command),
        }
    }

    fn toggle_guide_setting(&mut self, command: Command) {
        use Command as C;
        let s = &mut self.settings.guides;
        let flip = |v: &mut bool| *v = !*v;
        match command {
            C::ViewRulers => flip(&mut s.rulers),
            C::ViewGuides => flip(&mut s.show_guides),
            C::LockGuides => flip(&mut s.lock_guides),
            C::ViewGrid => flip(&mut s.show_grid),
            C::SnapOn => flip(&mut s.snap),
            C::SnapGuides => flip(&mut s.snap_to.guides),
            C::SnapGrid => flip(&mut s.snap_to.grid),
            C::SnapLayers => flip(&mut s.snap_to.layers),
            C::SnapSlices => flip(&mut s.snap_to.slices),
            C::SnapBounds => flip(&mut s.snap_to.bounds),
            C::SmartGuides => flip(&mut s.smart_guides),
            C::ViewExtras => return flip(&mut s.extras),
            C::ShowLayerEdges => flip(&mut s.show.layer_edges),
            C::ShowSelectionEdges => flip(&mut s.show.selection_edges),
            C::ShowTargetPath => flip(&mut s.show.target_path),
            C::ShowNotes => flip(&mut s.show.notes),
            C::ShowSlices => flip(&mut s.show.slices),
            C::ShowPixelGrid => flip(&mut s.show.pixel_grid),
            _ => {}
        }
        // Something just switched on should also be seen.
        let shown = !matches!(command, C::ViewRulers | C::LockGuides)
            && !matches!(command, C::SnapOn | C::SnapGuides | C::SnapGrid)
            && !matches!(command, C::SnapLayers | C::SnapSlices | C::SnapBounds);
        if shown && is_on(command, s) == Some(true) {
            s.extras = true;
        }
    }

    /// Guides along the four sides of each picked layer.
    fn guides_from_shape(&mut self) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let targets = tab.targets();
        let areas: Vec<_> = targets
            .iter()
            .filter_map(|&id| transform_bounds_whole(&tab.doc, id))
            .collect();
        if areas.is_empty() {
            self.status = "There is nothing on this layer to put guides around.".into();
            return;
        }
        tab.edit("New Guides from Shape", |doc| {
            let marks = &mut doc.extras.marks;
            for a in areas {
                for x in [a.x, a.right()] {
                    marks.add_guide(Guide::vertical(x as f32));
                }
                for y in [a.y, a.bottom()] {
                    marks.add_guide(Guide::horizontal(y as f32));
                }
            }
        });
        let s = &mut self.settings.guides;
        (s.show_guides, s.extras) = (true, true);
    }
}
