//! The faces of a font family (Regular, Light, Bold Italic...) and which of
//! them a text setting means. When a family has no face for Bold or Italic,
//! the outlines are thickened or slanted instead ("faux").

/// One face as listed in a style menu. A variable font gives one per weight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaceName {
    pub family: String,
    pub postscript: String,
    /// "Regular", "SemiBold Italic"...
    pub style: String,
    pub weight: u16,
    /// 1 (ultra condensed) to 9 (ultra expanded); 5 is normal.
    pub stretch: u16,
    pub italic: bool,
    /// Slanted by design rather than a true italic.
    pub oblique: bool,
    /// It has small capitals of its own.
    pub small_caps: bool,
    /// The height of a "d", in ten thousandths of the size.
    pub ascent: u16,
    /// The height of a capital, and how deep the deepest letter goes.
    pub capital: u16,
    pub depth: u16,
    /// Underline and strikethrough.
    pub rules: Rules,
}

/// The lines a font wants under and through its letters, in ten thousandths
/// of the size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub thick: u16,
    /// How far below the baseline the font has its underline.
    pub under: i16,
    /// How far above the baseline the middle of a strikethrough is.
    pub through: i16,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            thick: 625,
            under: 1000,
            through: 2600,
        }
    }
}

/// From this weight up a face counts as bold.
const BOLD: u16 = 600;

impl FaceName {
    /// How far a "d" rises above the baseline, as a part of the size.
    pub fn rise(&self) -> f32 {
        f32::from(self.ascent) / 10_000.0
    }

    pub fn capital(&self) -> f32 {
        f32::from(self.capital) / 10_000.0
    }

    /// The top of an em around the capitals.
    pub fn top(&self) -> f32 {
        (1.0 + self.capital()) / 2.0
    }

    pub fn bottom(&self) -> f32 {
        f32::from(self.depth) / 10_000.0
    }

    pub fn bold(&self) -> bool {
        self.weight >= BOLD
    }
}

/// The face a setting means, and what has to be drawn on top of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub face: FaceName,
    pub faux_bold: bool,
    pub faux_italic: bool,
}

/// The style names of a family, lightest first, uprights before italics.
pub fn styles(faces: &[FaceName], family: &str) -> Vec<String> {
    let mut own: Vec<&FaceName> = faces.iter().filter(|f| f.family == family).collect();
    own.sort_by_key(|f| (f.stretch.abs_diff(5), f.stretch, f.weight, f.italic));
    let mut names: Vec<String> = Vec::new();
    for f in own {
        if !names.contains(&f.style) {
            names.push(f.style.clone());
        }
    }
    names
}

/// The face meant by a family, a style name (empty for the regular one) and
/// the Bold and Italic settings. `None` when the family is not installed.
pub fn choose(
    faces: &[FaceName],
    family: &str,
    style: &str,
    bold: bool,
    italic: bool,
) -> Option<Choice> {
    let own: Vec<&FaceName> = faces.iter().filter(|f| f.family == family).collect();
    let named = own
        .iter()
        .find(|f| !style.is_empty() && f.style.eq_ignore_ascii_case(style));
    if let Some(face) = named {
        // A chosen style is kept; Bold and Italic are drawn on top of it.
        let slanted = own.iter().find(|f| {
            f.weight == face.weight && f.stretch == face.stretch && f.italic && !face.italic
        });
        return Some(match slanted.filter(|_| italic) {
            Some(real) => Choice {
                face: (**real).clone(),
                faux_bold: bold,
                faux_italic: false,
            },
            None => Choice {
                face: (**face).clone(),
                faux_bold: bold,
                faux_italic: italic && !face.italic,
            },
        });
    }
    let target = if bold { 700 } else { 400 };
    let face = own.iter().min_by_key(|f| {
        (
            f.bold() != bold,
            f.italic != italic,
            f.stretch.abs_diff(5),
            f.weight.abs_diff(target),
        )
    })?;
    Some(Choice {
        face: (**face).clone(),
        faux_bold: bold && !face.bold(),
        faux_italic: italic && !face.italic,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn face(style: &str, weight: u16, italic: bool) -> FaceName {
        FaceName {
            family: "Test".into(),
            postscript: format!("Test-{style}"),
            style: style.into(),
            weight,
            stretch: 5,
            italic,
            oblique: false,
            small_caps: false,
            ascent: 7200,
            capital: 7000,
            depth: 2500,
            rules: Rules::default(),
        }
    }

    #[test]
    fn real_faces_are_used_when_there_are_any() {
        let all = [
            face("Bold", 700, false),
            face("Regular", 400, false),
            face("Italic", 400, true),
            face("Light", 300, false),
        ];
        let pick = |style, b, i| choose(&all, "Test", style, b, i).unwrap();
        assert_eq!(pick("", false, false).face.style, "Regular");
        let bold = pick("", true, false);
        assert_eq!((bold.face.style.as_str(), bold.faux_bold), ("Bold", false));
        let both = pick("", true, true);
        assert_eq!((both.face.style.as_str(), both.faux_italic), ("Bold", true));
        let light = pick("Light", true, true);
        assert_eq!(light.face.style, "Light");
        assert!(light.faux_bold && light.faux_italic);
        assert_eq!(pick("Regular", false, true).face.style, "Italic");
        assert_eq!(pick("Nothing", false, false).face.style, "Regular");
        assert_eq!(choose(&all, "Other", "", false, false), None);
    }

    #[test]
    fn a_single_face_gets_faux_bold_and_italic() {
        let all = [face("Regular", 400, false)];
        let c = choose(&all, "Test", "", true, true).unwrap();
        assert!(c.faux_bold && c.faux_italic);
    }

    #[test]
    fn styles_run_from_light_to_heavy() {
        let all = [
            face("Bold", 700, false),
            face("Regular", 400, false),
            face("Italic", 400, true),
            face("Light", 300, false),
            face("Light", 300, false),
        ];
        assert_eq!(styles(&all, "Test"), ["Light", "Regular", "Italic", "Bold"]);
    }
}
