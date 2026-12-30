//! Opening and closing panels. A closed panel remembers where it was.

use super::layout::{Closed, Column, Floating, Group, Layout, PanelId, Side, Spot};
use super::layout_ops::{Dragged, Target};

/// The panels that `id` is usually found with.
fn kin(id: PanelId) -> &'static [PanelId] {
    use PanelId as P;
    match id {
        P::Navigator | P::Histogram | P::Info => &[P::Info, P::Navigator, P::Histogram],
        P::CloneSource | P::ToolPresets | P::Brushes | P::BrushSettings => {
            &[P::BrushSettings, P::Brushes, P::CloneSource]
        }
        P::Glyphs | P::TypeStyles | P::Character | P::Paragraph => {
            &[P::Character, P::Paragraph, P::Glyphs, P::TypeStyles]
        }
        P::Styles | P::Shapes => &[P::Patterns, P::Styles, P::Shapes],
        P::Notes | P::LayerComps => &[P::LayerComps, P::Notes],
        _ => &[],
    }
}

impl Layout {
    /// Puts a panel in a window of its own with its top left at `pos`,
    /// opening it if it was closed.
    pub fn float(&mut self, id: PanelId, pos: [f32; 2]) {
        if self.is_shown(id) {
            self.place(Dragged::Tab(id), Target::Float(pos));
        } else {
            self.closed.retain(|c| c.id != id);
            self.floats.push(Floating {
                group: Group::new(&[id], 260.0),
                pos,
                size: id.float_size(),
            });
        }
    }

    /// Brings a panel to the front of its group. A closed one goes back to
    /// where it was; one that was never anywhere joins the panels it belongs
    /// with, or the column of icons.
    pub fn show(&mut self, id: PanelId) {
        if !self.is_shown(id) {
            self.reopen(id);
        }
        if let Some((spot, tab)) = self.find(id)
            && let Some(g) = self.group_mut(spot)
        {
            g.front = tab;
            g.collapsed = false;
        }
    }

    fn place_new(&mut self, id: PanelId) {
        let mate = kin(id).iter().find_map(|&m| self.find(m));
        if let Some(g) = mate.and_then(|(spot, _)| self.group_mut(spot)) {
            g.insert(g.tabs.len(), vec![id], Some(id));
            return;
        }
        let mut columns = self.right.iter_mut().chain(&mut self.left);
        let icons = columns.find(|c| c.icons);
        match icons.filter(|_| id != PanelId::Timeline) {
            Some(column) => column
                .groups
                .push(Group::new(&[id], id.float_size()[1].max(260.0) - 26.0)),
            None => {
                let step = self.floats.len() as f32 * 26.0;
                self.float(id, [220.0 + step, 130.0 + step]);
            }
        }
    }

    fn reopen(&mut self, id: PanelId) {
        let Some(i) = self.closed.iter().position(|c| c.id == id) else {
            return self.place_new(id);
        };
        let was = self.closed.remove(i);
        let mate = was.mates.iter().find_map(|&m| self.find(m));
        if let Some(g) = mate.and_then(|(spot, _)| self.group_mut(spot)) {
            g.insert(was.tab, vec![id], Some(id));
            return;
        }
        let group = Group {
            tabs: vec![id],
            front: 0,
            ..was.group
        };
        match was.spot {
            Spot::Float(_) => self.floats.push(Floating {
                group,
                pos: was.pos,
                size: was.size,
            }),
            Spot::Dock {
                side,
                column,
                group: at,
            } => {
                let columns = self.columns_mut(side);
                if was.column.is_some() || columns.is_empty() {
                    let new = Column {
                        groups: vec![group],
                        ..was.column.unwrap_or_default()
                    };
                    columns.insert(column.min(columns.len()), new);
                    // The others that were in it find it there again.
                    self.share_column((side, column), None);
                } else {
                    let last = columns.len() - 1;
                    let groups = &mut columns[column.min(last)].groups;
                    groups.insert(at.min(groups.len()), group);
                }
            }
        }
    }

    /// Tells the closed panels of a column how it looked, or that it is there.
    fn share_column(&mut self, place: (Side, usize), column: Option<Column>) {
        for c in &mut self.closed {
            let at = match c.spot {
                Spot::Dock { side, column, .. } => (side, column),
                Spot::Float(_) => continue,
            };
            if at == place {
                c.column.clone_from(&column);
            }
        }
    }

    /// Closes a panel and remembers where it was.
    pub fn hide(&mut self, id: PanelId) {
        let Some((spot, tab)) = self.find(id) else {
            return;
        };
        let Some(group) = self.group(spot).cloned() else {
            return;
        };
        // Panels closed before this one that shared its group belong with it.
        let mut mates: Vec<PanelId> = group.tabs.iter().copied().filter(|&t| t != id).collect();
        let earlier = self.closed.iter().filter(|c| c.mates.contains(&id));
        mates.extend(earlier.map(|c| c.id));
        let column = match spot {
            Spot::Dock { side, column, .. } => {
                let c = &self.columns(side)[column];
                (c.groups.len() == 1 && group.tabs.len() == 1).then(|| Column {
                    groups: Vec::new(),
                    ..c.clone()
                })
            }
            Spot::Float(_) => None,
        };
        let (pos, size) = match spot {
            Spot::Float(i) => (self.floats[i].pos, self.floats[i].size),
            Spot::Dock { .. } => ([0.0; 2], [0.0; 2]),
        };
        if let (
            Spot::Dock {
                side, column: at, ..
            },
            Some(c),
        ) = (spot, &column)
        {
            // The column goes. Whichever of its panels opens first brings it back.
            self.share_column((side, at), Some(c.clone()));
        }
        self.closed.retain(|c| c.id != id);
        self.closed.push(Closed {
            id,
            mates,
            spot,
            tab,
            group: Group {
                tabs: Vec::new(),
                front: 0,
                ..group
            },
            column,
            pos,
            size,
        });
        if let Some(g) = self.group_mut(spot) {
            g.remove(tab);
        }
        self.prune();
    }

    /// Closes every panel in the group `id` is in.
    pub fn hide_group(&mut self, id: PanelId) {
        let tabs = self.find(id).and_then(|(spot, _)| self.group(spot));
        for id in tabs.map(|g| g.tabs.clone()).unwrap_or_default() {
            self.hide(id);
        }
    }
}
