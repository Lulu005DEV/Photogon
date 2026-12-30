//! Words for what is on a layer: its color, its shape, its first words.

use super::{Document, Layer, ShapeKind, ShapeSpec};
use crate::color::rgb_to_hsl;
use crate::geom::IRect;

/// The words layers get when nobody names them.
const MADE_UP: [&str; 24] = [
    "layer",
    "text",
    "group",
    "shape",
    "rectangle",
    "rounded rectangle",
    "ellipse",
    "triangle",
    "polygon",
    "star",
    "line",
    "custom shape",
    "path",
    "frame",
    "artboard",
    "smart object",
    "pasted",
    "paste",
    "merged",
    "color fill",
    "gradient fill",
    "pattern fill",
    "background copy",
    "picture",
];

/// "Layer 3", "Text 2 copy" and the like.
pub fn made_up(name: &str) -> bool {
    let mut rest = name.trim().to_lowercase();
    loop {
        let shorter = rest
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .trim_end()
            .trim_end_matches("copy")
            .trim_end()
            .to_owned();
        if shorter == rest || shorter.is_empty() {
            break;
        }
        if MADE_UP.contains(&shorter.as_str()) {
            return true;
        }
        rest = shorter;
    }
    MADE_UP.contains(&rest.as_str())
}

/// A color in one or two words.
pub fn color_name([r, g, b]: [f32; 3]) -> String {
    let (h, s, l) = rgb_to_hsl(r, g, b);
    if s < 0.12 || !(0.06..=0.96).contains(&l) {
        return match l {
            l if l < 0.12 => "Black",
            l if l < 0.4 => "Dark gray",
            l if l < 0.65 => "Gray",
            l if l < 0.93 => "Light gray",
            _ => "White",
        }
        .to_owned();
    }
    let hue = h * 360.0;
    let name = match hue {
        h if h < 12.0 => "red",
        h if h < 40.0 => "orange",
        h if h < 68.0 => "yellow",
        h if h < 160.0 => "green",
        h if h < 195.0 => "teal",
        h if h < 255.0 => "blue",
        h if h < 290.0 => "purple",
        h if h < 340.0 => "pink",
        _ => "red",
    };
    let name = match (name, l) {
        ("orange", l) if l < 0.35 => return "Brown".to_owned(),
        ("yellow", l) if l < 0.3 => return "Olive".to_owned(),
        ("red", l) if l > 0.75 => return "Light pink".to_owned(),
        (n, _) => n,
    };
    let shade = match l {
        l if l < 0.28 => "dark ",
        l if l > 0.72 => "light ",
        _ => "",
    };
    let all = format!("{shade}{name}");
    let mut letters = all.chars();
    letters
        .next()
        .map_or(all.clone(), |c| c.to_uppercase().chain(letters).collect())
}

/// The color most of a layer has, or `None` where there are many.
pub(super) fn main_color(doc: &Document, layer: &Layer) -> Option<[f32; 3]> {
    let (own, r) = (doc.own(), layer.pixels.alpha_bounds());
    let step = ((r.area() as f32 / 6000.0).sqrt().ceil() as i32).max(1);
    // Twelve hues and a gray one: how much of each, and its sum.
    let mut bins = [[0.0f32; 4]; 13];
    for y in (r.y..r.bottom()).step_by(step as usize) {
        for x in (r.x..r.right()).step_by(step as usize) {
            let p = own.look(&layer.pixels, IRect::new(x, y, 1, 1))[0];
            let (h, s, _) = rgb_to_hsl(p[0], p[1], p[2]);
            let bin = if s < 0.12 {
                12
            } else {
                ((h * 12.0) as usize).min(11)
            };
            let sum = &mut bins[bin];
            (0..3).for_each(|i| sum[i] += p[i] * p[3]);
            sum[3] += p[3];
        }
    }
    let all: f32 = bins.iter().map(|b| b[3]).sum();
    let most = bins.iter().max_by(|a, b| a[3].total_cmp(&b[3]))?;
    let clear = all > 0.0 && most[3] > all * 0.55;
    clear.then(|| [0, 1, 2].map(|i| most[i] / most[3]))
}

pub(super) fn shape_name(spec: &ShapeSpec) -> String {
    let kind = match &spec.kind {
        ShapeKind::Rectangle { .. } if (spec.width - spec.height).abs() < 0.5 => "square",
        ShapeKind::Rectangle { radius } if *radius > 0.0 => "rounded rectangle",
        ShapeKind::Rectangle { .. } => "rectangle",
        ShapeKind::RoundedRect { .. } => "rounded rectangle",
        ShapeKind::Ellipse if (spec.width - spec.height).abs() < 0.5 => "circle",
        ShapeKind::Ellipse => "ellipse",
        ShapeKind::Line => "line",
        ShapeKind::Arrow { .. } => "arrow",
        ShapeKind::Polygon { .. } => "polygon",
        ShapeKind::Triangle { .. } => "triangle",
        ShapeKind::Star { .. } => "star",
        _ => "shape",
    };
    let color = spec.fill.or(spec.stroke.as_ref().map(|s| s.color));
    match color {
        Some([r, g, b, _]) => {
            let c = [r, g, b].map(|v| f32::from(v) / 255.0);
            format!("{} {kind}", color_name(c))
        }
        None => format!("Empty {kind}"),
    }
}

/// The first words of a text.
pub(super) fn words(text: &str) -> Option<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    for word in line.split(' ') {
        if !out.is_empty() && out.chars().count() + word.chars().count() > 28 {
            out.push('…');
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    (!out.is_empty()).then(|| out.chars().take(40).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_nobody_chose_are_known() {
        for name in ["Layer 3", "text 12 copy", "Rectangle 1 copy 2", "Group 1"] {
            assert!(made_up(name), "{name}");
        }
        for name in ["Sky", "Layer of paint", "Logo 2", "Summer 2024"] {
            assert!(!made_up(name), "{name}");
        }
    }

    #[test]
    fn colors_have_plain_names() {
        let name = |c: [u8; 3]| color_name(c.map(|v| f32::from(v) / 255.0));
        assert_eq!(name([250, 10, 10]), "Red");
        assert_eq!(name([20, 20, 120]), "Dark blue");
        assert_eq!(name([120, 70, 20]), "Brown");
        assert_eq!(name([180, 255, 180]), "Light green");
        assert_eq!(name([128, 128, 128]), "Gray");
        assert_eq!(name([2, 2, 2]), "Black");
    }
}
