//! Opens the flyout of a button when the pointer rests on it, and closes it
//! when the pointer has gone from both. Preferences > Tools turns this off.

use egui::{Context, Id, Pos2, Rect, Response, SetOpenCommand, Ui, pos2};

/// How long the pointer rests before a flyout opens, in seconds.
pub const REST: f64 = 0.3;
/// The same while another flyout is open: going down the strip is quick.
const NEXT: f64 = 0.06;
/// How long the pointer may be elsewhere before the flyout closes.
pub const LEAVE: f64 = 0.35;

/// The button the pointer is on.
#[derive(Clone, Copy)]
struct Over {
    button: Id,
    since: f64,
    /// It has opened its flyout, or was clicked: nothing more until the
    /// pointer comes back.
    done: bool,
}

/// The flyout that a resting pointer opened.
#[derive(Clone, Copy)]
struct Opened {
    button: Id,
    flyout: Rect,
    /// When the pointer left.
    away: Option<f64>,
}

fn over_id() -> Id {
    Id::NULL.with("hover-over")
}

fn opened_id() -> Id {
    Id::NULL.with("hover-opened")
}

/// True where the pointer keeps the flyout open: on the button, on the flyout
/// and between the two.
fn keeps(button: Rect, flyout: Rect, at: Pos2) -> bool {
    let between = Rect::from_min_max(
        pos2(button.right() - 2.0, flyout.top().min(button.top())),
        pos2(flyout.left() + 2.0, flyout.bottom().max(button.bottom())),
    );
    button.expand(2.0).contains(at) || flyout.expand(6.0).contains(at) || between.contains(at)
}

/// Call for every button with a flyout, in every frame. Says when to open or
/// close it.
pub fn watch(ui: &Ui, button: &Response) -> Option<SetOpenCommand> {
    let ctx = ui.ctx();
    let (now, down, at) = ui.input(|i| {
        let p = &i.pointer;
        (i.time, p.any_down(), p.latest_pos())
    });
    let mut command = close(ctx, button, now, at);
    let over = ctx.data(|d| d.get_temp::<Over>(over_id()));
    let mine = over.filter(|o| o.button == button.id);
    if !(button.hovered() && button.enabled()) {
        if mine.is_some() {
            ctx.data_mut(|d| d.remove::<Over>(over_id()));
        }
        return command;
    }
    let mut o = mine.unwrap_or(Over {
        button: button.id,
        since: now,
        done: false,
    });
    let another = ctx.data(|d| d.get_temp::<Opened>(opened_id())).is_some();
    let wait = if another { NEXT } else { REST };
    if button.clicked() || down {
        o.done = true;
    }
    if !o.done {
        if now - o.since >= wait {
            o.done = true;
            command = Some(SetOpenCommand::Bool(true));
            let opened = Opened {
                button: button.id,
                flyout: button.rect,
                away: None,
            };
            ctx.data_mut(|d| d.insert_temp(opened_id(), opened));
        } else {
            ctx.request_repaint_after_secs((wait - (now - o.since)) as f32);
        }
    }
    ctx.data_mut(|d| d.insert_temp(over_id(), o));
    command
}

fn close(ctx: &Context, button: &Response, now: f64, at: Option<Pos2>) -> Option<SetOpenCommand> {
    let mut opened = ctx
        .data(|d| d.get_temp::<Opened>(opened_id()))
        .filter(|o| o.button == button.id)?;
    if at.is_some_and(|p| keeps(button.rect, opened.flyout, p)) {
        opened.away = None;
    } else {
        let since = *opened.away.get_or_insert(now);
        if now - since >= LEAVE {
            forget(ctx, button);
            return Some(SetOpenCommand::Bool(false));
        }
        ctx.request_repaint_after_secs((LEAVE - (now - since)) as f32);
    }
    ctx.data_mut(|d| d.insert_temp(opened_id(), opened));
    None
}

/// Call after the flyout was drawn, with its place, or `None` when it is shut.
pub fn drawn(ctx: &Context, button: &Response, flyout: Option<Rect>) {
    let Some(rect) = flyout else {
        forget(ctx, button);
        return;
    };
    ctx.data_mut(|d| {
        if let Some(mut o) = d.get_temp::<Opened>(opened_id())
            && o.button == button.id
        {
            o.flyout = rect;
            d.insert_temp(opened_id(), o);
        }
    });
}

fn forget(ctx: &Context, button: &Response) {
    ctx.data_mut(|d| {
        if d.get_temp::<Opened>(opened_id())
            .is_some_and(|o| o.button == button.id)
        {
            d.remove::<Opened>(opened_id());
        }
    });
}
