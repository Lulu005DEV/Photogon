//! How Photogon looks: colors (see `palette`), corners, gaps and heights.
//! Every part of the interface asks here, so that a theme changes all of it.

mod palette;

use std::sync::atomic::{AtomicU8, Ordering};

use egui::{Color32, Context, CornerRadius, Stroke, Theme, Vec2, vec2};

pub use palette::{Highlight, Shade};

/// Corners, in points: of small things, of buttons and fields, and of panels,
/// menus and windows. The steps are Spectrum's.
pub const CORNER_SMALL: u8 = 4;
pub const CORNER: u8 = 6;
pub const CORNER_LARGE: u8 = 8;

/// The height of rows, buttons and fields.
pub const ROW: f32 = 20.0;
pub const ROW_LARGE: f32 = 24.0;

/// Gaps between things, across and down.
pub const GAP: Vec2 = vec2(6.0, 4.0);

/// The theme and highlight in use: four times the first plus the second.
static LOOK: AtomicU8 = AtomicU8::new(4 + 2);

fn look() -> (Shade, Highlight) {
    let n = usize::from(LOOK.load(Ordering::Relaxed));
    let shade = Shade::ALL.get(n / 4).map_or(Shade::Dark, |s| s.0);
    let kind = Highlight::ALL.get(n % 4).map_or(Highlight::Ember, |h| h.0);
    (shade, kind)
}

fn gray(pick: fn(&palette::Grays) -> u8) -> Color32 {
    Color32::from_gray(pick(&palette::grays(look().0)))
}

/// The gray of a theme's panels, to choose it by.
pub fn sample(shade: Shade) -> Color32 {
    Color32::from_gray(palette::grays(shade).panel)
}

pub fn is_dark() -> bool {
    look().0.is_dark()
}

/// Round the picture, and behind the panels.
pub fn surround() -> Color32 {
    gray(|g| g.surround)
}

/// Where things are typed, and the wells of sliders and curves.
pub fn field() -> Color32 {
    gray(|g| g.field)
}

/// Behind the tabs of panels and documents.
pub fn strip() -> Color32 {
    gray(|g| g.strip)
}

pub fn panel() -> Color32 {
    gray(|g| g.panel)
}

/// Buttons, and rows that stand out.
pub fn raised() -> Color32 {
    gray(|g| g.raised)
}

pub fn hover() -> Color32 {
    gray(|g| g.hover)
}

/// Lines between things.
pub fn border() -> Color32 {
    gray(|g| g.border)
}

/// The edge of a field or of an empty box.
pub fn edge() -> Color32 {
    gray(|g| g.edge)
}

pub fn text() -> Color32 {
    gray(|g| g.text)
}

pub fn text_dim() -> Color32 {
    gray(|g| g.text_dim)
}

/// Text and pictures on what is selected.
pub fn text_strong() -> Color32 {
    gray(|g| g.text_strong)
}

/// Marks what is chosen: words, thin lines, the part of a slider in use.
pub fn accent() -> Color32 {
    let (shade, kind) = look();
    palette::highlight(kind, shade.is_dark())[0]
}

/// Lies behind what is chosen.
pub fn accent_deep() -> Color32 {
    let (shade, kind) = look();
    palette::highlight(kind, shade.is_dark())[1]
}

/// The highlight where a color is needed even if the highlight is gray.
fn vivid() -> [Color32; 2] {
    let kind = match look().1 {
        Highlight::Neutral => Highlight::Ember,
        kind => kind,
    };
    palette::highlight(kind, true)
}

/// A button that stands out, and the edge of handles.
pub fn accent_strong() -> Color32 {
    vivid()[1]
}

pub fn on_accent() -> Color32 {
    Color32::WHITE
}

/// Marks on the picture, which knows no theme.
pub fn mark() -> Color32 {
    vivid()[0]
}

pub fn apply(ctx: &Context) {
    apply_with(ctx, Shade::default(), Highlight::default());
}

/// Puts a theme to use.
pub fn apply_with(ctx: &Context, shade: Shade, kind: Highlight) {
    let place = |all: usize| all as u8;
    let s = Shade::ALL
        .iter()
        .position(|s| s.0 == shade)
        .map_or(1, place);
    let h = Highlight::ALL
        .iter()
        .position(|h| h.0 == kind)
        .map_or(1, place);
    LOOK.store(s * 4 + h, Ordering::Relaxed);
    ctx.set_theme(if shade.is_dark() {
        Theme::Dark
    } else {
        Theme::Light
    });
    ctx.all_styles_mut(style);
}

fn style(style: &mut egui::Style) {
    let v = &mut style.visuals;
    v.dark_mode = is_dark();
    v.panel_fill = panel();
    v.window_fill = panel();
    v.window_stroke = Stroke::new(1.0, border());
    v.extreme_bg_color = field();
    v.text_edit_bg_color = Some(field());
    v.faint_bg_color = raised();
    v.weak_text_color = Some(text_dim());
    v.selection.bg_fill = accent_deep();
    v.selection.stroke = Stroke::new(1.0, text_strong());
    v.hyperlink_color = accent();
    v.warn_fg_color = if is_dark() {
        Color32::from_rgb(242, 147, 59)
    } else {
        Color32::from_rgb(194, 78, 0)
    };
    v.window_corner_radius = CornerRadius::same(CORNER_LARGE);
    v.menu_corner_radius = CornerRadius::same(CORNER_LARGE);
    v.slider_trailing_fill = true;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = panel();
    w.noninteractive.weak_bg_fill = panel();
    w.noninteractive.bg_stroke = Stroke::new(1.0, border());
    w.noninteractive.fg_stroke = Stroke::new(1.0, text());
    w.noninteractive.corner_radius = CornerRadius::same(CORNER);
    for (state, fill, ink) in [
        (&mut w.inactive, raised(), text()),
        (&mut w.hovered, hover(), text()),
        (&mut w.active, accent_deep(), text_strong()),
        (&mut w.open, hover(), text()),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.corner_radius = CornerRadius::same(CORNER);
        state.fg_stroke = Stroke::new(1.0, ink);
        state.expansion = 0.0;
    }
    // Unticked boxes and closed lists need an edge to be seen at all.
    w.inactive.bg_stroke = Stroke::new(1.0, edge());
    w.hovered.bg_stroke = Stroke::new(1.0, text_dim());
    w.active.bg_stroke = Stroke::new(1.0, accent());
    w.open.bg_stroke = Stroke::new(1.0, edge());

    style.spacing.item_spacing = GAP;
    style.spacing.button_padding = vec2(8.0, 2.0);
    style.spacing.interact_size.y = ROW;
    style.spacing.slider_width = 130.0;
    style.spacing.icon_width = 14.0;
    style.spacing.icon_width_inner = 8.0;
}

#[cfg(test)]
mod tests {
    use super::palette::grays;
    use super::*;

    /// The contrast of two grays, as the WCAG counts it.
    fn contrast(a: u8, b: u8) -> f32 {
        let light = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let (a, b) = (light(a) + 0.05, light(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn text_can_be_read_in_every_theme() {
        for (shade, name) in Shade::ALL {
            let g = grays(shade);
            for on in [g.panel, g.strip, g.raised, g.field] {
                assert!(contrast(g.text, on) > 4.5, "{name}: text on {on}");
            }
            assert!(contrast(g.text_dim, g.panel) > 4.0, "{name}: dim text");
            assert!(contrast(g.edge, g.field) > 2.0, "{name}: edges");
        }
    }

    #[test]
    fn themes_go_from_dark_to_light() {
        let panels: Vec<u8> = Shade::ALL.iter().map(|s| grays(s.0).panel).collect();
        assert!(panels.windows(2).all(|p| p[0] < p[1]), "{panels:?}");
        assert_eq!(Shade::of_slider(0.0), Shade::Darkest);
        assert_eq!(Shade::of_slider(0.25), Shade::Dark);
    }
}
