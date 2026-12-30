//! Selected pixels float after the Move tool moves them, as in Photoshop:
//! moving them again brings back what they covered. A float is filed under
//! the history state its move made, so it only carries on while nothing else
//! has changed the document; undoing a move finds the float before it.

use photogon_core::LayerId;
use photogon_core::select::Floating;

use crate::session::Tab;

/// Floats kept per tab; older ones are forgotten.
const KEEP: usize = 8;

#[derive(Default)]
pub struct Floats {
    /// Floats left by moves, each with the history state the move made.
    kept: Vec<(u64, Floating)>,
    /// The pixels the Move tool's current drag is carrying.
    pub dragging: Option<Floating>,
}

/// The pixels to move: the float left by the last move when nothing has
/// changed since, otherwise freshly lifted. A copy (Alt) always lifts anew,
/// which puts the float down where it is.
pub fn take(tab: &Tab, id: LayerId, copy: bool) -> Option<Floating> {
    let state = tab.history.state();
    let kept = tab.floats.kept.iter().rev();
    match kept
        .filter(|_| !copy)
        .find(|(s, f)| *s == state && f.layer == id)
    {
        Some((_, float)) => Some(float.clone()),
        None => Floating::lift(&tab.doc, id, copy),
    }
}

/// Files `float` under the state the move has just made.
pub fn keep(tab: &mut Tab, float: Floating) {
    let state = tab.history.state();
    let kept = &mut tab.floats.kept;
    kept.retain(|(s, _)| *s != state);
    kept.push((state, float));
    if kept.len() > KEEP {
        kept.remove(0);
    }
}

/// An arrow key with the Move tool and a selection: moves the selected
/// pixels of layer `id`, not the layer. False if there is nothing to move.
pub fn nudge(tab: &mut Tab, id: LayerId, by: (i32, i32)) -> bool {
    let Some(float) = take(tab, id, false) else {
        return false;
    };
    let Some(moved) = float.placed(&tab.doc, by) else {
        return false;
    };
    tab.edit("Nudge", |doc| *doc = moved);
    keep(tab, float.moved(by));
    true
}
