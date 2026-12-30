//! What a layout is made of: groups of tabs, columns, floating groups, and
//! notes about closed panels.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

use super::panel_id::PanelId;

pub const MIN_WIDTH: f32 = 200.0;
pub const MAX_WIDTH: f32 = 640.0;
pub const MIN_ICONS: f32 = 36.0;
pub const MAX_ICONS: f32 = 200.0;
/// The lowest a group's contents can be made, in points.
pub const MIN_BODY: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

/// Panels that share one place, one of them in front.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    #[serde(deserialize_with = "lenient")]
    pub tabs: Vec<PanelId>,
    /// Which tab is in front.
    pub front: usize,
    /// Folded to just the tabs.
    pub collapsed: bool,
    /// The height the contents would like, in points. A column shares its
    /// room out in these proportions.
    pub height: f32,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            front: 0,
            collapsed: false,
            height: 260.0,
        }
    }
}

impl Group {
    pub fn new(tabs: &[PanelId], height: f32) -> Self {
        Self {
            tabs: tabs.to_vec(),
            height,
            ..Self::default()
        }
    }

    pub fn active(&self) -> Option<PanelId> {
        self.tabs.get(self.front).or(self.tabs.last()).copied()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Column {
    pub width: f32,
    /// The width of the icon strip; names appear when there is room.
    pub icon_width: f32,
    /// Folded to icons.
    pub icons: bool,
    #[serde(deserialize_with = "lenient")]
    pub groups: Vec<Group>,
}

impl Default for Column {
    fn default() -> Self {
        Self {
            width: 290.0,
            icon_width: 130.0,
            icons: false,
            groups: Vec::new(),
        }
    }
}

/// A group in a window of its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Floating {
    pub group: Group,
    pub pos: [f32; 2],
    pub size: [f32; 2],
}

/// Where a group is. Column 0 of a side is the one at the window's edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Spot {
    Dock {
        side: Side,
        column: usize,
        group: usize,
    },
    Float(usize),
}

/// A panel that was closed, and where it goes when it is opened again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Closed {
    pub id: PanelId,
    /// The panels it shared a group with.
    #[serde(default, deserialize_with = "lenient")]
    pub mates: Vec<PanelId>,
    pub spot: Spot,
    /// Its place among the tabs.
    #[serde(default)]
    pub tab: usize,
    /// What its group was like, if it was alone in it.
    #[serde(default)]
    pub group: Group,
    /// What its column was like, if the column went with it.
    #[serde(default)]
    pub column: Option<Column>,
    #[serde(default)]
    pub pos: [f32; 2],
    #[serde(default)]
    pub size: [f32; 2],
}

/// A settings file from another version may name panels this one does not
/// have; those are dropped instead of making the whole file unreadable.
pub(super) fn lenient<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let raw = Vec::<serde_json::Value>::deserialize(d)?;
    let read = |v| serde_json::from_value(v).ok();
    Ok(raw.into_iter().filter_map(read).collect())
}
