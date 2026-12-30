//! The sheet round the picture: what is cut off, and the marks for cutting.

use pdf_writer::{Content, Rect};

use crate::io::PdfPage;

/// Points between the picture and a mark, and the length of a mark.
const AWAY: f32 = 4.0;
const LONG: f32 = 18.0;

pub(super) struct Sheet {
    size: [f32; 2],
    /// Points on every side of the picture.
    pub margin: f32,
    /// Points of the picture that are cut off on every side.
    bleed: f32,
    marks: bool,
}

impl Sheet {
    pub fn new(size: [f32; 2], wanted: PdfPage) -> Self {
        let most = size[0].min(size[1]) * 0.25;
        Self {
            size,
            margin: if wanted.crop_marks {
                2.0 * AWAY + LONG
            } else {
                0.0
            },
            bleed: (wanted.bleed * 72.0 / 25.4).clamp(0.0, most),
            marks: wanted.crop_marks,
        }
    }

    pub fn media(&self) -> Rect {
        let [w, h] = self.size.map(|v| v + 2.0 * self.margin);
        Rect::new(0.0, 0.0, w, h)
    }

    /// The picture with its bleed.
    pub fn picture(&self) -> Rect {
        self.inside(0.0)
    }

    /// What is left after cutting.
    pub fn trim(&self) -> Rect {
        self.inside(self.bleed)
    }

    fn inside(&self, by: f32) -> Rect {
        let near = self.margin + by;
        let [w, h] = self.size.map(|v| v + self.margin - by);
        Rect::new(near, near, w, h)
    }

    /// Two lines at each corner, a hair wide.
    pub fn draw(&self, content: &mut Content) {
        if !self.marks {
            return;
        }
        let (trim, whole) = (self.trim(), self.media());
        content.save_state();
        content.set_stroke_gray(0.0).set_line_width(0.25);
        for y in [trim.y1, trim.y2] {
            content.move_to(AWAY, y).line_to(AWAY + LONG, y);
            let end = whole.x2 - AWAY;
            content.move_to(end - LONG, y).line_to(end, y);
        }
        for x in [trim.x1, trim.x2] {
            content.move_to(x, AWAY).line_to(x, AWAY + LONG);
            let end = whole.y2 - AWAY;
            content.move_to(x, end - LONG).line_to(x, end);
        }
        content.stroke().restore_state();
    }
}
