//! Clicks and drags on the picture while an adjustment is being set up: the
//! eyedroppers of Levels and Curves, the on-image tool, and the color Replace
//! Color looks for.

use egui::{CursorIcon, Pos2, Response, Ui};
use photogon_core::adjust::on_image::hold;
use photogon_core::adjust::{Adjustment, dropper, hue_limits};
use photogon_core::composite::render;
use photogon_core::{Document, IRect, LayerId};

use super::view::View;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, Effect};
use crate::panels::adjust_session::{Grab, Pick, Session};
use crate::panels::adjusting;

/// The color of the square around a pixel, before the adjustment.
fn color(doc: &Document, layer: Option<LayerId>, at: Pos2, side: i32) -> Option<[f32; 3]> {
    let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
    let area = IRect::new(x - side / 2, y - side / 2, side, side).intersect(doc.canvas());
    if !doc.canvas().contains(x, y) {
        return None;
    }
    let pixels = match layer.and_then(|id| doc.layer(id)) {
        Some(l) => l.read_canvas(area),
        None => render(doc, area),
    };
    let mut sum = [0.0f32; 4];
    for p in &pixels {
        (0..3).for_each(|i| sum[i] += p[i] * p[3]);
        sum[3] += p[3];
    }
    (sum[3] > 0.0).then(|| [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]])
}

fn cursor(a: &Adjustment, s: &Session) -> CursorIcon {
    match (s.pick, a) {
        (Some(Pick::Hand), Adjustment::Curves(_)) => CursorIcon::ResizeVertical,
        (Some(Pick::Hand), _) => CursorIcon::ResizeHorizontal,
        _ => CursorIcon::Crosshair,
    }
}

/// What the pointer does to `a`. True when it changed.
fn act(a: &mut Adjustment, s: &mut Session, ui: &Ui, at: Pos2, rgb: Option<[f32; 3]>) -> bool {
    let (pressed, down, ctrl) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.modifiers.command,
        )
    });
    let before = a.clone();
    let bytes = |c: [f32; 3]| c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    match s.pick {
        Some(Pick::Tone(tone)) => {
            if let (true, Some(c)) = (pressed, rgb) {
                match a {
                    Adjustment::Levels(all) => dropper::levels_dropper(all, tone, bytes(c)),
                    Adjustment::Curves(all) => dropper::curves_dropper(all, tone, bytes(c)),
                    _ => {}
                }
                s.point = None;
            }
        }
        Some(Pick::Balance) => {
            if let (true, Some(c), Adjustment::ColorVibrance(v)) = (pressed, rgb, &mut *a) {
                v.balance(c);
            }
        }
        Some(Pick::Range(reach)) => {
            if let (true, Some([r, g, b]), Adjustment::HueSaturation { limits, .. }) =
                (pressed, rgb, &mut *a)
                && s.channel > 0
            {
                let (h, saturation, _) = photogon_core::color::rgb_to_hsl(r, g, b);
                if saturation > 0.0 {
                    let old = hue_limits::of(limits, s.channel - 1);
                    let new = hue_limits::picked(old, h * 360.0, reach);
                    hue_limits::set(limits, s.channel - 1, new);
                }
            }
        }
        Some(Pick::Hand) => {
            s.under = rgb;
            if let (true, Some(c)) = (pressed, rgb) {
                s.grab = hold(a, s.channel, c).map(|hold| Grab { hold, from: at });
                if let Some(channel) = s.grab.as_ref().and_then(|g| g.hold.channel()) {
                    s.show_channel(channel);
                }
            }
        }
        None => {
            if let (true, Some(c), Adjustment::ReplaceColor(r)) = (down, rgb, &mut *a) {
                let [red, green, blue] = bytes(c);
                r.sample = [red, green, blue, 255];
            }
        }
    }
    if !down {
        s.grab = None;
    }
    if let Some(g) = &s.grab {
        let by = at - g.from;
        *a = g.hold.drag(by.x, -by.y, ctrl);
        s.point = g.hold.point();
    }
    *a != before
}

fn wanted(a: &Adjustment, s: &Session) -> bool {
    s.pick.is_some() || matches!(a, Adjustment::ReplaceColor(_))
}

/// Handles the pointer. True when it belongs to an adjustment, so the current
/// tool leaves it alone.
pub fn input(app: &mut PhotogonApp, ui: &Ui, response: &Response, view: View) -> bool {
    let at = ui.input(|i| i.pointer.interact_pos());
    let over = response.hovered() || response.is_pointer_button_down_on();
    let side = app.tools.options.sample_size.max(1);
    if let Some(Dialog::Range(d)) = &mut app.dialog {
        let doc = app.tabs.get(app.current).map(|t| &t.doc);
        let (Some(at), Some(doc), true) = (at, doc, over) else {
            return false;
        };
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        let (pressed, held) = ui.input(|i| (i.pointer.primary_pressed(), i.modifiers));
        if pressed && let Some(c) = color(doc, None, view.to_doc(at), side) {
            d.pick(c, held.shift, held.alt);
        }
        return true;
    }
    if app.dialog.is_some() {
        let Some(Dialog::Effect(d)) = &mut app.dialog else {
            return false;
        };
        let Effect::Adjust(a) = &mut d.effect else {
            // A click on the picture aims the filter's own preview.
            let Some(at) = at.filter(|_| over) else {
                return false;
            };
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            // A quick click goes down and up again in one frame.
            if ui.input(|i| i.pointer.primary_down() || i.pointer.primary_pressed()) {
                let p = view.to_doc(at);
                d.pane.aim(p.x, p.y);
            }
            return true;
        };
        let base = app.preview.as_ref().map(|p| &p.base);
        let (Some(at), Some(base), true) = (at, base, over && wanted(a, &d.session)) else {
            d.session.under = None;
            return false;
        };
        let rgb = color(base, base.active, view.to_doc(at), side);
        ui.ctx().set_cursor_icon(cursor(a, &d.session));
        if act(a, &mut d.session, ui, at, rgb) {
            d.changed();
        }
        return true;
    }
    let Some(id) = adjusting::on_show(app) else {
        return false;
    };
    let kind = app.tab().and_then(|t| t.doc.layer(id));
    let Some(photogon_core::LayerKind::Adjustment(a)) = kind.map(|l| &l.props.kind) else {
        return false;
    };
    let mut a = (**a).clone();
    let session = &mut app.layer_panel.adjusting.session;
    let (Some(at), true) = (at, over && session.pick.is_some()) else {
        session.under = None;
        return false;
    };
    let mut session = std::mem::take(session);
    let below = app.tab().map(|t| t.doc.only_below(id));
    let rgb = below.and_then(|doc| color(&doc, None, view.to_doc(at), side));
    ui.ctx().set_cursor_icon(cursor(&a, &session));
    let changed = act(&mut a, &mut session, ui, at, rgb);
    app.layer_panel.adjusting.session = session;
    if changed {
        adjusting::change(app, id, a);
    }
    true
}
