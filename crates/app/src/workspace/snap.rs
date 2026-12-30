//! Pulling pointer positions onto guides, the grid and the other lines.

use photogon_core::IRect;
use photogon_core::snap::{AlignLine, Grid, Hit, SnapTo, Targets};

use crate::canvas::view::View;
use crate::session::Tab;
use crate::settings::GuideSettings;
use crate::tools::{Phase, Pointer, Tool};

/// How near, in screen points, a position must be to be pulled in.
pub const REACH: f32 = 8.0;

/// What the Move tool is carrying, and what it may line up with.
pub struct Moving {
    pub rect: IRect,
    pub targets: Targets,
    pub others: Vec<IRect>,
}

#[derive(PartialEq)]
struct Key {
    tab: u64,
    state: u64,
    size: (u32, u32),
    to: SnapTo,
    grid: Grid,
}

#[derive(Default)]
pub struct State {
    key: Option<Key>,
    targets: Targets,
    /// Lines that caught the pointer: (is it vertical, where), for drawing.
    pub caught: Vec<(bool, f32)>,
    /// Smart guide lines found while moving.
    pub smart: Vec<AlignLine>,
    /// Set while the Move tool is dragging.
    pub moving: Option<Moving>,
}

/// Tools that place or move something snap. The Move tool snaps what it is
/// carrying instead (see `moving`); the rest place nothing at all.
pub fn snaps(tool: Tool) -> bool {
    !matches!(
        tool,
        Tool::Hand | Tool::Zoom | Tool::RotateView | Tool::Eyedropper | Tool::Move
    )
}

impl State {
    fn refresh(&mut self, tab: &Tab, settings: &GuideSettings) {
        let key = Key {
            tab: tab.id,
            state: tab.history.state(),
            size: (tab.doc.width, tab.doc.height),
            to: settings.active(),
            grid: settings.grid,
        };
        if self.key.as_ref() != Some(&key) {
            self.targets = Targets::gather(&tab.doc, key.to, key.grid, &[]);
            self.key = Some(key);
        }
    }

    pub fn clear(&mut self) {
        self.caught.clear();
        self.smart.clear();
    }

    /// The pointer pulled onto the nearest line. With Ctrl held a drag is a
    /// Move (or a Pen shortcut), which has its own rules, so it is left alone.
    pub fn pull(
        &mut self,
        tab: &Tab,
        settings: &GuideSettings,
        view: View,
        snaps: bool,
        mut p: Pointer,
    ) -> Pointer {
        if p.phase == Phase::Release {
            self.clear();
        }
        if p.ctrl || !snaps || !settings.snap {
            return p;
        }
        self.refresh(tab, settings);
        if self.targets.is_empty() {
            return p;
        }
        let snapped = self.targets.point((p.x, p.y), REACH / view.scale());
        (p.x, p.y) = (snapped.x, snapped.y);
        if p.phase != Phase::Release {
            self.caught.clear();
            self.caught.extend(snapped.on_x.map(|h: Hit| (true, h.0)));
            self.caught.extend(snapped.on_y.map(|h: Hit| (false, h.0)));
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_that_places_something_snaps_and_five_do_not() {
        let left: Vec<Tool> = Tool::ALL.iter().copied().filter(|&t| !snaps(t)).collect();
        assert_eq!(
            left,
            vec![
                Tool::Move,
                Tool::Eyedropper,
                Tool::Hand,
                Tool::RotateView,
                Tool::Zoom
            ]
        );
        assert!(Tool::ALL.len() > 50, "the check covers the whole tool list");
    }
}
