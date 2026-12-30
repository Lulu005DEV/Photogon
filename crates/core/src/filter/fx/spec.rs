//! What a table-driven filter says about itself: its name, where it sits in
//! the menus, and one entry per setting. The menu, the dialog and the command
//! search are all built from this, so a filter needs no interface code.

pub use super::group::Group;

/// How a setting is edited. Values are stored as plain numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ctl {
    Float(f32, f32),
    /// A slider that spends more of its length on small values.
    Log(f32, f32),
    Int(i32, i32),
    /// Degrees, -180 to 180.
    Angle,
    Check,
    /// The stored value is the index of the chosen name.
    Choice(&'static [&'static str]),
    /// A random seed; the dialog offers a "New seed" button.
    Seed,
    /// One whole number in a grid of boxes (a matrix); neighbouring cells
    /// share a grid, five to a row.
    Cell(i32, i32),
    /// One colour takes three settings in a row (red, green, blue, each 0 to
    /// 1); the dialog shows a single colour button for the first of them.
    Rgb(u8),
}

#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub label: &'static str,
    pub ctl: Ctl,
    pub default: f32,
}

impl Param {
    pub const fn float(label: &'static str, low: f32, high: f32, default: f32) -> Self {
        Self {
            label,
            ctl: Ctl::Float(low, high),
            default,
        }
    }

    pub const fn log(label: &'static str, low: f32, high: f32, default: f32) -> Self {
        Self {
            label,
            ctl: Ctl::Log(low, high),
            default,
        }
    }

    pub const fn int(label: &'static str, low: i32, high: i32, default: i32) -> Self {
        Self {
            label,
            ctl: Ctl::Int(low, high),
            default: default as f32,
        }
    }

    pub const fn angle(label: &'static str, default: f32) -> Self {
        Self {
            label,
            ctl: Ctl::Angle,
            default,
        }
    }

    pub const fn check(label: &'static str, on: bool) -> Self {
        Self {
            label,
            ctl: Ctl::Check,
            default: if on { 1.0 } else { 0.0 },
        }
    }

    pub const fn choice(label: &'static str, names: &'static [&'static str], first: u8) -> Self {
        Self {
            label,
            ctl: Ctl::Choice(names),
            default: first as f32,
        }
    }

    pub const fn cell(label: &'static str, low: i32, high: i32, default: i32) -> Self {
        Self {
            label,
            ctl: Ctl::Cell(low, high),
            default: default as f32,
        }
    }

    /// The red part of a colour; the next two settings must be `green` and
    /// `blue`.
    pub const fn red(label: &'static str, v: f32) -> Self {
        Self {
            label,
            ctl: Ctl::Rgb(0),
            default: v,
        }
    }

    pub const fn green(v: f32) -> Self {
        Self {
            label: "",
            ctl: Ctl::Rgb(1),
            default: v,
        }
    }

    pub const fn blue(v: f32) -> Self {
        Self {
            label: "",
            ctl: Ctl::Rgb(2),
            default: v,
        }
    }

    pub const fn seed(label: &'static str) -> Self {
        Self {
            label,
            ctl: Ctl::Seed,
            default: 1.0,
        }
    }

    /// The value forced into what the control allows.
    pub fn clamp(&self, v: f32) -> f32 {
        match self.ctl {
            Ctl::Float(lo, hi) | Ctl::Log(lo, hi) => v.clamp(lo, hi),
            Ctl::Int(lo, hi) => v.round().clamp(lo as f32, hi as f32),
            Ctl::Angle => v.clamp(-180.0, 180.0),
            Ctl::Check => f32::from(v >= 0.5),
            Ctl::Choice(names) => v.round().clamp(0.0, names.len().saturating_sub(1) as f32),
            Ctl::Seed => v.round().clamp(0.0, 99_999.0),
            Ctl::Cell(lo, hi) => v.round().clamp(lo as f32, hi as f32),
            Ctl::Rgb(_) => v.clamp(0.0, 1.0),
        }
    }
}

/// How far a result pixel can draw from its neighbours, in pixels.
#[derive(Clone, Copy, Debug)]
pub enum Reach {
    /// Each pixel depends only on itself (and its position).
    Own,
    Fixed(i32),
    /// Setting `index` times `scale`, rounded up.
    Setting(usize, f32),
    /// The larger of two settings, the same way.
    Larger(usize, usize, f32),
    /// Any pixel can come from anywhere in the layer.
    Whole,
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub name: &'static str,
    pub group: Group,
    pub params: &'static [Param],
    pub reach: Reach,
    /// The result can spread into transparent pixels around the layer.
    pub spreads: bool,
    /// Shown in the menu name and the tooltip when the filter is a reduced
    /// version of Photoshop's.
    pub basic: bool,
    /// Makes new pixels: it fills the whole canvas even on an empty layer.
    pub fills: bool,
    /// The first two colours start as the foreground and background colours.
    pub palette: bool,
    /// Runs from the menu with its starting settings, without a window. They
    /// can still be changed where the filter is a smart filter.
    pub instant: bool,
    /// Part of the Filter Gallery. In the Filter menu only where Preferences
    /// ask for it.
    pub gallery: bool,
    pub tip: &'static str,
}

impl Spec {
    pub const fn new(name: &'static str, group: Group, params: &'static [Param]) -> Self {
        Self {
            name,
            group,
            params,
            reach: Reach::Own,
            spreads: false,
            basic: false,
            fills: false,
            palette: false,
            instant: false,
            gallery: false,
            tip: "",
        }
    }

    pub const fn reach(mut self, reach: Reach) -> Self {
        self.reach = reach;
        self
    }

    pub const fn spreads(mut self) -> Self {
        self.spreads = true;
        self
    }

    pub const fn basic(mut self) -> Self {
        self.basic = true;
        self
    }

    pub const fn fills(mut self) -> Self {
        self.fills = true;
        self
    }

    pub const fn palette(mut self) -> Self {
        self.palette = true;
        self
    }

    pub const fn instant(mut self) -> Self {
        self.instant = true;
        self
    }

    pub const fn gallery(mut self) -> Self {
        self.gallery = true;
        self
    }

    pub const fn tip(mut self, tip: &'static str) -> Self {
        self.tip = tip;
        self
    }

    /// The menu label: the name, "(basic)" when reduced, and an ellipsis when
    /// there is a dialog.
    pub fn label(&self) -> String {
        let basic = if self.basic { " (basic)" } else { "" };
        let dots = if self.params.is_empty() || self.instant {
            ""
        } else {
            "…"
        };
        format!("{}{basic}{dots}", self.name)
    }
}
