//! Blend modes from the keyboard: Shift with + and - goes through them, and
//! Shift+Alt with a letter picks one. They go to the tool if it paints, or
//! else to the picked layers.

use egui::Key;
use photogon_core::blend::BlendMode;
use photogon_core::paint::{Place, Tonal};

use crate::app::PhotogonApp;
use crate::tools::Tool;

/// The mode a letter stands for, as in Photoshop.
fn lettered(key: Key) -> Option<BlendMode> {
    use BlendMode as M;
    Some(match key {
        Key::N => M::Normal,
        Key::I => M::Dissolve,
        Key::K => M::Darken,
        Key::M => M::Multiply,
        Key::B => M::ColorBurn,
        Key::A => M::LinearBurn,
        Key::G => M::Lighten,
        Key::S => M::Screen,
        Key::D => M::ColorDodge,
        Key::W => M::LinearDodge,
        Key::O => M::Overlay,
        Key::F => M::SoftLight,
        Key::H => M::HardLight,
        Key::V => M::VividLight,
        Key::J => M::LinearLight,
        Key::Z => M::PinLight,
        Key::L => M::HardMix,
        Key::E => M::Difference,
        Key::X => M::Exclusion,
        Key::U => M::Hue,
        Key::T => M::Saturation,
        Key::C => M::Color,
        Key::Y => M::Luminosity,
        Key::P => M::PassThrough,
        _ => return None,
    })
}

impl PhotogonApp {
    /// Shift+Alt+`key`. Returns whether it means anything here.
    pub(crate) fn blend_letter(&mut self, key: Key) -> bool {
        if self.tone_letter(key) || self.brush_letter(key) {
            return true;
        }
        let Some(mode) = lettered(key) else {
            return false;
        };
        if !self.has_mode(mode) {
            self.status = format!("{} is not there in this kind of picture.", mode.label());
            return true;
        }
        match self.tool_blend() {
            Some(_) if mode == BlendMode::PassThrough => {}
            Some(now) => {
                *now = mode;
                self.place_paint(Place::Over);
                self.status = format!("Tool mode: {}", mode.label());
            }
            None => self.recast_layers(|_, _| mode),
        }
        true
    }

    /// Dodge and Burn take S, M and H for the tones, the Sponge S and D.
    fn tone_letter(&mut self, key: Key) -> bool {
        let touch = &mut self.tools.options.touch;
        let range = match (self.tools.current, key) {
            (Tool::Dodge | Tool::Burn, Key::S) => Tonal::Shadows,
            (Tool::Dodge | Tool::Burn, Key::M) => Tonal::Midtones,
            (Tool::Dodge | Tool::Burn, Key::H) => Tonal::Highlights,
            (Tool::Sponge, Key::S | Key::D) => {
                touch.saturate = key == Key::S;
                let what = if touch.saturate {
                    "Saturate"
                } else {
                    "Desaturate"
                };
                self.status = format!("Sponge: {what}");
                return true;
            }
            _ => return false,
        };
        touch.range = range;
        let names = Tonal::ALL.iter().find(|(r, _)| *r == range);
        self.status = format!("Range: {}", names.map_or("", |n| n.1));
        true
    }

    /// Q is Behind and R Clear, for brushes only; P is their airbrush.
    fn brush_letter(&mut self, key: Key) -> bool {
        let (place, name) = match key {
            Key::Q => (Place::Behind, "Behind"),
            Key::R => (Place::Clear, "Clear"),
            Key::P => {
                let Some(brush) = self.tools.brush_mut() else {
                    return false;
                };
                brush.build_up = !brush.build_up;
                let state = if brush.build_up { "on" } else { "off" };
                self.status = format!("Airbrush {state}");
                return true;
            }
            _ => return false,
        };
        if self.place_paint(place) {
            self.status = format!("Tool mode: {name}");
        }
        true
    }

    fn place_paint(&mut self, place: Place) -> bool {
        use Tool as T;
        let has = matches!(
            self.tools.current,
            T::Brush | T::Pencil | T::Stamp | T::PatternStamp | T::HistoryBrush
        );
        let brush = self.tools.brush_mut().filter(|_| has);
        brush.map(|b| b.place = place).is_some()
    }

    /// Behind and Clear need a layer that can be clear. Says so if the current
    /// brush is set to one of them and the layer cannot.
    pub(crate) fn has_no_place(&mut self) -> bool {
        let place = self.tools.brush_mut().map_or(Place::Over, |b| b.place);
        let Some(tab) = self.tab().filter(|_| place != Place::Over) else {
            return false;
        };
        if tab.proof.aids.quick_mask || tab.mask_target().is_some() {
            return false;
        }
        let layer = tab.doc.active_layer();
        let solid = layer.is_some_and(|l| l.is_background() || l.props.locks.transparency);
        if solid {
            self.notice(
                "The modes Behind and Clear need a layer with clear parts, not the Background or \
                 one with locked transparency. Choose another mode in the options bar."
                    .to_owned(),
            );
        }
        solid
    }

    fn has_mode(&self, mode: BlendMode) -> bool {
        self.tab().is_none_or(|t| {
            let light = t.doc.is_light();
            t.doc.info.mode.has_blend(light, mode)
        })
    }

    /// The mode of the current tool, if it paints.
    fn tool_blend(&mut self) -> Option<&mut BlendMode> {
        match self.tools.current {
            Tool::Gradient => Some(&mut self.tools.options.gradient_blend),
            Tool::Fill => Some(&mut self.tools.options.fill_blend),
            _ => self.tools.brush_mut().map(|b| &mut b.blend),
        }
    }

    pub(super) fn step_blend(&mut self, on: bool) {
        let all = std::iter::once(BlendMode::PassThrough).chain(BlendMode::ALL);
        let list: Vec<BlendMode> = all.filter(|&m| self.has_mode(m)).collect();
        if let Some(mode) = self.tool_blend() {
            *mode = step(*mode, on, &list[1..]);
            let name = mode.label();
            self.place_paint(Place::Over);
            self.status = format!("Tool mode: {name}");
            return;
        }
        self.recast_layers(|now, group| step(now, on, &list[usize::from(!group)..]));
    }

    /// Gives the picked layers the mode that `next` makes of the active one's.
    fn recast_layers(&mut self, next: impl Fn(BlendMode, bool) -> BlendMode) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let targets = tab.targets();
        let Some(layer) = tab.doc.active_layer().filter(|l| !l.is_background()) else {
            return;
        };
        let mode = next(layer.props.blend, layer.is_group());
        let fitting = |group: bool| match mode {
            BlendMode::PassThrough if !group => BlendMode::Normal,
            other => other,
        };
        tab.edit("Blending Change", |doc| {
            for id in targets {
                if let Some(l) = doc.layer_mut(id).filter(|l| !l.props.background) {
                    l.props.blend = fitting(l.is_group());
                }
            }
        });
        self.status = format!("Blend mode: {}", mode.label());
    }
}

/// The mode after or before this one in `list`, round the end.
fn step(mode: BlendMode, on: bool, list: &[BlendMode]) -> BlendMode {
    let at = list.iter().position(|&m| m == mode).unwrap_or(0);
    let count = list.len();
    list[(if on { at + 1 } else { at + count - 1 }) % count]
}
