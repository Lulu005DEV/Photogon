//! Type on a path: a click on the picked path with the Type tool starts text
//! there, along it.

use kurbo::Point;
use photogon_core::doc::{TextPath, TextSpec};
use photogon_core::text::TextLine;

use crate::app::PhotogonApp;
use crate::tools::Tool;

/// How near the pointer has to be, in points on the screen.
const REACH: f64 = 6.0;

/// The line under a point of the picture, with text starting at that point.
pub(super) fn line_at(app: &PhotogonApp, (x, y): (f32, f32)) -> Option<TextPath> {
    let types = matches!(app.tools.current, Tool::Text | Tool::TypeMask);
    let tab = app.tab().filter(|_| types)?;
    let path = app.tools.pen.shown(tab)?;
    let line = TextPath {
        commands: path.commands(),
        start: 0.0,
        flip: false,
        dynamic: None,
    };
    let mut spec = TextSpec {
        on_path: Some(line),
        ..TextSpec::default()
    };
    let whole = TextLine::of(&spec)?;
    let at = Point::new(f64::from(x), f64::from(y));
    let part = whole.nearest(at);
    let far = (whole.at(part).0 - at).hypot() * f64::from(tab.view.scale());
    let mut line = spec.on_path.take()?;
    line.start = part * whole.total();
    (far <= REACH).then_some(line)
}

/// Whether a click here would start text along the path.
pub fn over_path(app: &PhotogonApp) -> bool {
    app.tools.text.is_none() && app.tools.hover.is_some_and(|at| line_at(app, at).is_some())
}
