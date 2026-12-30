//! Settings of the touch-up tools: Blur, Sharpen, Smudge, Dodge, Burn,
//! Sponge and the Mixer Brush, plus the sizes of the Spot Healing
//! Brush and Remove.

use photogon_core::paint::{BrushSettings, HealMode, SpotType, Tonal};

use super::Tool;
use super::mixing::MixerOptions;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TouchUpOptions {
    pub blur: BrushSettings,
    pub sharpen: BrushSettings,
    pub smudge: BrushSettings,
    pub dodge: BrushSettings,
    pub burn: BrushSettings,
    pub sponge: BrushSettings,
    pub mixer: BrushSettings,
    /// Spot Healing Brush and Remove: only size and edge matter.
    pub spot: BrushSettings,
    pub remove: BrushSettings,
    /// Which tones Dodge and Burn work on.
    pub range: Tonal,
    /// Sponge raises saturation instead of lowering it.
    pub saturate: bool,
    pub smudge_strength: f32,
    /// Work from every visible layer: Blur, Sharpen, Smudge, Spot Healing.
    pub blur_all_layers: bool,
    pub sharpen_all_layers: bool,
    pub smudge_all_layers: bool,
    pub spot_all_layers: bool,
    pub remove_all_layers: bool,
    /// Remove uses the trained model if there is one.
    pub remove_by_model: bool,
    /// Remove works after every stroke. Otherwise strokes gather until Enter.
    pub remove_each: bool,
    /// The same for Edit > Fill and the Content-Aware Fill window.
    pub fill_by_model: bool,
    /// Sharpen without halos or specks.
    pub protect_detail: bool,
    /// Dodge and Burn without clipping or shifting hues.
    pub protect_tones: bool,
    /// The Sponge changes strong colors least.
    pub vibrance: bool,
    /// Each smudge starts with the foreground color.
    pub finger_painting: bool,
    pub spot_type: SpotType,
    pub spot_mode: HealMode,
    pub mixer_brush: MixerOptions,
}

impl Default for TouchUpOptions {
    fn default() -> Self {
        // The effect tools use "opacity" as their strength.
        let tool = |size: f32, strength: f32| BrushSettings {
            size,
            hardness: 0.5,
            opacity: strength,
            ..BrushSettings::default()
        };
        Self {
            blur: tool(40.0, 0.5),
            sharpen: tool(40.0, 0.5),
            smudge: tool(40.0, 1.0),
            dodge: tool(60.0, 0.5),
            burn: tool(60.0, 0.5),
            sponge: tool(60.0, 0.5),
            mixer: tool(40.0, 1.0),
            spot: BrushSettings {
                hardness: 1.0,
                ..tool(30.0, 1.0)
            },
            remove: BrushSettings {
                hardness: 1.0,
                ..tool(40.0, 1.0)
            },
            range: Tonal::Midtones,
            saturate: false,
            smudge_strength: 0.6,
            blur_all_layers: false,
            sharpen_all_layers: false,
            smudge_all_layers: false,
            spot_all_layers: false,
            remove_all_layers: false,
            remove_by_model: true,
            remove_each: true,
            fill_by_model: true,
            protect_detail: true,
            protect_tones: true,
            vibrance: true,
            finger_painting: false,
            spot_type: SpotType::ContentAware,
            spot_mode: HealMode::default(),
            mixer_brush: MixerOptions::default(),
        }
    }
}

impl TouchUpOptions {
    pub fn brush_mut(&mut self, tool: Tool) -> Option<&mut BrushSettings> {
        Some(match tool {
            Tool::Blur => &mut self.blur,
            Tool::Sharpen => &mut self.sharpen,
            Tool::Smudge => &mut self.smudge,
            Tool::Dodge => &mut self.dodge,
            Tool::Burn => &mut self.burn,
            Tool::Sponge => &mut self.sponge,
            Tool::MixerBrush => &mut self.mixer,
            Tool::SpotHeal => &mut self.spot,
            Tool::Remove => &mut self.remove,
            _ => return None,
        })
    }

    /// Whether the tool works from every visible layer.
    pub fn all_layers(&mut self, tool: Tool) -> Option<&mut bool> {
        Some(match tool {
            Tool::Blur => &mut self.blur_all_layers,
            Tool::Sharpen => &mut self.sharpen_all_layers,
            Tool::Smudge => &mut self.smudge_all_layers,
            Tool::SpotHeal => &mut self.spot_all_layers,
            Tool::Remove => &mut self.remove_all_layers,
            _ => return None,
        })
    }

    pub fn brush(&self, tool: Tool) -> Option<BrushSettings> {
        self.clone().brush_mut(tool).map(|b| *b)
    }
}
