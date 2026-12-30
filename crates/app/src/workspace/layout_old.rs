//! Reading layouts: the ones saved now, and the ones 0.2 saved, which had a
//! flat list of panels stacked in a scrolling column.

use serde::{Deserialize, Deserializer};

use super::layout::{Closed, Column, Floating, Group, Layout, PanelId, Side, Spot, lenient};
use super::presets::{BUILT_IN, built_in};

/// What a settings file can hold: today's columns, or 0.2's `slots`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Stored {
    #[serde(deserialize_with = "lenient")]
    left: Vec<Column>,
    #[serde(deserialize_with = "lenient")]
    right: Vec<Column>,
    #[serde(deserialize_with = "lenient")]
    floats: Vec<Floating>,
    #[serde(deserialize_with = "lenient")]
    closed: Vec<Closed>,
    #[serde(deserialize_with = "lenient")]
    slots: Vec<Slot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Place {
    Right,
    RightBottom,
    Left,
    LeftBottom,
    Float,
}

#[derive(Clone, Debug, Deserialize)]
struct Slot {
    id: PanelId,
    #[serde(default = "right")]
    place: Place,
    #[serde(default = "yes")]
    shown: bool,
    #[serde(default)]
    open: bool,
    #[serde(default)]
    pos: [f32; 2],
    #[serde(default)]
    size: [f32; 2],
}

fn right() -> Place {
    Place::Right
}

fn yes() -> bool {
    true
}

impl From<Stored> for Layout {
    fn from(s: Stored) -> Self {
        if !s.slots.is_empty() {
            return from_slots(&s.slots);
        }
        Self {
            left: s.left,
            right: s.right,
            floats: s.floats,
            closed: s.closed,
        }
    }
}

/// Every panel in a group of its own, in the order it had in 0.2.
fn from_slots(slots: &[Slot]) -> Layout {
    let stack = |places: [Place; 2]| -> Vec<Group> {
        let shown = places
            .into_iter()
            .flat_map(|p| slots.iter().filter(move |s| s.shown && s.place == p));
        shown
            .map(|s| Group {
                collapsed: !s.open,
                ..Group::new(&[s.id], 260.0)
            })
            .collect()
    };
    let column = |groups: Vec<Group>| -> Vec<Column> {
        let wide = Column {
            groups,
            ..Column::default()
        };
        vec![wide]
    };
    let mut layout = Layout {
        left: column(stack([Place::Left, Place::LeftBottom])),
        right: column(stack([Place::Right, Place::RightBottom])),
        floats: slots
            .iter()
            .filter(|s| s.shown && s.place == Place::Float)
            .map(|s| Floating {
                group: Group::new(&[s.id], 260.0),
                pos: s.pos,
                size: s.size,
            })
            .collect(),
        closed: Vec::new(),
    };
    layout.prune();
    let end = layout.right.first().map_or(0, |c| c.groups.len());
    layout.closed = slots
        .iter()
        .filter(|s| !s.shown)
        .map(|s| Closed {
            id: s.id,
            mates: Vec::new(),
            spot: Spot::Dock {
                side: Side::Right,
                column: 0,
                group: end,
            },
            tab: 0,
            group: Group::default(),
            column: None,
            pos: s.pos,
            size: s.size,
        })
        .collect();
    layout
}

/// The panels on screen in 0.2's own workspaces, in order; the last one was
/// fixed at the bottom of the column.
fn shipped(name: &str) -> &'static [PanelId] {
    use PanelId as P;
    match name {
        "Painting" => &[
            P::Colour,
            P::Swatches,
            P::BrushSettings,
            P::Navigator,
            P::Layers,
            P::Channels,
            P::Properties,
            P::History,
        ],
        "Photography" => &[
            P::Histogram,
            P::Info,
            P::Navigator,
            P::Properties,
            P::Layers,
            P::Channels,
            P::History,
        ],
        "Typography" => &[
            P::Character,
            P::Paragraph,
            P::TypeStyles,
            P::Glyphs,
            P::Layers,
            P::Properties,
            P::History,
        ],
        _ => &[
            P::Layers,
            P::Channels,
            P::LayerComps,
            P::Properties,
            P::Character,
            P::Paragraph,
            P::Glyphs,
            P::TypeStyles,
            P::Paths,
            P::BrushSettings,
            P::CloneSource,
            P::Measurements,
            P::Gradients,
            P::Patterns,
            P::Colour,
            P::Swatches,
            P::History,
        ],
    }
}

/// How high the groups at the window's edge were until 0.3.4.
fn heights_before(name: &str) -> [f32; 3] {
    match name {
        "Painting" => [230.0, 270.0, 330.0],
        "Photography" => [190.0, 250.0, 330.0],
        "Typography" => [260.0, 210.0, 330.0],
        _ => [230.0, 230.0, 330.0],
    }
}

/// Gives the groups of a shipped workspace the heights they have now, unless
/// somebody moved a border or a panel.
fn with_new_heights(mut layout: Layout) -> Layout {
    let Some(column) = layout.right.first_mut() else {
        return layout;
    };
    for name in BUILT_IN {
        let now = built_in(name).unwrap_or_default().right;
        let Some(new) = now
            .first()
            .filter(|c| c.groups.len() == column.groups.len())
        else {
            continue;
        };
        let pairs = column.groups.iter().zip(&new.groups);
        let mut same = pairs.zip(heights_before(name));
        if same.all(|((g, n), h)| g.tabs == n.tabs && g.height == h) {
            let pairs = column.groups.iter_mut().zip(&new.groups);
            pairs.for_each(|(g, n)| g.height = n.height);
            break;
        }
    }
    layout
}

/// Reads the layout in use. One that 0.2 shipped and nobody rearranged is
/// replaced by the same workspace as it is now; anything else is kept.
pub fn current<'de, D: Deserializer<'de>>(d: D) -> Result<Layout, D::Error> {
    let stored = Stored::deserialize(d)?;
    let shown: Vec<(PanelId, Place)> = stored
        .slots
        .iter()
        .filter(|s| s.shown)
        .map(|s| (s.id, s.place))
        .collect();
    let untouched = |name: &&&str| {
        let ids = shipped(name);
        let last = ids.len() - 1;
        let place = |i| {
            if i == last {
                Place::RightBottom
            } else {
                Place::Right
            }
        };
        let want = ids.iter().enumerate().map(|(i, &id)| (id, place(i)));
        want.eq(shown.iter().copied())
    };
    let name = BUILT_IN.iter().find(untouched);
    Ok(name
        .and_then(|n| built_in(n))
        .unwrap_or_else(|| with_new_heights(Layout::from(stored))))
}
