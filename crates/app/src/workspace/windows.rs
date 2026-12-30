//! More than one place to look at pictures: a second pane beside the canvas,
//! extra windows that show a picture without taking it over, and tabs that
//! live in a window of their own.

use crate::canvas::cache::Cache;
use crate::canvas::view::View;

/// Marks the renderer's name for the second view inside a split, and for the
/// extra view windows, so results find their way back to the right cache.
/// (Quick Compare uses the top bit.)
pub const MIRROR_BIT: u64 = 1 << 62;
pub const VIEW_BASE: u64 = 1 << 61;

/// What the second pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Other {
    /// A different open picture, with its own zoom and position.
    Tab(u64),
    /// The same picture again, with a zoom and position of its own.
    Mirror,
}

pub struct Split {
    /// Panes side by side (true) or one above the other.
    pub side_by_side: bool,
    pub other: Other,
    /// Zoom and position of the second view of the same picture.
    pub view: View,
    pub cache: Cache,
    /// The tab that was in front a moment ago, so choosing the picture in the
    /// second pane from the tab strip swaps the two.
    pub previous: u64,
}

impl Split {
    pub fn mirror_id(tab: u64) -> u64 {
        tab | MIRROR_BIT
    }
}

/// A window that shows a picture and can be zoomed and panned, but not
/// edited. Edits made in the main window show up in it as they happen.
pub struct ViewWindow {
    pub id: u64,
    pub tab: u64,
    pub view: View,
    pub cache: Cache,
}

impl ViewWindow {
    pub fn render_id(&self) -> u64 {
        VIEW_BASE | self.id
    }
}

#[derive(Default)]
pub struct Windows {
    pub split: Option<Split>,
    pub views: Vec<ViewWindow>,
    pub next_view: u64,
    /// True while the canvas is being drawn in a tab's own window, where
    /// the tab is the front one.
    pub in_own_window: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_renderer_names_never_collide_with_a_tab_or_each_other() {
        let tab = 5;
        let names = [
            tab,
            Split::mirror_id(tab),
            VIEW_BASE | 1,
            VIEW_BASE | 2,
            tab | (1 << 63),
        ];
        let mut sorted = names.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len());
    }
}
