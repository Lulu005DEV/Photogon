//! Formatting from the options bar and the Character and Paragraph panels:
//! settings go to the selected characters, to what is typed next, or to the
//! whole layer when no text is being edited.

use photogon_core::LayerId;
use photogon_core::doc::{AntiAlias, AutoKern, CharStyle, TextAlign, TextSpec};

pub use super::format_lines::{align, paragraph};
use super::spec_of;
use super::update_text;
use crate::app::PhotogonApp;
use crate::tools::Options;

/// What a control changed.
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub chars: CharStyle,
    pub align: Option<TextAlign>,
    /// Automatic line spacing as a multiple of the size.
    pub leading: Option<f32>,
    pub anti_alias: Option<AntiAlias>,
    pub vertical: Option<bool>,
    pub sideways: Option<bool>,
    pub no_language: Option<bool>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.chars.is_empty() && self.align.is_none() && !self.is_layers_own()
    }

    /// Something that only a whole layer has.
    fn is_layers_own(&self) -> bool {
        self.leading.is_some()
            || self.anti_alias.is_some()
            || self.vertical.is_some()
            || self.sideways.is_some()
            || self.no_language.is_some()
    }

    /// Puts the change into the settings the next text starts with.
    pub fn remember(&self, next: &mut Options) {
        next.text.style_all(&self.chars);
        next.text.runs.clear();
        // What a whole text has no field for. The number between two letters
        // belongs to those letters only.
        let rest = CharStyle {
            family: None,
            face: None,
            size: None,
            color: None,
            bold: None,
            italic: None,
            tracking: None,
            kerning: None,
            auto_kern: self.chars.auto_kern.filter(|k| *k != AutoKern::Off),
            ..self.chars.clone()
        };
        next.text_chars.merge(&rest);
        let text = &mut next.text;
        text.align = self.align.unwrap_or(text.align);
        text.leading = self.leading.unwrap_or(text.leading);
        text.anti_alias = self.anti_alias.unwrap_or(text.anti_alias);
        text.vertical = self.vertical.unwrap_or(text.vertical);
        text.sideways = self.sideways.unwrap_or(text.sideways);
        text.no_language = self.no_language.unwrap_or(text.no_language);
    }

    /// What differs between two views of the same text.
    pub fn between(before: &TextSpec, after: &TextSpec) -> Self {
        let mut c = CharStyle::default();
        macro_rules! diff {
            ($($f:ident),+) => { $(if before.$f != after.$f { c.$f = Some(after.$f.clone()); })+ };
        }
        diff!(family, face, size, color, bold, italic, tracking);
        if c.family.is_some() {
            // The old style name belongs to the old family.
            c.face = Some(after.face.clone());
        }
        Self {
            chars: c,
            align: (before.align != after.align).then_some(after.align),
            leading: (before.leading != after.leading).then_some(after.leading),
            anti_alias: (before.anti_alias != after.anti_alias).then_some(after.anti_alias),
            vertical: (before.vertical != after.vertical).then_some(after.vertical),
            sideways: (before.sideways != after.sideways).then_some(after.sideways),
            no_language: (before.no_language != after.no_language).then_some(after.no_language),
        }
    }
}

/// The text the panels work on, and the settings at the caret.
pub struct Shown {
    /// `None` when these are the settings of the next text.
    pub id: Option<LayerId>,
    pub spec: TextSpec,
    /// Every setting in force where the caret is.
    pub style: CharStyle,
    /// `spec` with `style` folded in, for the controls that edit a whole spec.
    pub view: TextSpec,
    /// The paragraph the caret is in.
    pub paragraph: usize,
}

/// The layer that formatting goes to: the one being typed in, otherwise the
/// active text layer.
fn target(app: &PhotogonApp) -> Option<LayerId> {
    if let Some(s) = app.tools.text.as_ref() {
        return Some(s.layer);
    }
    let layer = app.tab()?.doc.active_layer()?;
    matches!(layer.props.kind, photogon_core::LayerKind::Text(_)).then_some(layer.id)
}

fn with_view(id: Option<LayerId>, spec: TextSpec, style: CharStyle, paragraph: usize) -> Shown {
    let mut view = spec.clone();
    view.family = style.family.clone().unwrap_or_default();
    view.face = style.face.clone().unwrap_or_default();
    view.size = style.size.unwrap_or(spec.size);
    view.color = style.color.unwrap_or(spec.color);
    view.bold = style.bold.unwrap_or(spec.bold);
    view.italic = style.italic.unwrap_or(spec.italic);
    view.tracking = style.tracking.unwrap_or(spec.tracking);
    Shown {
        id,
        spec,
        style,
        view,
        paragraph,
    }
}

pub fn shown(app: &PhotogonApp) -> Option<Shown> {
    let id = target(app)?;
    let spec = spec_of(app, id)?;
    let session = app.tools.text.as_ref().filter(|s| s.layer == id);
    let (index, pending) = match session {
        Some(s) if !s.selection().is_empty() => (s.selection().start, None),
        Some(s) => (s.caret.saturating_sub(1), Some(s.pending.clone())),
        None => (0, None),
    };
    let mut style = spec.filled_at(index);
    if let Some(p) = pending {
        style.merge(&p);
    }
    let paragraph = session.map_or(0, |s| spec.paragraph_at(s.caret));
    Some(with_view(Some(id), spec, style, paragraph))
}

/// The text on show, or the settings the next text will start with.
pub fn shown_or_next(app: &PhotogonApp) -> Shown {
    shown(app).unwrap_or_else(|| {
        let o = &app.tools.options;
        let mut spec = o.text.clone();
        spec.color = app.foreground;
        spec.paras = vec![o.text_para];
        let mut style = spec.filled_at(0);
        style.merge(&o.text_chars);
        with_view(None, spec, style, 0)
    })
}

/// Sends a control's change to the text.
pub fn apply(app: &mut PhotogonApp, id: Option<LayerId>, change: &Change) {
    if change.is_empty() {
        return;
    }
    let Some(id) = id else {
        app.foreground = change.chars.color.unwrap_or(app.foreground);
        return change.remember(&mut app.tools.options);
    };
    let Some(spec) = spec_of(app, id) else {
        return;
    };
    let range = app
        .tools
        .text
        .as_ref()
        .filter(|s| s.layer == id)
        .map(|s| s.selection());
    let whole = spec.char_count() == 0;
    if !change.chars.is_empty() {
        match range {
            Some(r) if !r.is_empty() => update_text(app, id, |s| s.style_range(r, &change.chars)),
            Some(_) if !whole => {
                if let Some(s) = app.tools.text.as_mut() {
                    s.pending.merge(&change.chars);
                }
            }
            _ => update_text(app, id, |s| s.style_all(&change.chars)),
        }
    }
    if let Some(a) = change.align {
        align(app, Some(id), a);
    }
    if change.is_layers_own() {
        update_text(app, id, |s| {
            s.leading = change.leading.unwrap_or(s.leading);
            s.anti_alias = change.anti_alias.unwrap_or(s.anti_alias);
            s.vertical = change.vertical.unwrap_or(s.vertical);
            s.sideways = change.sideways.unwrap_or(s.sideways);
            s.no_language = change.no_language.unwrap_or(s.no_language);
        });
    }
    if whole && let Some(spec) = spec_of(app, id) {
        // Empty text: remember the choices for the next text.
        app.tools.options.text = TextSpec {
            text: String::new(),
            runs: Vec::new(),
            paras: Vec::new(),
            ..spec
        };
    }
}
