//! Reading a pixel anywhere on the desktop, for the Eyedropper when it is
//! dragged out of the picture. Only Windows can do it; nothing here has run
//! on a real Windows desktop.

use photogon_core::Rgba8;

/// Where the pointer is on the desktop, in physical pixels. `inner_min` is
/// the top-left of the window's drawing area and `pointer` the pointer, both
/// in points; `scale` is pixels per point.
pub fn desktop_point(inner_min: (f32, f32), pointer: (f32, f32), scale: f32) -> (i32, i32) {
    (
        ((inner_min.0 + pointer.0) * scale).round() as i32,
        ((inner_min.1 + pointer.1) * scale).round() as i32,
    )
}

/// The colour of the desktop pixel at (x, y), in physical pixels.
#[cfg(windows)]
pub fn colour_at(x: i32, y: i32) -> Option<Rgba8> {
    let monitor = xcap::Monitor::from_point(x, y).ok()?;
    let (left, top) = (monitor.x().ok()?, monitor.y().ok()?);
    let (dx, dy) = (u32::try_from(x - left).ok()?, u32::try_from(y - top).ok()?);
    let image = monitor.capture_region(dx, dy, 1, 1).ok()?;
    let p = image.get_pixel_checked(0, 0)?;
    Some([p[0], p[1], p[2], 255])
}

#[cfg(not(windows))]
pub fn colour_at(_x: i32, _y: i32) -> Option<Rgba8> {
    None
}

#[cfg(test)]
mod tests {
    use super::desktop_point;

    #[test]
    fn the_desktop_point_adds_the_window_corner_and_scales_to_pixels() {
        assert_eq!(desktop_point((100.0, 50.0), (10.0, 20.0), 1.0), (110, 70));
        assert_eq!(desktop_point((100.0, 50.0), (10.5, 20.0), 1.5), (166, 105));
        assert_eq!(desktop_point((-1920.0, 0.0), (-3.0, 4.0), 1.0), (-1923, 4));
    }
}
