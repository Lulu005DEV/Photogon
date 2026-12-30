//! Moving and folding panels in a layout.

use super::layout::{Column, Floating, Group, Layout, PanelId, Side, Spot};

/// What is being moved: one tab, or the whole group a panel is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dragged {
    Tab(PanelId),
    Group(PanelId),
}

impl Dragged {
    pub fn panel(self) -> PanelId {
        match self {
            Self::Tab(id) | Self::Group(id) => id,
        }
    }
}

/// Where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// Into a group, in front of its tab number `tab`.
    Join { spot: Spot, tab: usize },
    /// A group of its own, above group number `group` of a column.
    Between {
        side: Side,
        column: usize,
        group: usize,
    },
    /// A column of its own, before column number `column` of a side.
    Column { side: Side, column: usize },
    /// A window of its own with its top left here.
    Float([f32; 2]),
}

impl Group {
    pub(super) fn remove(&mut self, tab: usize) {
        self.tabs.remove(tab);
        if tab < self.front {
            self.front -= 1;
        }
        self.front = self.front.min(self.tabs.len().saturating_sub(1));
    }

    pub(super) fn insert(&mut self, at: usize, tabs: Vec<PanelId>, front: Option<PanelId>) {
        let at = at.min(self.tabs.len());
        self.tabs.splice(at..at, tabs);
        if let Some(i) = self.tabs.iter().position(|&t| Some(t) == front) {
            self.front = i;
        }
    }
}

impl Layout {
    /// Drops the groups, columns and windows that have nothing in them.
    pub(super) fn prune(&mut self) {
        for side in [Side::Left, Side::Right] {
            let columns = self.columns_mut(side);
            for c in columns.iter_mut() {
                c.groups.retain(|g| !g.tabs.is_empty());
            }
            columns.retain(|c| !c.groups.is_empty());
        }
        self.floats.retain(|f| !f.group.tabs.is_empty());
    }

    pub fn place(&mut self, what: Dragged, target: Target) {
        let id = what.panel();
        let Some((from, tab)) = self.find(id) else {
            return;
        };
        let width = match from {
            Spot::Dock { side, column, .. } => self.columns(side)[column].width,
            Spot::Float(i) => self.floats[i].size[0],
        };
        let size = match from {
            Spot::Float(i) => self.floats[i].size,
            Spot::Dock { .. } => id.float_size(),
        };
        let Some(source) = self.group_mut(from) else {
            return;
        };
        let whole = matches!(what, Dragged::Group(_)) || source.tabs.len() == 1;
        if whole && matches!(target, Target::Join { spot, .. } if spot == from) {
            return;
        }
        // The emptied group stays until the end, so places keep their numbers.
        let mut carried = if whole {
            std::mem::take(source)
        } else {
            source.remove(tab);
            Group::new(&[id], source.height)
        };
        match target {
            Target::Join { spot, tab: at } => {
                let at = if spot == from && tab < at { at - 1 } else { at };
                let front = carried.active();
                if let Some(g) = self.group_mut(spot) {
                    g.insert(at, carried.tabs, front);
                }
            }
            Target::Between {
                side,
                column,
                group,
            } => match self.columns_mut(side).get_mut(column) {
                Some(c) => c.groups.insert(group.min(c.groups.len()), carried),
                None => self.add_column(side, column, width, carried),
            },
            Target::Column { side, column } => self.add_column(side, column, width, carried),
            Target::Float(pos) => {
                carried.collapsed &= matches!(from, Spot::Float(_));
                self.floats.push(Floating {
                    group: carried,
                    pos,
                    size,
                });
            }
        }
        self.prune();
    }

    fn add_column(&mut self, side: Side, at: usize, width: f32, group: Group) {
        let columns = self.columns_mut(side);
        columns.insert(
            at.min(columns.len()),
            Column {
                width: width.clamp(super::layout::MIN_WIDTH, super::layout::MAX_WIDTH),
                groups: vec![group],
                ..Column::default()
            },
        );
    }

    /// Folds a group to its tabs, or opens it again.
    pub fn toggle_collapsed(&mut self, id: PanelId) {
        if let Some((spot, _)) = self.find(id)
            && let Some(g) = self.group_mut(spot)
        {
            g.collapsed = !g.collapsed;
        }
    }

    /// Folds the column a panel is in to icons, or opens it again.
    pub fn toggle_icons(&mut self, id: PanelId) {
        if let Some((Spot::Dock { side, column, .. }, _)) = self.find(id) {
            let c = &mut self.columns_mut(side)[column];
            c.icons = !c.icons;
        }
    }
}
