//! Drawing the colour samplers, ruler, notes and counts on the canvas.

use egui::{Align2, Color32, FontId, Painter, Pos2, Stroke, pos2, vec2};

use super::Tool;
use super::marking::centres;
use crate::app::PhotogonApp;
use crate::canvas::view::View;

const NOTE: Color32 = Color32::from_rgb(250, 214, 80);
const COUNT: Color32 = Color32::from_rgb(235, 80, 70);
const RULER: Color32 = Color32::from_rgb(90, 220, 150);

/// Text with a dark outline so it can be read on any picture.
fn label(painter: &Painter, at: Pos2, anchor: Align2, text: &str) {
    let font = FontId::proportional(11.0);
    for d in [
        vec2(1.0, 0.0),
        vec2(-1.0, 0.0),
        vec2(0.0, 1.0),
        vec2(0.0, -1.0),
    ] {
        painter.text(
            at + d,
            anchor,
            text,
            font.clone(),
            Color32::from_black_alpha(200),
        );
    }
    painter.text(at, anchor, text, font, Color32::WHITE);
}

fn ring(painter: &Painter, at: Pos2, radius: f32, colour: Color32) {
    painter.circle_stroke(
        at,
        radius + 1.0,
        Stroke::new(1.0, Color32::from_black_alpha(190)),
    );
    painter.circle_stroke(at, radius, Stroke::new(1.5, colour));
}

pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let Some(tab) = app.tab() else {
        return;
    };
    let marks = &tab.doc.extras.marks;
    let to_screen = |p: (f32, f32)| view.to_screen(pos2(p.0, p.1));
    for (i, at) in centres(&marks.samplers).into_iter().enumerate() {
        let c = to_screen(at);
        ring(painter, c, 6.0, Color32::WHITE);
        painter.line_segment(
            [c - vec2(9.0, 0.0), c + vec2(9.0, 0.0)],
            Stroke::new(1.0, Color32::WHITE),
        );
        painter.line_segment(
            [c - vec2(0.0, 9.0), c + vec2(0.0, 9.0)],
            Stroke::new(1.0, Color32::WHITE),
        );
        label(
            painter,
            c + vec2(8.0, 6.0),
            Align2::LEFT_TOP,
            &(i + 1).to_string(),
        );
    }
    for (i, at) in centres(&marks.counts).into_iter().enumerate() {
        let c = to_screen(at);
        painter.circle_filled(c, 8.0, COUNT);
        painter.circle_stroke(c, 8.0, Stroke::new(1.0, Color32::WHITE));
        painter.text(
            c,
            Align2::CENTER_CENTER,
            (i + 1).to_string(),
            FontId::proportional(10.0),
            Color32::WHITE,
        );
    }
    let notes = app.settings.guides.shows(|s| s.notes) || app.tools.current == Tool::Note;
    for note in marks.notes.iter().filter(|_| notes) {
        let c = to_screen((note.at.0 as f32 + 0.5, note.at.1 as f32 + 0.5));
        let chosen = app.tools.marking.note == Some(note.id);
        let r = egui::Rect::from_center_size(c, vec2(14.0, 12.0));
        painter.rect_filled(r, 2.0, NOTE);
        let edge = if chosen {
            Color32::WHITE
        } else {
            Color32::from_black_alpha(190)
        };
        painter.rect_stroke(r, 2.0, Stroke::new(1.0, edge), egui::StrokeKind::Outside);
        if chosen && !note.text.is_empty() {
            label(
                painter,
                c + vec2(10.0, -6.0),
                Align2::LEFT_BOTTOM,
                &note.text,
            );
        }
    }
    if let Some(r) = marks.ruler {
        let (a, b) = (to_screen(r.from), to_screen(r.to));
        painter.line_segment([a, b], Stroke::new(3.0, Color32::from_black_alpha(160)));
        painter.line_segment([a, b], Stroke::new(1.0, RULER));
        ring(painter, a, 3.0, RULER);
        ring(painter, b, 3.0, RULER);
        let text = format!("{:.1} px  {:.1}\u{b0}", r.length(), r.angle());
        label(
            painter,
            a + (b - a) * 0.5 + vec2(6.0, -6.0),
            Align2::LEFT_BOTTOM,
            &text,
        );
    }
}
