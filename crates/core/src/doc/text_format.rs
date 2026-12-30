//! Reading and setting character formatting the way a Character panel does:
//! what applies at a point, and a setting for the whole layer.

use super::spec::TextSpec;
use super::text_style::{CharStyle, Script, tidy};

impl TextSpec {
    /// Every setting in force at character `index`: the layer's own settings
    /// with the style run over them. Fields that have no layer-wide value
    /// (kerning, caps...) stay `None` when no run sets them.
    pub fn filled_at(&self, index: usize) -> CharStyle {
        let mut s = self.style_at(index);
        if s.family.is_some() {
            // Another family starts from its own regular face.
            s.face.get_or_insert_default();
        }
        s.family.get_or_insert_with(|| self.family.clone());
        s.face.get_or_insert_with(|| self.face.clone());
        s.size.get_or_insert(self.size);
        s.color.get_or_insert(self.color);
        s.bold.get_or_insert(self.bold);
        s.italic.get_or_insert(self.italic);
        s.tracking.get_or_insert(self.tracking);
        s.kerning.get_or_insert(0.0);
        s.auto_kern.get_or_insert_default();
        s.leading.get_or_insert(0.0);
        s.baseline.get_or_insert(0.0);
        s.h_scale.get_or_insert(1.0);
        s.v_scale.get_or_insert(1.0);
        s.script.get_or_insert(Script::Normal);
        s.underline.get_or_insert(false);
        s.strike.get_or_insert(false);
        s
    }

    /// Applies character settings to the whole layer. Settings the layer
    /// holds itself change there (and stop being overridden by runs); the
    /// rest are painted over every character.
    pub fn style_all(&mut self, patch: &CharStyle) {
        let mut rest = patch.clone();
        if let Some(v) = rest.family.take() {
            self.family = v;
        }
        if let Some(v) = rest.face.take() {
            self.face = v;
        }
        if let Some(v) = rest.size.take() {
            self.size = v;
        }
        if let Some(v) = rest.color.take() {
            self.color = v;
        }
        if let Some(v) = rest.bold.take() {
            self.bold = v;
        }
        if let Some(v) = rest.italic.take() {
            self.italic = v;
        }
        if let Some(v) = rest.tracking.take() {
            self.tracking = v;
        }
        for run in &mut self.runs {
            let own = &mut run.style;
            if patch.family.is_some() {
                own.family = None;
            }
            if patch.face.is_some() {
                own.face = None;
            }
            if patch.size.is_some() {
                own.size = None;
            }
            if patch.color.is_some() {
                own.color = None;
            }
            if patch.bold.is_some() {
                own.bold = None;
            }
            if patch.italic.is_some() {
                own.italic = None;
            }
            if patch.tracking.is_some() {
                own.tracking = None;
            }
        }
        tidy(&mut self.runs);
        let total = self.char_count();
        self.style_range(0..total, &rest);
    }
}
