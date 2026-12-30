//! Where the panels are. A side of the window has columns, a column has
//! groups, and a group has tabs; a group can also float in a window of its
//! own. Pure data, so it is saved in the settings file and in workspaces and
//! tested without a window.

use serde::{Deserialize, Serialize};

pub(super) use super::layout_parts::lenient;
pub use super::layout_parts::{
    Closed, Column, Floating, Group, MAX_ICONS, MAX_WIDTH, MIN_BODY, MIN_ICONS, MIN_WIDTH, Side,
    Spot,
};
pub use super::panel_id::PanelId;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "super::layout_old::Stored")]
pub struct Layout {
    pub left: Vec<Column>,
    pub right: Vec<Column>,
    pub floats: Vec<Floating>,
    pub closed: Vec<Closed>,
}

impl Default for Layout {
    fn default() -> Self {
        super::presets::essentials()
    }
}

impl Layout {
    pub fn empty() -> Self {
        Self {
            left: Vec::new(),
            right: Vec::new(),
            floats: Vec::new(),
            closed: Vec::new(),
        }
    }

    pub fn columns(&self, side: Side) -> &Vec<Column> {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    pub fn columns_mut(&mut self, side: Side) -> &mut Vec<Column> {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }

    /// Every group with its place.
    pub fn groups(&self) -> Vec<(Spot, &Group)> {
        let mut out = Vec::new();
        for side in [Side::Left, Side::Right] {
            for (column, c) in self.columns(side).iter().enumerate() {
                for (group, g) in c.groups.iter().enumerate() {
                    out.push((
                        Spot::Dock {
                            side,
                            column,
                            group,
                        },
                        g,
                    ));
                }
            }
        }
        let floats = self.floats.iter().enumerate();
        out.extend(floats.map(|(i, f)| (Spot::Float(i), &f.group)));
        out
    }

    pub fn group(&self, spot: Spot) -> Option<&Group> {
        match spot {
            Spot::Dock {
                side,
                column,
                group,
            } => self.columns(side).get(column)?.groups.get(group),
            Spot::Float(i) => self.floats.get(i).map(|f| &f.group),
        }
    }

    pub fn group_mut(&mut self, spot: Spot) -> Option<&mut Group> {
        match spot {
            Spot::Dock {
                side,
                column,
                group,
            } => self
                .columns_mut(side)
                .get_mut(column)?
                .groups
                .get_mut(group),
            Spot::Float(i) => self.floats.get_mut(i).map(|f| &mut f.group),
        }
    }

    /// The group a panel is in, and its place among the tabs.
    pub fn find(&self, id: PanelId) -> Option<(Spot, usize)> {
        self.groups().into_iter().find_map(|(spot, g)| {
            let tab = g.tabs.iter().position(|&t| t == id)?;
            Some((spot, tab))
        })
    }

    /// True if the panel is somewhere on screen, in front or not.
    pub fn is_shown(&self, id: PanelId) -> bool {
        self.find(id).is_some()
    }

    /// True if the group at `spot` is in a column folded to icons.
    pub fn is_icon(&self, spot: Spot) -> bool {
        match spot {
            Spot::Dock { side, column, .. } => {
                self.columns(side).get(column).is_some_and(|c| c.icons)
            }
            Spot::Float(_) => false,
        }
    }

    /// True if the panel's contents can be seen: the front tab of a group
    /// that is neither folded nor in an icon column.
    pub fn is_front(&self, id: PanelId) -> bool {
        self.find(id).is_some_and(|(spot, _)| {
            !self.is_icon(spot)
                && self
                    .group(spot)
                    .is_some_and(|g| !g.collapsed && g.active() == Some(id))
        })
    }
}
