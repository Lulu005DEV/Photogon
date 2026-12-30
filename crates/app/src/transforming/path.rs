//! Free Transform on a path: the whole of it, or what is picked with the
//! path tools.

use photogon_core::doc::PenPath;
use photogon_core::transform::Deform;
use photogon_core::{Document, IRect};

use crate::app::PhotogonApp;
use crate::tools::path_place::Place;
use crate::tools::path_place::Spot;
use crate::tools::{Tool, path_place};

/// The points that change, and where their path is.
#[derive(Clone, Debug)]
pub struct Points {
    place: Place,
    picked: Vec<Spot>,
    /// Single points were picked, not whole parts.
    single: bool,
}

fn is_path_tool(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Pen
            | Tool::FreeformPen
            | Tool::CurvaturePen
            | Tool::AddAnchor
            | Tool::DeleteAnchor
            | Tool::ConvertPoint
            | Tool::PathSelect
            | Tool::DirectSelect
    )
}

impl Points {
    /// The current path, while a path tool is chosen. A shape layer of which
    /// nothing is picked is transformed as a layer, so that it stays live.
    pub fn of(app: &PhotogonApp) -> Option<Self> {
        let tab = app.tab()?;
        if !is_path_tool(app.tools.current) {
            return None;
        }
        let pen = &app.tools.pen;
        let path = pen.current(tab)?;
        let place = pen.place(tab);
        let all = path.subpaths.iter().enumerate();
        let all = all.flat_map(|(s, sub)| (0..sub.anchors.len()).map(move |i| (s, i)));
        let picked: Vec<Spot> = all.clone().filter(|s| pen.pick.has(*s)).collect();
        if picked.is_empty() && matches!(place, path_place::Place::Shape(_)) {
            return None;
        }
        let single = !pen.pick.spots.is_empty();
        let picked = if picked.is_empty() {
            all.collect()
        } else {
            picked
        };
        (!picked.is_empty()).then_some(Self {
            place,
            picked,
            single,
        })
    }

    pub fn step(&self) -> &'static str {
        if self.single {
            "Free Transform Points"
        } else {
            "Free Transform Path"
        }
    }

    /// The box round them.
    pub fn bounds(&self, doc: &Document) -> Option<IRect> {
        let path = self.place.read(doc)?;
        let part = self.only(&path);
        let r = kurbo::Shape::bounding_box(&photogon_core::vector::bez_of(&part.commands()));
        let r = IRect::from_corners(
            r.x0.floor() as i32,
            r.y0.floor() as i32,
            r.x1.ceil() as i32,
            r.y1.ceil() as i32,
        );
        Some(IRect::new(r.x, r.y, r.w.max(1), r.h.max(1)))
    }

    /// The picked points as a path of their own.
    fn only(&self, path: &PenPath) -> PenPath {
        let mut out = path.clone();
        for (s, sub) in out.subpaths.iter_mut().enumerate() {
            let mut i = 0;
            sub.anchors.retain(|_| {
                i += 1;
                self.picked.contains(&(s, i - 1))
            });
        }
        out.subpaths.retain(|s| !s.anchors.is_empty());
        out
    }

    pub fn change(&self, doc: &mut Document, map: &Deform) -> bool {
        let Some(mut path) = self.place.open(doc) else {
            return false;
        };
        let carry = |p: [f32; 2]| {
            let p = [f64::from(p[0]), f64::from(p[1])];
            let q = match map {
                Deform::Affine(a) => {
                    let q = *a * kurbo::Point::new(p[0], p[1]);
                    [q.x, q.y]
                }
                Deform::Mesh(mesh) => mesh.carry(p),
            };
            [q[0] as f32, q[1] as f32]
        };
        for (s, i) in &self.picked {
            let sub = path.subpaths.get_mut(*s);
            if let Some(a) = sub.and_then(|s| s.anchors.get_mut(*i)) {
                (a.point, a.before, a.after) = (carry(a.point), carry(a.before), carry(a.after));
            }
        }
        true
    }
}

/// The name of the Free Transform command for what it would work on.
pub fn name(app: &PhotogonApp) -> &'static str {
    match Points::of(app) {
        Some(p) => p.step(),
        None => "Free Transform",
    }
}

pub fn ready(app: &PhotogonApp) -> bool {
    Points::of(app).is_some()
}
