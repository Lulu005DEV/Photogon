//! Quick Compare: the picture as it was opened against the picture as it is
//! now. "As opened" means the state when the file was opened or created, not
//! a chosen history step. The two lie at the same place and zoom, on the two
//! sides of a divider or one at a time. Editing is paused while it is on,
//! because a stroke on one side of a divider would be confusing.

mod bar;
mod draw;

pub use bar::show as bar;
pub use draw::{draw, input};

use photogon_core::Document;

use super::cache::Cache;

/// Set on a tab's number to name the cache of its "before" picture, so the
/// renderer can tell the two apart.
pub const BIT: u64 = 1 << 63;

/// How the two pictures are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    /// Before on the left of the divider, after on the right.
    #[default]
    LeftRight,
    /// Before above the divider, after below.
    TopBottom,
    /// One of the two at a time.
    Single,
}

pub struct Compare {
    pub tab: u64,
    pub layout: Layout,
    /// Single View: whether the picture as it was opened is on show.
    pub before: bool,
    /// Where the divider sits, 0 (all "after") to 1 (all "before").
    pub split: f32,
    pub cache: Cache,
}

/// Whether both pictures cover the same canvas, so that a divider makes sense.
pub fn same_canvas(before: &Document, now: &Document) -> bool {
    (before.width, before.height) == (now.width, now.height)
}

/// Whether one side of a divider would differ from the other all over.
fn alike(before: &Document, now: &Document) -> bool {
    same_canvas(before, now)
        && before.depth == now.depth
        && before.info.mode == now.info.mode
        && before.info.icc == now.info.icc
}

impl Compare {
    /// Starts with a divider, or in Single View when the canvas, the color
    /// mode, the bit depth or the profile has changed since the opening.
    pub fn new(tab: u64, before: &Document, now: &Document) -> Self {
        let layout = if alike(before, now) {
            Layout::LeftRight
        } else {
            Layout::Single
        };
        Self {
            tab,
            layout,
            before: true,
            split: 0.5,
            cache: Cache::default(),
        }
    }

    /// The renderer's name for the "before" picture of this tab.
    pub fn renderer_id(&self) -> u64 {
        self.tab | BIT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_canvas_starts_in_single_view() {
        let a = Document::new(40, 30, None);
        let b = Document::new(30, 40, None);
        assert_eq!(Compare::new(1, &a, &a).layout, Layout::LeftRight);
        assert_eq!(Compare::new(1, &a, &b).layout, Layout::Single);
        let mut c = a.clone();
        c.depth = photogon_core::depth::Depth::Sixteen;
        assert_eq!(Compare::new(1, &a, &c).layout, Layout::Single);
        assert!(same_canvas(&a, &c));
    }
}
