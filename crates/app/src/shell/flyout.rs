//! The flyout of a group of tools. It opens on a right click, on the corner
//! mark, or when the button is held down for a moment; each row shows the
//! tool's icon, its name and its key.

use egui::{
    Align2, Color32, Context, Id, Rect, Response, Role, Sense, TextStyle, Ui, WidgetInfo, pos2,
    vec2,
};

use crate::app::PhotogonApp;
use crate::icons;
use crate::theme;
use crate::tools::{Tool, extra_keys};

/// How long the button is held, with the pointer still, before the flyout opens.
pub const HOLD: f64 = 0.4;
/// How far the pointer may wander during that time, in points.
const WANDER: f32 = 6.0;
const ROW_HEIGHT: f32 = 30.0;
const ICON: f32 = 22.0;
/// Room to the left of the name, where the icon is.
const ICON_COLUMN: f32 = 40.0;

/// The key or keys that choose a tool: its group letter, then any extra key.
pub fn keys(app: &PhotogonApp, tool: Tool) -> String {
    let key = tool.key().map_or("", |k| k.name());
    match extra_keys::key_of(&app.settings, tool) {
        Some(extra) => format!("{key}, {}", extra.name()),
        None => key.to_owned(),
    }
}

/// The tool's name, without "(basic)" where a model does the work.
fn full_name(app: &PhotogonApp, tool: Tool) -> String {
    let name = tool.full_name();
    match crate::models::helps_tool(tool) {
        Some(m) if app.model(m).is_some() => name.replace(" (basic)", ""),
        _ => name,
    }
}

pub fn tip(app: &PhotogonApp, tool: Tool) -> String {
    let key = keys(app, tool);
    if tool.available() {
        format!("{} ({key})", full_name(app, tool))
    } else {
        format!("{} (not built yet)", full_name(app, tool))
    }
}

/// Chooses a tool, and remembers it as the one its group shows.
pub fn choose(app: &mut PhotogonApp, ctx: &egui::Context, tool: Tool) {
    // Choosing another tool says OK to a transform.
    if app.transform.is_some() && !crate::transforming::settle(app, ctx) {
        return;
    }
    app.tools.select(tool);
    if let Some(key) = tool.key() {
        app.tools.last_in_group.insert(key, tool);
    }
}

/// What a button's hold has come to this frame.
#[derive(Clone, Copy)]
pub struct Held {
    /// The hold became long enough on this very frame.
    pub reached: bool,
    /// A hold opened the flyout and the mouse button has not come up yet.
    pub open: bool,
}

fn hold_id(button: &Response) -> Id {
    button.id.with("held-open")
}

/// Watches a button for a press that is held still. The click that ends such a
/// press must not choose the tool, so `open` stays true until the button is up
/// (see [`settle`]).
pub fn track(ui: &Ui, button: &Response) -> Held {
    let ctx = ui.ctx();
    let id = hold_id(button);
    let mut open = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let mut reached = false;
    let (down, start, now, origin, at) = ui.input(|i| {
        let p = &i.pointer;
        (
            p.primary_down(),
            p.press_start_time(),
            i.time,
            p.press_origin(),
            p.latest_pos(),
        )
    });
    if !open && down && button.is_pointer_button_down_on() {
        let still = matches!((origin, at), (Some(o), Some(p)) if o.distance(p) <= WANDER);
        if let (Some(start), true) = (start, still) {
            let held = now - start;
            if held >= HOLD {
                reached = true;
                open = true;
                ctx.data_mut(|d| d.insert_temp(id, true));
            } else {
                ctx.request_repaint_after_secs((HOLD - held) as f32);
            }
        }
    }
    Held { reached, open }
}

/// Forgets a hold once the mouse button is up. Call after the flyout is shown,
/// because a button let go over a row chooses that row.
pub fn settle(ctx: &Context, button: &Response) {
    if !ctx.input(|i| i.pointer.primary_down()) {
        ctx.data_mut(|d| d.remove::<bool>(hold_id(button)));
    }
}

/// True on the frame the mouse button is let go.
pub fn let_go(ui: &Ui) -> bool {
    ui.input(|i| i.pointer.primary_released())
}

/// The width that fits the longest name and key.
fn width_for(app: &PhotogonApp, ui: &Ui, tools: &[Tool]) -> f32 {
    let name = TextStyle::Button.resolve(ui.style());
    let small = egui::FontId::proportional(12.0);
    let widest = tools
        .iter()
        .map(|&t| {
            let painter = ui.painter();
            let a = painter.layout_no_wrap(t.full_name(), name.clone(), Color32::WHITE);
            let b = painter.layout_no_wrap(keys(app, t), small.clone(), Color32::WHITE);
            a.size().x + b.size().x
        })
        .fold(0.0, f32::max);
    ICON_COLUMN + widest + 28.0
}

/// One row: icon, name, key. `pick` is true on the frame a hold is let go, when
/// the row under the pointer is the one chosen.
fn row(
    ui: &mut Ui,
    (tool, full): (Tool, &str),
    key: &str,
    on: bool,
    tip: &str,
    width: f32,
    pick: bool,
) -> bool {
    let enabled = ui.is_enabled();
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
    let name = tool.label();
    response
        .widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, format!("{name} {key}")));
    let under = enabled && ui.rect_contains_pointer(rect);
    if ui.is_rect_visible(rect) {
        let fill = if on {
            theme::accent_deep()
        } else if under {
            theme::hover()
        } else {
            Color32::TRANSPARENT
        };
        let ink = match (enabled, on) {
            (false, _) => theme::text_dim().gamma_multiply(0.45),
            (true, true) => theme::text_strong(),
            (true, false) => theme::text(),
        };
        let text = TextStyle::Button.resolve(ui.style());
        let small = egui::FontId::proportional(12.0);
        let painter = ui.painter();
        painter.rect_filled(rect, 4.0, fill);
        let icon = Rect::from_center_size(
            pos2(rect.left() + ICON_COLUMN / 2.0, rect.center().y),
            vec2(ICON, ICON),
        );
        icons::paint(painter, icon, tool.icon(), ink);
        let left = pos2(rect.left() + ICON_COLUMN, rect.center().y);
        painter.text(left, Align2::LEFT_CENTER, full, text, ink);
        let right = pos2(rect.right() - 8.0, rect.center().y);
        painter.text(right, Align2::RIGHT_CENTER, key, small, theme::text_dim());
    }
    let hit = response.clicked() || (pick && under);
    response.on_disabled_hover_text(tip);
    hit
}

/// The rows of a flyout.
pub fn rows(app: &mut PhotogonApp, ui: &mut Ui, tools: &[Tool], pick: bool) {
    let width = width_for(app, ui, tools);
    for &tool in tools {
        let key = keys(app, tool);
        let on = app.tools.current == tool;
        let usable = tool.available();
        let (tip, full) = (tip(app, tool), full_name(app, tool));
        let hit = ui
            .add_enabled_ui(usable, |ui| {
                row(ui, (tool, &full), &key, on, &tip, width, pick)
            })
            .inner;
        if hit {
            choose(app, ui.ctx(), tool);
            ui.close();
        }
    }
}
