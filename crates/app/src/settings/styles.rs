//! Layer styles the user has saved, and the few that come with Photogon.

use photogon_core::blend::BlendMode;
use photogon_core::doc::{
    Bevel, BevelStyle, ColorOverlay, Glow, LayerEffects, Outline, Satin, Shadow,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StylePreset {
    pub name: String,
    pub effects: LayerEffects,
    /// The number each pattern has in `effects`, and its name in the library.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<(u32, String)>,
}

impl super::Settings {
    /// Saves a style, replacing one of the same name.
    pub fn keep_style(&mut self, style: StylePreset) {
        let known = self.style_presets.iter_mut().find(|p| p.name == style.name);
        match known {
            Some(old) => *old = style,
            None => self.style_presets.push(style),
        }
    }
}

/// Styles that are always there. They are plain starting points.
pub fn builtin() -> Vec<StylePreset> {
    let preset = |name: &str, effects| StylePreset {
        name: name.to_owned(),
        effects,
        patterns: Vec::new(),
    };
    let shadow = Shadow {
        distance: 6.0,
        size: 10.0,
        opacity: 0.5,
        ..Shadow::default()
    };
    vec![
        preset(
            "Soft drop shadow",
            LayerEffects {
                drop_shadow: vec![shadow.clone()],
                ..LayerEffects::default()
            },
        ),
        preset(
            "Neon glow",
            LayerEffects {
                outer_glow: Some(Glow {
                    color: [255, 40, 200, 255],
                    blend: BlendMode::Normal,
                    size: 22.0,
                    spread: 25.0,
                    ..Glow::default()
                }),
                inner_glow: Some(Glow {
                    color: [255, 190, 240, 255],
                    blend: BlendMode::Normal,
                    ..Glow::inner()
                }),
                ..LayerEffects::default()
            },
        ),
        preset(
            "Raised button",
            LayerEffects {
                bevel: Some(Bevel {
                    style: BevelStyle::Inner,
                    size: 6.0,
                    ..Bevel::default()
                }),
                satin: Some(Satin {
                    opacity: 0.25,
                    ..Satin::default()
                }),
                drop_shadow: vec![shadow],
                ..LayerEffects::default()
            },
        ),
        preset(
            "Pressed in",
            LayerEffects {
                inner_shadow: vec![Shadow::inner()],
                bevel: Some(Bevel {
                    up: false,
                    size: 4.0,
                    ..Bevel::default()
                }),
                ..LayerEffects::default()
            },
        ),
        preset(
            "Outlined",
            LayerEffects {
                stroke: vec![Outline::default()],
                color_overlay: vec![ColorOverlay {
                    color: [255, 255, 255, 255],
                    ..ColorOverlay::default()
                }],
                ..LayerEffects::default()
            },
        ),
    ]
}
