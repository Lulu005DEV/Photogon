//! A color of the picture as the Info panel tells it: how it looks, and what
//! it is made of.

use photogon_core::color::Rgba8;
use photogon_core::color_spaces::rgb_to_lab;
use photogon_core::composite::{render_display, render_whole};
use photogon_core::mode::ColorMode;
use photogon_core::space::lab;
use photogon_core::tile::InkPx;
use photogon_core::{Document, IRect};

use crate::color_picker::typed;
use crate::settings::panels::Readout;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Rgb,
    Gray,
    Lab,
    Cmyk,
    /// Amounts of light, at 32 bits.
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub color: Rgba8,
    /// The picture's own values there.
    own: InkPx,
    /// The four inks, 0 to 1: its own, or what the working press would use.
    inks: Option<[f32; 4]>,
    kind: Kind,
}

impl Seen {
    pub fn at(doc: &Document, (x, y): (i32, i32), wants_inks: bool) -> Option<Self> {
        if !doc.canvas().contains(x, y) {
            return None;
        }
        let spot = IRect::new(x, y, 1, 1);
        let color = *render_display(doc, spot).first()?;
        let own = *render_whole(doc, spot).first()?;
        let kind = match doc.info.mode {
            ColorMode::Cmyk => Kind::Cmyk,
            ColorMode::Lab => Kind::Lab,
            _ if doc.is_light() => Kind::Light,
            ColorMode::Rgb | ColorMode::Indexed(_) => Kind::Rgb,
            _ => Kind::Gray,
        };
        let inks = match kind {
            Kind::Cmyk => Some([own[0], own[1], own[2], own[4]].map(|v| 1.0 - v)),
            _ if wants_inks => {
                typed::press_of(Some(doc)).map(|press| typed::inks_of(&press, color))
            }
            _ => None,
        };
        Some(Self {
            color,
            own,
            inks,
            kind,
        })
    }

    fn cmyk(&self) -> String {
        let [c, m, y, k] = self.inks.unwrap_or_default().map(|v| v * 100.0);
        format!("C {c:.0}%  M {m:.0}%  Y {y:.0}%  K {k:.0}%")
    }

    fn lab(&self) -> String {
        let [l, a, b] = match self.kind {
            Kind::Lab => lab::numbers([self.own[0], self.own[1], self.own[2], 1.0]),
            _ => rgb_to_lab(self.color),
        };
        format!("L {l:.0}  a {a:.0}  b {b:.0}")
    }

    /// Whether a readout needs the inks worked out.
    pub fn wants_inks(ways: [Readout; 2]) -> bool {
        ways.iter()
            .any(|w| matches!(w, Readout::Cmyk | Readout::TotalInk))
    }

    pub fn text(&self, way: Readout) -> String {
        match (way, self.kind) {
            (Readout::Actual | Readout::Cmyk, Kind::Cmyk) | (Readout::Cmyk, _) => self.cmyk(),
            (Readout::Actual | Readout::Lab, Kind::Lab) | (Readout::Lab, _) => self.lab(),
            (Readout::Actual, Kind::Light) => {
                let [r, g, b, ..] = self.own;
                format!("R {r:.3}  G {g:.3}  B {b:.3}")
            }
            (Readout::Actual, Kind::Gray) => Readout::Gray.text(self.color),
            (Readout::Actual, _) => Readout::Rgb.text(self.color),
            (Readout::TotalInk, _) => {
                let sum: f32 = self.inks.unwrap_or_default().iter().sum();
                format!("T {:.0}%", sum * 100.0)
            }
            _ => way.text(self.color),
        }
    }

    /// In the two ways chosen in Panel Options.
    pub fn both(&self, ways: [Readout; 2]) -> String {
        let [first, second] = ways;
        let mut text = self.text(first);
        let more = self.text(second);
        if first != second && more != text {
            text = format!("{text}   {more}");
        }
        // See-through colours say so whatever was chosen.
        if self.color[3] < 255 && !ways.contains(&Readout::Opacity) {
            text = format!("{text}   A {}", Readout::Opacity.text(self.color));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use photogon_core::mode::ModeRequest;

    #[test]
    fn a_cmyk_picture_tells_its_own_inks() {
        let mut doc = Document::new(4, 4, Some([255; 4]));
        assert!(doc.convert_mode(&ModeRequest::Cmyk).is_ok());
        if let Some(l) = doc.active_layer_mut() {
            l.write_whole(IRect::new(0, 0, 4, 4), &[[0.9, 0.8, 0.7, 1.0, 0.6]; 16]);
        }
        let seen = Seen::at(&doc, (1, 1), false);
        let text = seen.map(|s| s.text(Readout::Actual)).unwrap_or_default();
        assert_eq!(text, "C 10%  M 20%  Y 30%  K 40%");
        let total = seen.map(|s| s.text(Readout::TotalInk)).unwrap_or_default();
        assert_eq!(total, "T 100%");
        assert!(Seen::at(&doc, (9, 1), false).is_none());
    }
}
