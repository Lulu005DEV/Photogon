//! Zoom and pan: the mapping between document pixels and screen points.

use egui::emath::{GuiRounding, Rot2};
use egui::{Pos2, Rect, Vec2, pos2};

use super::glide::Glide;

pub const MIN_ZOOM: f32 = 0.01;
pub const MAX_ZOOM: f32 = 64.0;

/// Zoom steps used by Zoom In and Zoom Out.
const STEPS: [f32; 19] = [
    0.01, 0.02, 0.03, 0.05, 0.08, 0.125, 0.25, 0.33, 0.5, 0.67, 1.0, 1.5, 2.0, 3.0, 4.0, 8.0, 16.0,
    32.0, 64.0,
];

#[derive(Clone, Copy, Debug)]
pub struct View {
    /// 1.0 means one image pixel per screen pixel.
    pub zoom: f32,
    /// Document position shown at the centre of the canvas area.
    pub center: Pos2,
    /// Canvas area in screen points, as last drawn.
    pub area: Rect,
    pub pixels_per_point: f32,
    pub fit_pending: bool,
    /// Where to look once the document has this size: set by a crop, which
    /// keeps the zoom and leaves the picture where it is on screen.
    pub look_at: Option<((u32, u32), Pos2)>,
    /// The waiting fit may enlarge the picture too (Fit on Screen).
    pub enlarge: bool,
    /// How the view was before the Crop tool moved the picture under its box.
    pub crop_from: Option<crate::tools::crop_view_move::Before>,
    /// Mirrored left to right, on screen only.
    pub flip: bool,
    /// The picture is repeated all round (Pattern Preview).
    pub tiled: bool,
    /// How far the canvas is turned on screen, in radians, clockwise.
    pub angle: f32,
    /// A zoom on its way.
    pub glide: Option<Glide>,
    /// The zoom to go back to after the bird's-eye view, while that is shown.
    pub birds_eye: Option<f32>,
}

impl View {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            zoom: 1.0,
            center: pos2(width as f32 / 2.0, height as f32 / 2.0),
            area: Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
            pixels_per_point: 1.0,
            fit_pending: true,
            look_at: None,
            enlarge: false,
            crop_from: None,
            flip: false,
            tiled: false,
            angle: 0.0,
            glide: None,
            birds_eye: None,
        }
    }

    fn turn(&self) -> Rot2 {
        Rot2::from_angle(self.angle)
    }

    /// Turns the canvas about the middle of the canvas area.
    pub fn rotate_to(&mut self, angle: f32) {
        self.angle = angle.rem_euclid(std::f32::consts::TAU);
        if self.angle > std::f32::consts::PI {
            self.angle -= std::f32::consts::TAU;
        }
    }

    pub fn reset_rotation(&mut self) {
        self.angle = 0.0;
    }

    /// Screen points per document pixel.
    pub fn scale(&self) -> f32 {
        self.zoom / self.pixels_per_point
    }

    /// Neither turned nor mirrored: the picture's sides follow the screen's.
    pub fn is_plain(&self) -> bool {
        self.angle == 0.0 && !self.flip
    }

    fn mirror(&self, v: Vec2) -> Vec2 {
        if self.flip { Vec2::new(-v.x, v.y) } else { v }
    }

    /// Where `center` is on the screen: the middle of the area, moved by less
    /// than a pixel so that the picture's edges lie on whole pixels. Else a
    /// picture at 100% would lose a row at an edge.
    fn middle(&self) -> Pos2 {
        let middle = self.area.center();
        if !self.is_plain() || self.glide.is_some() {
            return middle;
        }
        let corner = middle - self.center.to_vec2() * self.scale();
        middle + (corner.round_to_pixels(self.pixels_per_point) - corner)
    }

    pub fn to_screen(self, doc: Pos2) -> Pos2 {
        self.middle() + self.turn() * (self.mirror(doc - self.center) * self.scale())
    }

    pub fn to_doc(self, screen: Pos2) -> Pos2 {
        self.center + self.moved(screen - self.middle())
    }

    /// A movement on screen as one in the document.
    pub fn moved(&self, screen: Vec2) -> Vec2 {
        self.mirror(self.turn().inverse() * screen) / self.scale()
    }

    /// Changes zoom while keeping the document point under `anchor` still.
    pub fn zoom_at(&mut self, anchor: Pos2, zoom: f32) {
        // Without the step onto whole pixels, so that many small zooms do not
        // add up to a drift.
        let from = anchor - self.area.center();
        let before = self.moved(from);
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.center += before - self.moved(from);
    }

    pub fn pan(&mut self, screen_delta: Vec2) {
        self.center -= self.moved(screen_delta);
    }

    pub fn step_zoom(&mut self, zoom_in: bool) {
        let next = if zoom_in {
            STEPS.iter().find(|&&s| s > self.zoom * 1.001)
        } else {
            STEPS.iter().rev().find(|&&s| s < self.zoom * 0.999)
        };
        if let Some(&z) = next {
            self.zoom_at(self.area.center(), z);
        }
    }

    /// Fit on Screen: as big as the window allows, also above 100%.
    pub fn fill_window(&mut self) {
        (self.fit_pending, self.enlarge) = (true, true);
    }

    /// Fill Screen: as big as it takes to leave no empty room around it.
    pub fn cover(&mut self, width: u32, height: u32) {
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        let zoom = (self.area.width() / w).max(self.area.height() / h) * self.pixels_per_point;
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.center = pos2(w / 2.0, h / 2.0);
    }

    /// The zoom at which an inch of the picture is an inch on a screen of 96
    /// dots per inch (times the system's scaling).
    pub fn print_size(&mut self, dpi: f32) {
        let zoom = 96.0 * self.pixels_per_point / dpi.max(1.0);
        self.zoom_at(self.area.center(), zoom);
    }

    /// Centres the document, shrinking it to fit if needed.
    pub fn fit(&mut self, width: u32, height: u32) {
        let space = (self.area.size() - Vec2::splat(40.0)).max(Vec2::splat(16.0));
        let zoom = (space.x / width as f32).min(space.y / height as f32) * self.pixels_per_point;
        let most = if self.enlarge { MAX_ZOOM } else { 1.0 };
        self.zoom = zoom.clamp(MIN_ZOOM, most);
        self.center = pos2(width as f32 / 2.0, height as f32 / 2.0);
        (self.fit_pending, self.enlarge) = (false, false);
    }

    /// As big as shows all of `area` (document pixels), in the middle.
    pub fn show_area(&mut self, area: Rect) {
        let space = (self.area.size() - Vec2::splat(40.0)).max(Vec2::splat(16.0));
        let size = area.size().max(Vec2::splat(1.0));
        let zoom = (space.x / size.x).min(space.y / size.y) * self.pixels_per_point;
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.center = area.center();
    }

    /// Without Overscroll a picture that fits stays in the middle, and a
    /// bigger one cannot be moved past its edges.
    pub fn keep_in(&mut self, (width, height): (u32, u32)) {
        if self.crop_from.is_some() {
            return;
        }
        let room = self.area.size() / self.scale();
        let keep = |at: f32, size: f32, room: f32| {
            if size <= room {
                size / 2.0
            } else {
                at.clamp(room / 2.0, size - room / 2.0)
            }
        };
        let (w, h) = (width as f32, height as f32);
        if self.angle == 0.0 {
            self.center = pos2(
                keep(self.center.x, w, room.x),
                keep(self.center.y, h, room.y),
            );
        } else {
            self.center = pos2(self.center.x.clamp(0.0, w), self.center.y.clamp(0.0, h));
        }
    }

    pub fn actual_size(&mut self) {
        self.zoom_at(self.area.center(), 1.0);
    }
}
