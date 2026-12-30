//! The small box of numbers beside the pointer while something is drawn,
//! moved, turned or resized.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Ui, Vec2, pos2, vec2};
use photogon_core::units::Unit;

use crate::app::PhotogonApp;
use crate::settings::view::ReadoutSpot;
use crate::theme;
use crate::tools::Tool;
use crate::transforming::{Grip, Mode, Session};

const LINE: f32 = 16.0;

/// Lengths on the picture, in the unit of the rulers.
struct Lengths {
    unit: Unit,
    dpi: f64,
}

impl Lengths {
    fn text(&self, name: &str, pixels: f32) -> String {
        let short = self.unit.short();
        if self.unit == Unit::Pixels {
            // No "-0" for a hair to the left.
            let whole = pixels.round() as i64;
            return format!("{name}: {whole} {short}");
        }
        let value = f64::from(pixels) * self.unit.per_pixel(self.dpi);
        format!("{name}: {value:.2} {short}")
    }

    fn size(&self, w: f32, h: f32) -> Vec<String> {
        vec![self.text("W", w.abs()), self.text("H", h.abs())]
    }

    fn step(&self, by: Vec2) -> Vec<String> {
        vec![self.text("ΔX", by.x), self.text("ΔY", by.y)]
    }
}

fn angle(degrees: f32) -> Vec<String> {
    // Rounded first, so that a hair under nothing is not "-0.0".
    let tenth = (degrees * 10.0).round() / 10.0 + 0.0;
    vec![format!("Angle: {tenth:.1}°")]
}

fn transforming(s: &Session, by: &Lengths, pointer: Pos2) -> Option<Vec<String>> {
    let drag = s.drag.as_ref()?;
    let (now, was) = (s.params, drag.start.params);
    Some(match drag.grip {
        Grip::Move if s.mode == Mode::Free => by.step(now.center - was.center),
        Grip::Rotate => angle(now.angle.to_degrees()),
        Grip::Scale(..) => vec![
            format!("W: {:.1}%", now.scale.x * 100.0),
            format!("H: {:.1}%", now.scale.y * 100.0),
        ],
        Grip::Pivot => return None,
        _ => by.step((pointer - drag.from).round()),
    })
}

fn cropping(app: &PhotogonApp, by: &Lengths) -> Option<Vec<String>> {
    let c = app.tools.crop.filter(|_| app.tools.pressed)?;
    if c.is_resizing() {
        return Some(by.size(c.rect.width().round(), c.rect.height().round()));
    }
    c.is_turning().then(|| angle(c.angle.to_degrees()))
}

/// What there is to say about the drag under way.
pub fn lines(app: &PhotogonApp) -> Option<Vec<String>> {
    let tab = app.tab()?;
    let by = &Lengths {
        unit: app.settings.guides.ruler_unit,
        dpi: f64::from(tab.doc.info.dpi),
    };
    let t = &app.tools;
    let last = pos2(t.last_at.0, t.last_at.1);
    let gone = (last - pos2(t.anchor.0, t.anchor.1)).round();
    if let Some(s) = &app.transform {
        let at = t.hover.map_or(last, |(x, y)| pos2(x, y));
        return transforming(s, by, at);
    }
    if !t.pressed {
        return None;
    }
    if t.current == Tool::Move || t.temp_move {
        let (x, y) = t.moved;
        return (t.moved != (0, 0)).then(|| by.step(vec2(x as f32, y as f32)));
    }
    if let Some(drag) = &t.select {
        let r = drag.rect;
        return if drag.is_new() {
            (!r.is_empty()).then(|| by.size(r.w as f32, r.h as f32))
        } else {
            (gone != Vec2::ZERO).then(|| by.step(gone))
        };
    }
    if let Some((w, h)) = t.drawn {
        return Some(by.size(w, h));
    }
    cropping(app, by)
}

/// The numbers in a dark box whose corner nearest to `at` is `gap` away.
pub fn paint(painter: &Painter, at: Pos2, gap: Vec2, spot: ReadoutSpot, lines: &[String]) {
    let away = match spot {
        ReadoutSpot::Never => return,
        ReadoutSpot::TopLeft => vec2(-1.0, -1.0),
        ReadoutSpot::TopRight => vec2(1.0, -1.0),
        ReadoutSpot::BottomLeft => vec2(-1.0, 1.0),
        ReadoutSpot::BottomRight => vec2(1.0, 1.0),
    };
    let galleys: Vec<_> = lines
        .iter()
        .map(|l| painter.layout_no_wrap(l.clone(), FontId::proportional(12.5), theme::text()))
        .collect();
    let widest = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let size = vec2(widest + 16.0, 10.0 + LINE * lines.len() as f32);
    let near = at + away * gap;
    let align = |v: f32| {
        if v < 0.0 {
            egui::Align::Max
        } else {
            egui::Align::Min
        }
    };
    let place = Align2([align(away.x), align(away.y)]).anchor_size(near, size);
    let clip = painter.clip_rect();
    let min = place.min.clamp(clip.min, (clip.max - size).max(clip.min));
    let rect = Rect::from_min_size(min, size);
    painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(40, 42, 47, 225));
    for (i, galley) in galleys.into_iter().enumerate() {
        let at = min + vec2(8.0, 5.0 + LINE * i as f32);
        painter.galley(at, galley, theme::text());
    }
}

pub fn draw(app: &PhotogonApp, ui: &Ui, painter: &Painter) {
    let Some(at) = ui.input(|i| i.pointer.latest_pos()) else {
        return;
    };
    if let Some(lines) = lines(app) {
        paint(
            painter,
            at,
            vec2(16.0, 12.0),
            app.settings.view.readout,
            &lines,
        );
    }
}
