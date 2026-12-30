//! What a PSD says about its texts in one place for the whole file: the
//! paths they run along, optical kerning and most OpenType switches.

use kurbo::{CubicBez, ParamCurve, ParamCurveArclen, Point};

use super::engine_in::{Value as V, read};
use super::raw::Raw;
use crate::doc::{AutoKern, CharStyle, PathCmd, TextAlign, TextPath, TextSpec};

pub struct Texts(Option<V>);

/// OpenType switches by their number in a style.
const SWITCHES: [(&str, &str); 4] = [
    ("23", "frac"),
    ("24", "ordn"),
    ("28", "salt"),
    ("30", "onum"),
];

/// The path in the text's own space, and how far along it `u` (a piece and
/// a part of it) lies.
fn curve(frame: &V) -> Option<(Vec<PathCmd>, Vec<CubicBez>)> {
    let mut m = frame.at("2.2").map(V::numbers).unwrap_or_default();
    if m.len() < 6 {
        m = vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    }
    let place = |x: f64, y: f64| Point::new(x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5]);
    let all: Vec<Point> = frame
        .at("1.0")
        .map(V::numbers)
        .unwrap_or_default()
        .chunks_exact(2)
        .map(|p| place(p[0], p[1]))
        .collect();
    let pieces: Vec<CubicBez> = all
        .chunks_exact(4)
        .map(|p| CubicBez::new(p[0], p[1], p[2], p[3]))
        .collect();
    let f = |p: Point| [p.x as f32, p.y as f32];
    let mut out = vec![PathCmd::Move(f(pieces.first()?.p0))];
    out.extend(
        pieces
            .iter()
            .map(|c| PathCmd::Cubic(f(c.p1), f(c.p2), f(c.p3))),
    );
    Some((out, pieces))
}

fn length(pieces: &[CubicBez], u: f64) -> f64 {
    let whole = (u.max(0.0) as usize).min(pieces.len());
    let before: f64 = pieces[..whole].iter().map(|c| c.arclen(0.01)).sum();
    let rest = pieces.get(whole).map_or(0.0, |c| {
        c.subsegment(0.0..(u - whole as f64).clamp(0.0, 1.0))
            .arclen(0.01)
    });
    before + rest
}

impl Texts {
    pub fn new(raw: &Raw<'_>) -> Self {
        Self(raw.block(b"Txt2").map(read))
    }

    fn text(&self, index: usize) -> Option<&V> {
        self.0.as_ref()?.at(&format!("1.1.{index}"))
    }

    fn frame(&self, index: usize) -> Option<&V> {
        let own = self
            .text(index)?
            .at("1.0.0.0")
            .and_then(V::number)
            .unwrap_or(index as f64);
        self.0.as_ref()?.at(&format!("0.8.0.{}.0", own as usize))
    }

    /// The path a text runs along.
    pub fn path(&self, index: usize, align: TextAlign) -> Option<TextPath> {
        let frame = self.frame(index)?;
        if frame.at("2.0").and_then(V::number) != Some(2.0) {
            return None;
        }
        let (commands, pieces) = curve(frame)?;
        let range = frame.at("2.6").map(V::numbers).unwrap_or_default();
        // Below zero is where Photoshop starts by itself: on a closed path that
        // is its last point, on an open one its first.
        let ends = (pieces.first()?.p0, pieces.last()?.p3);
        let last = if ends.0.distance(ends.1) < 0.01 {
            pieces.len() as f64 - 1.0
        } else {
            0.0
        };
        let first = range.first().copied().filter(|v| *v >= 0.0);
        let from = length(&pieces, first.unwrap_or(last));
        let end = range.get(1).copied().filter(|v| *v >= 0.0);
        let to = length(&pieces, end.unwrap_or(f64::MAX));
        let start = match align {
            TextAlign::Center | TextAlign::JustifyCenter => (from + to) / 2.0,
            TextAlign::Right | TextAlign::JustifyRight => to,
            _ => from,
        };
        Some(TextPath {
            commands,
            start: start as f32,
            flip: frame.at("2.11.0").is_some_and(V::on),
            dynamic: None,
        })
    }

    /// Switches that only this place knows.
    pub fn switches(&self, index: usize, spec: &mut TextSpec) {
        let Some(V::Row(runs)) = self.text(index).and_then(|t| t.at("0.6.0")) else {
            return;
        };
        let chars: Vec<char> = spec.text.chars().collect();
        let mut from = 0;
        for run in runs {
            let mut left = run.at("1").and_then(V::number).unwrap_or(0.0) as usize;
            let mut to = from;
            while left > 0 && to < chars.len() {
                left = left.saturating_sub(chars[to].len_utf16());
                to += 1;
            }
            if let Some(sheet) = run.at("0.0.6") {
                self.switch(sheet, from..to, spec);
            }
            from = to;
        }
    }

    fn switch(&self, sheet: &V, range: std::ops::Range<usize>, spec: &mut TextSpec) {
        let kern = match sheet.at("11").and_then(V::number) {
            Some(0.0) => Some(AutoKern::Off),
            Some(2.0) => Some(AutoKern::Optical),
            _ => None,
        };
        let more = SWITCHES
            .iter()
            .filter(|(key, _)| sheet.at(key).is_some_and(V::on));
        let more: Vec<String> = more.map(|(_, tag)| (*tag).to_owned()).collect();
        if range.is_empty() || kern.is_none() && more.is_empty() {
            return;
        }
        let mut patch = CharStyle {
            auto_kern: kern,
            ..CharStyle::default()
        };
        if !more.is_empty() {
            let mut all = spec.style_at(range.start).features.unwrap_or_default();
            all.extend(more);
            patch.features = Some(all);
        }
        spec.style_range(range, &patch);
    }
}

/// The font of a text whose runs name none: that of the normal style in the
/// text's own settings.
pub fn normal_font(settings: &[u8]) -> Option<String> {
    let key = b"EngineDatatdta";
    let from = settings.windows(key.len()).position(|w| w == key)? + key.len() + 4;
    let all = read(settings.get(from..)?);
    let resources = all.at("ResourceDict")?;
    let sheet = resources.at("TheNormalStyleSheet")?.number()?;
    let font = resources
        .at(&format!("StyleSheetSet.{sheet}.StyleSheetData.Font"))?
        .number()?;
    match resources.at(&format!("FontSet.{font}.Name"))? {
        V::Text(name) => Some(name.clone()),
        _ => None,
    }
}
