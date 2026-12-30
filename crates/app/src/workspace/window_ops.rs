//! Opening, closing and tidying the extra panes and windows.

use super::windows::{Other, Split, ViewWindow};
use crate::app::PhotogonApp;
use crate::canvas::cache::Cache;

impl PhotogonApp {
    /// A picture other than the front one that could go in a second pane.
    pub fn other_tab_for_split(&self) -> Option<u64> {
        let here = self.tab()?.id;
        let n = self.tabs.len();
        (1..n)
            .map(|step| &self.tabs[(self.current + step) % n])
            .find(|t| t.id != here && !t.detached)
            .map(|t| t.id)
    }

    /// Puts another open picture beside this one.
    pub fn tile_with_other(&mut self, side_by_side: bool) {
        let (Some(other), Some(here)) = (self.other_tab_for_split(), self.tab().map(|t| t.id))
        else {
            return;
        };
        self.workspace.windows.split = Some(Split {
            side_by_side,
            other: Other::Tab(other),
            view: crate::canvas::view::View::new(1, 1),
            cache: Cache::default(),
            previous: here,
        });
    }

    /// Shows the front picture a second time, with a zoom of its own.
    pub fn split_same_picture(&mut self, side_by_side: bool) {
        let Some(tab) = self.tab() else { return };
        let mut view = tab.view;
        view.fit_pending = false;
        self.workspace.windows.split = Some(Split {
            side_by_side,
            other: Other::Mirror,
            view,
            cache: Cache::default(),
            previous: tab.id,
        });
    }

    pub fn end_split(&mut self) {
        self.workspace.windows.split = None;
    }

    /// Opens a window that shows the front picture and follows its edits.
    pub fn open_view_window(&mut self) {
        let Some((tab, mut view)) = self.tab().map(|t| (t.id, t.view)) else {
            return;
        };
        view.fit_pending = false;
        let w = &mut self.workspace.windows;
        w.next_view += 1;
        w.views.push(ViewWindow {
            id: w.next_view,
            tab,
            view,
            cache: Cache::default(),
        });
    }

    /// Moves a tab into a window of its own.
    pub fn detach_tab(&mut self, index: usize) {
        if index >= self.tabs.len() || self.tabs[index].detached {
            return;
        }
        if index == self.current {
            self.end_sessions();
        }
        self.tabs[index].detached = true;
        self.tabs[index].view.fit_pending = true;
        if self.workspace.windows.split.as_ref().is_some_and(|s| {
            s.other == Other::Tab(self.tabs[index].id)
                || (s.other == Other::Mirror && index == self.current)
        }) {
            self.end_split();
        }
    }

    pub fn dock_tab(&mut self, index: usize) {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.detached = false;
            tab.view.fit_pending = true;
        }
    }

    /// Run every frame: drops panes and windows whose picture has gone, keeps
    /// the second pane off the front picture, and ends a split when the front
    /// tab moves into its own window.
    pub fn tidy_windows(&mut self) {
        let info: Vec<(u64, bool)> = self.tabs.iter().map(|t| (t.id, t.detached)).collect();
        let front = self.tab().map(|t| (t.id, t.detached));
        let w = &mut self.workspace.windows;
        w.views.retain(|v| info.iter().any(|&(id, _)| id == v.tab));
        let Some((front, front_detached)) = front else {
            w.split = None;
            return;
        };
        let Some(split) = w.split.as_mut() else {
            return;
        };
        if front_detached {
            w.split = None;
            return;
        }
        if let Other::Tab(other) = split.other {
            let usable = |id: u64| info.iter().any(|&(i, detached)| i == id && !detached);
            if !usable(other) {
                w.split = None;
                return;
            }
            // Chosen from the tab strip: the picture that was in front moves
            // to the second pane.
            if other == front {
                if split.previous != front && usable(split.previous) {
                    split.other = Other::Tab(split.previous);
                } else {
                    w.split = None;
                    return;
                }
            }
        }
        if split.other == Other::Mirror && split.previous != front {
            w.split = None;
            return;
        }
        split.previous = front;
    }
}
