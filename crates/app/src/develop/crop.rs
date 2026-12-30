//! The Crop tool of the Camera Raw window. The picture is shown turned; the
//! frame stays level.

use egui::{Pos2, Rect, vec2};
use photogon_core::develop::settings::Crop;

use super::board::{Board, WHOLE};
use super::session::Session;

/// Width to height; 0 for the picture's own, and none for a free frame.
pub const RATIOS: [(&str, Option<f32>); 12] = [
    ("Free", None),
    ("As Shot", Some(0.0)),
    ("1 : 1", Some(1.0)),
    ("4 : 5", Some(1.25)),
    ("8.5 : 11", Some(11.0 / 8.5)),
    ("5 : 7", Some(1.4)),
    ("2 : 3", Some(1.5)),
    ("3 : 4", Some(4.0 / 3.0)),
    ("9 : 16", Some(16.0 / 9.0)),
    ("10 : 16", Some(1.6)),
    ("1 : 2", Some(2.0)),
    ("1 : 3", Some(3.0)),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Grab {
    Move,
    /// Which sides move: left or right, top or bottom.
    Side(i8, i8),
    Turn,
}

#[derive(Default)]
pub struct CropWork {
    /// The frame as it was set by hand; turning makes it smaller, and larger
    /// again up to this.
    pub wish: Option<Crop>,
    /// Which of `RATIOS`, and whether the frame stands upright.
    pub ratio: usize,
    pub upright: bool,
    /// A line drawn on the picture will be level or stand upright.
    pub straighten: bool,
    pub(super) grab: Option<(Grab, Rect, Pos2, f32)>,
}

impl Session {
    pub(super) fn board(&self) -> Option<Board> {
        let size = self.photo().ready()?.size();
        let d = &self.photo().now;
        Some(Board::new(d, size, d.crop.map_or(0.0, |c| c.angle)))
    }

    pub(super) fn set_crop(&mut self, c: Crop) {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let whole = near(c.angle, 0.0) && c.edges.iter().zip(WHOLE.edges).all(|(a, b)| near(*a, b));
        self.now().crop = (!whole).then_some(c);
    }

    /// Turns the picture under the frame.
    pub fn turn_to(&mut self, angle: f32) {
        let angle = (angle.clamp(-45.0, 45.0) * 100.0).round() / 100.0;
        let Some(size) = self.photo().ready().map(|s| s.size()) else {
            return;
        };
        let now = self.photo().now.crop.unwrap_or(WHOLE);
        let wish = self.crop.wish.unwrap_or(now);
        let d = &self.photo().now;
        // The middle stays where it is on the picture.
        let board = Board::new(d, size, angle);
        let at = board.rect(Crop { angle, ..now });
        let want = board.rect(Crop { angle, ..wish });
        let want = Rect::from_center_size(at.center(), want.size());
        let made = board.crop(board.shrunk(want));
        self.crop.wish = Some(wish);
        self.set_crop(made);
    }

    /// Gives the frame the chosen proportions.
    pub fn shape_crop(&mut self) {
        let (Some(board), Some(ratio)) = (self.board(), self.ratio()) else {
            return;
        };
        let r = board.rect(self.photo().now.crop.unwrap_or(WHOLE));
        let area = r.area().max(1.0);
        let size = vec2((area * ratio).sqrt(), (area / ratio).sqrt());
        let made = board.shrunk(Rect::from_center_size(r.center(), size));
        let made = board.crop(made);
        self.crop.wish = Some(made);
        self.set_crop(made);
    }

    /// Width to height of the frame, if it is fixed.
    pub(super) fn ratio(&self) -> Option<f32> {
        let (w, h) = self.photo().ready()?.size();
        let own = w as f32 / h as f32;
        let long = match RATIOS[self.crop.ratio.min(RATIOS.len() - 1)].1? {
            0.0 => own.max(1.0 / own),
            r => r,
        };
        Some(if self.crop.upright { 1.0 / long } else { long })
    }

    pub fn reset_crop(&mut self) {
        self.now().crop = None;
        self.crop = CropWork::default();
    }
}
