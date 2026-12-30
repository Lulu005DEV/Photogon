//! What of a picture is on screen, and how finely.

use egui::Rect;
use photogon_core::IRect;

use super::cache::Look;
use super::view::View;

/// The most a picture is reduced for the screen: to a sixteenth.
const MOST: f32 = 4.0;

impl View {
    /// The part of the picture that is in the window, in whole pixels.
    pub fn seen(self) -> IRect {
        let a = self.area;
        let corners = [
            a.left_top(),
            a.right_top(),
            a.right_bottom(),
            a.left_bottom(),
        ];
        let r = Rect::from_points(&corners.map(|p| self.to_doc(p)));
        IRect::from_corners(
            r.min.x.floor() as i32,
            r.min.y.floor() as i32,
            r.max.x.ceil() as i32,
            r.max.y.ceil() as i32,
        )
    }

    /// What the tiles have to show. A picture seen at 30% needs only half of
    /// its pixels each way.
    pub fn look(&self) -> Look {
        let level = (-self.zoom.max(1e-4).log2() + 0.01)
            .floor()
            .clamp(0.0, MOST);
        Look {
            // Of a repeated picture any part may be in the window.
            seen: if self.tiled {
                IRect::from_corners(-1 << 20, -1 << 20, 1 << 20, 1 << 20)
            } else {
                self.seen()
            },
            level: level as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smaller_view_needs_fewer_pixels() {
        let mut v = View::new(1000, 1000);
        for (zoom, level) in [
            (2.0, 0),
            (1.0, 0),
            (0.51, 0),
            (0.5, 1),
            (0.3, 1),
            (0.25, 2),
            (0.01, 4),
        ] {
            v.zoom = zoom;
            assert_eq!(v.look().level, level, "{zoom}");
        }
    }
}
