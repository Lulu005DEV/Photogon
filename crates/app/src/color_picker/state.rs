//! The open Color Picker, kept in the interface's memory so that any color
//! box, however deep in a panel or dialog, can open it and be written to.

use std::sync::Arc;

use egui::{Context, Id, Pos2, TextureHandle};
use photogon_core::Rgba8;
use photogon_core::cms::{Press, PrintColors};

use super::shade::{Axis, Shade};

/// What stays the same from one opening to the next.
#[derive(Clone, Copy, Default)]
pub struct Kept {
    pub axis: Axis,
    /// The list of more numbers shows Lab instead of inks.
    pub lab: bool,
    pub web_only: bool,
    pub at: Option<Pos2>,
}

/// A picture drawn for some state of the picker; redrawn when `key` changes.
#[derive(Clone)]
pub struct Drawn {
    pub key: String,
    pub texture: TextureHandle,
}

#[derive(Clone)]
pub struct Open {
    /// The color box this was opened from.
    pub owner: Id,
    pub title: String,
    pub with_alpha: bool,
    pub shade: Shade,
    pub old: Rgba8,
    pub kept: Kept,
    /// Counts changes, and which of them the color box has been given.
    changes: u64,
    given: u64,
    /// The last pass in which the color box was on screen.
    seen: u64,
    /// OK or Cancel was pressed; it goes once the box has the last color.
    pub closing: bool,
    pub hex: Option<String>,
    /// The inks as they were typed, for the color they made.
    pub inks: Option<([f32; 4], Rgba8)>,
    pub print: Option<Arc<PrintColors>>,
    /// The press of a CMYK picture.
    pub press: Option<Arc<Press>>,
    /// The first pass has been drawn.
    pub begun: bool,
    /// Something was half done when it opened, such as text being typed.
    /// That is not the picker's to take back.
    pub interrupts: bool,
    pub field: Option<Drawn>,
    pub strip: Option<Drawn>,
    pub note: String,
    /// Its own list is open, which lies over it.
    pub listing: bool,
}

fn key() -> Id {
    Id::unique("photogon-color-picker")
}

fn kept_key() -> Id {
    Id::unique("photogon-color-picker-kept")
}

impl Open {
    /// Marks the color as changed, so the color box takes it.
    pub fn touch(&mut self) {
        if self.kept.web_only {
            self.shade.snap_to_web();
        }
        self.changes += 1;
        self.hex = None;
    }

    /// Takes a whole color, keeping the opacity.
    pub fn take(&mut self, c: Rgba8) {
        if c[..3] != self.shade.color()[..3] {
            self.shade.set(c);
            self.touch();
        }
    }

    /// Goes back to the color it was opened with.
    pub fn undo(&mut self) {
        self.shade = Shade::new(self.old);
        self.changes += 1;
        self.hex = None;
    }

    /// True once there is nothing left to do for the color box, or it is gone.
    pub fn finished(&self, ctx: &Context) -> bool {
        let gone = ctx.cumulative_pass_nr() > self.seen + 3;
        gone || (self.closing && self.given == self.changes)
    }
}

pub fn load(ctx: &Context) -> Option<Open> {
    ctx.data(|d| d.get_temp::<Option<Open>>(key())).flatten()
}

pub fn store(ctx: &Context, open: Option<Open>) {
    if let Some(o) = &open {
        ctx.data_mut(|d| d.insert_temp(kept_key(), o.kept));
    }
    ctx.data_mut(|d| d.insert_temp(key(), open));
}

/// True while the Color Picker is on screen.
pub fn is_open(ctx: &Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<Option<Open>>(key())
            .is_some_and(|open| open.is_some())
    })
}

/// Opens the picker for the color box `owner`.
pub fn open(ctx: &Context, owner: Id, title: &str, color: Rgba8, with_alpha: bool) {
    let kept = ctx
        .data(|d| d.get_temp::<Kept>(kept_key()))
        .unwrap_or_default();
    let color = if with_alpha {
        color
    } else {
        [color[0], color[1], color[2], 255]
    };
    let state = Open {
        owner,
        title: title.to_owned(),
        with_alpha,
        shade: Shade::new(color),
        old: color,
        kept,
        changes: 0,
        given: 0,
        seen: ctx.cumulative_pass_nr(),
        closing: false,
        hex: None,
        inks: None,
        print: None,
        press: None,
        begun: false,
        interrupts: false,
        field: None,
        strip: None,
        note: String::new(),
        listing: false,
    };
    store(ctx, Some(state));
}

/// The same for something just made in a gesture that is still open: Cancel
/// takes that back too.
pub fn open_for_new(ctx: &Context, owner: Id, title: &str, color: Rgba8) {
    open(ctx, owner, title, color, false);
    if let Some(mut state) = load(ctx) {
        state.begun = true;
        store(ctx, Some(state));
    }
}

/// Called by a color box every time it is drawn: gives it the picker's color
/// if it changed since last time. True if `color` was written.
pub fn deliver(ctx: &Context, owner: Id, color: &mut Rgba8) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let slot = d.get_temp_mut_or_default::<Option<Open>>(key());
        let Some(open) = slot.as_mut().filter(|o| o.owner == owner) else {
            return false;
        };
        open.seen = pass;
        if open.given == open.changes {
            return false;
        }
        open.given = open.changes;
        let new = open.shade.color();
        let changed = *color != new;
        *color = new;
        changed
    })
}
