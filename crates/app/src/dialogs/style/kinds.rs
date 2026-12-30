//! The kinds of effect a style can hold, and adding, removing and switching
//! them on a `LayerEffects`.

use photogon_core::doc::{
    Bevel, ColorOverlay, Glow, GradientOverlay, LayerEffects, Outline, PatternOverlay, Satin,
    Shadow,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bevel,
    Stroke,
    InnerShadow,
    InnerGlow,
    Satin,
    ColorOverlay,
    GradientOverlay,
    PatternOverlay,
    OuterGlow,
    DropShadow,
}

impl Kind {
    /// In the order the window lists them: top of the picture first.
    pub const ALL: [Self; 10] = [
        Self::Bevel,
        Self::Stroke,
        Self::InnerShadow,
        Self::InnerGlow,
        Self::Satin,
        Self::ColorOverlay,
        Self::GradientOverlay,
        Self::PatternOverlay,
        Self::OuterGlow,
        Self::DropShadow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Bevel => "Bevel & Emboss",
            Self::Stroke => "Stroke",
            Self::InnerShadow => "Inner Shadow",
            Self::InnerGlow => "Inner Glow",
            Self::Satin => "Satin",
            Self::ColorOverlay => "Color Overlay",
            Self::GradientOverlay => "Gradient Overlay",
            Self::PatternOverlay => "Pattern Overlay",
            Self::OuterGlow => "Outer Glow",
            Self::DropShadow => "Drop Shadow",
        }
    }

    /// The name of one copy: numbered when there are several.
    pub fn name(self, copy: usize, of: usize) -> String {
        match of {
            0 | 1 => self.label().to_owned(),
            _ => format!("{} {}", self.label(), copy + 1),
        }
    }

    /// Every effect a style has, in the order the window lists them.
    pub fn list(fx: &LayerEffects) -> Vec<(Self, usize)> {
        let each = Self::ALL.into_iter();
        each.flat_map(|k| (0..k.count(fx)).map(move |i| (k, i)))
            .collect()
    }

    pub fn first_of(fx: &LayerEffects) -> Option<(Self, usize)> {
        Self::list(fx).first().copied()
    }

    /// Puts copy `i` of this effect in `from` into another style. Kinds that
    /// can be there once replace what was there.
    pub fn copy(self, from: &LayerEffects, i: usize, to: &mut LayerEffects) {
        match self {
            Self::Bevel => to.bevel.clone_from(&from.bevel),
            Self::Stroke => to.stroke.extend(from.stroke.get(i).cloned()),
            Self::InnerShadow => to.inner_shadow.extend(from.inner_shadow.get(i).cloned()),
            Self::InnerGlow => to.inner_glow.clone_from(&from.inner_glow),
            Self::Satin => to.satin.clone_from(&from.satin),
            Self::ColorOverlay => to.color_overlay.extend(from.color_overlay.get(i).cloned()),
            Self::GradientOverlay => {
                to.gradient_overlay
                    .extend(from.gradient_overlay.get(i).cloned());
            }
            Self::PatternOverlay => to.pattern_overlay.clone_from(&from.pattern_overlay),
            Self::OuterGlow => to.outer_glow.clone_from(&from.outer_glow),
            Self::DropShadow => to.drop_shadow.extend(from.drop_shadow.get(i).cloned()),
        }
    }

    /// Whether a style can hold several copies.
    pub fn multiple(self) -> bool {
        matches!(
            self,
            Self::Stroke
                | Self::InnerShadow
                | Self::ColorOverlay
                | Self::GradientOverlay
                | Self::DropShadow
        )
    }

    pub fn count(self, fx: &LayerEffects) -> usize {
        let one = |present: bool| usize::from(present);
        match self {
            Self::Bevel => one(fx.bevel.is_some()),
            Self::Stroke => fx.stroke.len(),
            Self::InnerShadow => fx.inner_shadow.len(),
            Self::InnerGlow => one(fx.inner_glow.is_some()),
            Self::Satin => one(fx.satin.is_some()),
            Self::ColorOverlay => fx.color_overlay.len(),
            Self::GradientOverlay => fx.gradient_overlay.len(),
            Self::PatternOverlay => one(fx.pattern_overlay.is_some()),
            Self::OuterGlow => one(fx.outer_glow.is_some()),
            Self::DropShadow => fx.drop_shadow.len(),
        }
    }

    /// Whether copy `i` is switched on.
    pub fn enabled(self, fx: &LayerEffects, i: usize) -> bool {
        match self {
            Self::Bevel => fx.bevel.as_ref().is_some_and(|e| e.enabled),
            Self::Stroke => fx.stroke.get(i).is_some_and(|e| e.enabled),
            Self::InnerShadow => fx.inner_shadow.get(i).is_some_and(|e| e.enabled),
            Self::InnerGlow => fx.inner_glow.as_ref().is_some_and(|e| e.enabled),
            Self::Satin => fx.satin.as_ref().is_some_and(|e| e.enabled),
            Self::ColorOverlay => fx.color_overlay.get(i).is_some_and(|e| e.enabled),
            Self::GradientOverlay => fx.gradient_overlay.get(i).is_some_and(|e| e.enabled),
            Self::PatternOverlay => fx.pattern_overlay.as_ref().is_some_and(|e| e.enabled),
            Self::OuterGlow => fx.outer_glow.as_ref().is_some_and(|e| e.enabled),
            Self::DropShadow => fx.drop_shadow.get(i).is_some_and(|e| e.enabled),
        }
    }

    pub fn set_enabled(self, fx: &mut LayerEffects, i: usize, on: bool) {
        if let Some(flag) = self.flag(fx, i) {
            *flag = on;
        }
    }

    fn flag(self, fx: &mut LayerEffects, i: usize) -> Option<&mut bool> {
        Some(match self {
            Self::Bevel => &mut fx.bevel.as_mut()?.enabled,
            Self::Stroke => &mut fx.stroke.get_mut(i)?.enabled,
            Self::InnerShadow => &mut fx.inner_shadow.get_mut(i)?.enabled,
            Self::InnerGlow => &mut fx.inner_glow.as_mut()?.enabled,
            Self::Satin => &mut fx.satin.as_mut()?.enabled,
            Self::ColorOverlay => &mut fx.color_overlay.get_mut(i)?.enabled,
            Self::GradientOverlay => &mut fx.gradient_overlay.get_mut(i)?.enabled,
            Self::PatternOverlay => &mut fx.pattern_overlay.as_mut()?.enabled,
            Self::OuterGlow => &mut fx.outer_glow.as_mut()?.enabled,
            Self::DropShadow => &mut fx.drop_shadow.get_mut(i)?.enabled,
        })
    }

    /// Adds a copy with the usual starting values, and returns its place.
    pub fn add_to(self, fx: &mut LayerEffects) -> usize {
        match self {
            Self::Bevel => fx.bevel = Some(Bevel::default()),
            Self::Stroke => fx.stroke.push(Outline::default()),
            Self::InnerShadow => fx.inner_shadow.push(Shadow::inner()),
            Self::InnerGlow => fx.inner_glow = Some(Glow::inner()),
            Self::Satin => fx.satin = Some(Satin::default()),
            Self::ColorOverlay => fx.color_overlay.push(ColorOverlay::default()),
            Self::GradientOverlay => fx.gradient_overlay.push(GradientOverlay::default()),
            Self::PatternOverlay => fx.pattern_overlay = Some(PatternOverlay::default()),
            Self::OuterGlow => fx.outer_glow = Some(Glow::default()),
            Self::DropShadow => fx.drop_shadow.push(Shadow::default()),
        }
        self.count(fx).saturating_sub(1)
    }

    /// Adds a copy as `defaults` has it, or else with the usual values.
    pub fn add_as(self, defaults: &LayerEffects, fx: &mut LayerEffects) -> usize {
        if self.count(defaults) == 0 {
            return self.add_to(fx);
        }
        self.copy(defaults, 0, fx);
        let at = self.count(fx).saturating_sub(1);
        self.set_enabled(fx, at, true);
        at
    }

    /// Gives copy `i` other settings, taken from the only copy in `from`.
    pub fn replace(self, fx: &mut LayerEffects, i: usize, from: &LayerEffects) {
        self.copy(from, 0, fx);
        let last = self.count(fx).saturating_sub(1);
        if self.multiple() && i < last {
            self.shift(fx, last, i);
            self.remove(fx, i + 1);
        }
    }

    /// Moves copy `from` to the place of copy `to`.
    pub fn shift(self, fx: &mut LayerEffects, from: usize, to: usize) {
        fn go<T>(list: &mut Vec<T>, from: usize, to: usize) {
            if from < list.len() && to < list.len() {
                let item = list.remove(from);
                list.insert(to, item);
            }
        }
        match self {
            Self::Stroke => go(&mut fx.stroke, from, to),
            Self::InnerShadow => go(&mut fx.inner_shadow, from, to),
            Self::ColorOverlay => go(&mut fx.color_overlay, from, to),
            Self::GradientOverlay => go(&mut fx.gradient_overlay, from, to),
            Self::DropShadow => go(&mut fx.drop_shadow, from, to),
            _ => {}
        }
    }

    pub fn remove(self, fx: &mut LayerEffects, i: usize) {
        let drop = |len: usize| i < len;
        match self {
            Self::Bevel => fx.bevel = None,
            Self::Stroke if drop(fx.stroke.len()) => drop_at(&mut fx.stroke, i),
            Self::InnerShadow if drop(fx.inner_shadow.len()) => drop_at(&mut fx.inner_shadow, i),
            Self::InnerGlow => fx.inner_glow = None,
            Self::Satin => fx.satin = None,
            Self::ColorOverlay if drop(fx.color_overlay.len()) => drop_at(&mut fx.color_overlay, i),
            Self::GradientOverlay if drop(fx.gradient_overlay.len()) => {
                drop_at(&mut fx.gradient_overlay, i);
            }
            Self::PatternOverlay => fx.pattern_overlay = None,
            Self::OuterGlow => fx.outer_glow = None,
            Self::DropShadow if drop(fx.drop_shadow.len()) => drop_at(&mut fx.drop_shadow, i),
            _ => {}
        }
    }
}

fn drop_at<T>(list: &mut Vec<T>, i: usize) {
    list.remove(i);
}
