//! A small picture with a mask drawn on it, shared by the dialogs that make
//! selections from the picture (Color Range, Focus Area, Select and Mask).

use egui::{ColorImage, Sense, TextureHandle, TextureOptions, Ui, Vec2, vec2};
use photogon_core::Document;
use photogon_core::segment::Image;

use crate::canvas::on_screen::Colors;

/// Longest side of the preview, in pixels.
const SIDE: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    /// White where selected, black elsewhere.
    Selection,
    /// The picture with a red wash over what is not selected.
    Overlay,
    OnWhite,
    OnBlack,
    /// Just the picture.
    Plain,
}

impl ViewMode {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Selection, "Selection"),
        (Self::Overlay, "Overlay (red)"),
        (Self::OnWhite, "On White"),
        (Self::OnBlack, "On Black"),
    ];

    fn label(self) -> &'static str {
        Self::ALL.iter().find(|m| m.0 == self).map_or("", |m| m.1)
    }
}

pub struct Preview {
    /// The picture, reduced to fit the dialog.
    pub image: Image,
    /// The same in the colors of the canvas.
    shown: Vec<[f32; 3]>,
    /// How many picture pixels one preview pixel stands for.
    pub factor: usize,
    pub mode: ViewMode,
    texture: Option<TextureHandle>,
    drawn: Option<(u64, ViewMode)>,
    stamp: u64,
}

impl Preview {
    pub fn new(doc: &Document, colors: &Colors) -> Self {
        let (image, factor) = Image::from_doc(doc, doc.canvas()).reduced(SIDE);
        let mut px: Vec<_> = image.px.iter().map(|[r, g, b]| [*r, *g, *b, 1.0]).collect();
        colors.apply(&mut px);
        Self {
            image,
            shown: px.iter().map(|p| [p[0], p[1], p[2]]).collect(),
            factor,
            mode: ViewMode::Overlay,
            texture: None,
            drawn: None,
            stamp: 0,
        }
    }

    /// Call when the mask has changed so the next `show` redraws.
    pub fn changed(&mut self) {
        self.stamp += 1;
    }

    pub fn mode_combo(&mut self, ui: &mut Ui) {
        crate::widgets::ComboBox::from_label("View")
            .selected_text(self.mode.label())
            .show_ui(ui, |ui| {
                for (mode, name) in ViewMode::ALL {
                    ui.selectable_value(&mut self.mode, mode, name);
                }
            });
    }

    fn render(&self, mask: &[u8]) -> ColorImage {
        let bytes: Vec<u8> = self
            .shown
            .iter()
            .zip(mask)
            .flat_map(|(c, &m)| {
                let m = f32::from(m) / 255.0;
                let out = match self.mode {
                    ViewMode::Selection => [m; 3],
                    ViewMode::Overlay => {
                        let wash = 0.55 * (1.0 - m);
                        [
                            c[0] * (1.0 - wash) + wash,
                            c[1] * (1.0 - wash),
                            c[2] * (1.0 - wash),
                        ]
                    }
                    ViewMode::OnWhite => c.map(|v| v * m + (1.0 - m)),
                    ViewMode::OnBlack => c.map(|v| v * m),
                    ViewMode::Plain => *c,
                };
                out.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
            })
            .collect();
        ColorImage::from_rgb([self.image.w, self.image.h], &bytes)
    }

    /// Draws the picture with `mask` (one byte per preview pixel). Returns the
    /// preview pixel that was clicked, if any, and whether Shift was held.
    pub fn show(&mut self, ui: &mut Ui, mask: &[u8]) -> Option<((usize, usize), bool)> {
        if mask.len() != self.image.w * self.image.h {
            return None;
        }
        if self.texture.is_none() || self.drawn != Some((self.stamp, self.mode)) {
            let picture = self.render(mask);
            match &mut self.texture {
                Some(texture) => texture.set(picture, TextureOptions::NEAREST),
                None => {
                    self.texture = Some(ui.ctx().load_texture(
                        "mask-preview",
                        picture,
                        TextureOptions::NEAREST,
                    ));
                }
            }
            self.drawn = Some((self.stamp, self.mode));
        }
        let texture = self.texture.as_ref()?;
        let size: Vec2 = vec2(self.image.w as f32, self.image.h as f32);
        let response = ui.add(egui::Image::new((texture.id(), size)).sense(Sense::click()));
        let at = response.interact_pointer_pos()?;
        if !response.clicked() {
            return None;
        }
        let rel = at - response.rect.min;
        let x = (rel.x.max(0.0) as usize).min(self.image.w.saturating_sub(1));
        let y = (rel.y.max(0.0) as usize).min(self.image.h.saturating_sub(1));
        Some(((x, y), ui.input(|i| i.modifiers.shift)))
    }
}
