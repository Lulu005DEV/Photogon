//! Transforming one smart object: the box is that of its original, and what
//! is kept is where the original goes, so nothing is ever worked out from
//! pixels that were changed before.

use egui::{Pos2, pos2};
use kurbo::{Affine, Point};
use photogon_core::doc::{Bend, SmartSpec};
use photogon_core::transform::{Deform, Lattice};
use photogon_core::{Document, IRect, LayerId, LayerKind};

use super::{Base, Mode, Session};

/// How the smart object lay on the canvas when the transform began.
#[derive(Clone, Debug)]
pub struct Own {
    pub map: Affine,
    pub bend: Option<Bend>,
    pub size: IRect,
}

impl Own {
    /// `None` unless `layers` is a single smart object whose box can be shown.
    pub(super) fn of(doc: &Document, layers: &[LayerId]) -> Option<Self> {
        let [id] = layers else {
            return None;
        };
        let (map, bend) = doc.smart_place(*id)?;
        let size = doc.source_of(*id)?.area();
        let shown = !matches!(bend, Some(Bend::Points { .. }));
        let live = matches!(doc.layer(*id)?.props.kind, LayerKind::Smart(_));
        (live && shown && map.determinant().abs() > 1e-6).then_some(Self { map, bend, size })
    }

    /// What Free Transform's box holds.
    pub(super) fn base(&self) -> Base {
        match &self.bend {
            Some(Bend::Corners(q)) => Base::Corners(q.map(|p| pos2(p[0] as f32, p[1] as f32))),
            Some(Bend::Surface(grid)) => Base::Surface(Box::new(grid.clone())),
            _ => Base::Plain,
        }
    }

    fn spec(&self) -> SmartSpec {
        let mut spec = SmartSpec::new(0, self.map.as_coeffs());
        spec.bend.clone_from(&self.bend);
        spec
    }

    /// Corners on the canvas, as the way the original goes: as simple as
    /// it can be said.
    fn cornered(&self, quad: [Pos2; 4]) -> (Affine, Option<Bend>) {
        let q = quad.map(|p| (f64::from(p.x), f64::from(p.y)));
        let bent = (q[0].0 + q[2].0 - q[1].0 - q[3].0)
            .abs()
            .max((q[0].1 + q[2].1 - q[1].1 - q[3].1).abs());
        let (w, h) = (f64::from(self.size.w), f64::from(self.size.h));
        if bent < 1e-3 {
            let across = ((q[1].0 - q[0].0) / w, (q[1].1 - q[0].1) / w);
            let down = ((q[3].0 - q[0].0) / h, (q[3].1 - q[0].1) / h);
            let map = Affine::new([across.0, across.1, down.0, down.1, q[0].0, q[0].1]);
            return (map, None);
        }
        let back = self.map.inverse();
        let corners = q.map(|p| {
            let p = back * Point::new(p.0, p.1);
            [p.x, p.y]
        });
        (self.map, Some(Bend::Corners(corners)))
    }

    fn surface(&self, grid: &Lattice) -> (Affine, Option<Bend>) {
        let bend = Bend::Surface(grid.moved(self.map.inverse()));
        (self.map, Some(bend))
    }
}

impl Session {
    /// Where the smart object now goes, in the modes that look at the
    /// original.
    pub(super) fn placed(&self) -> Option<(Affine, Option<Bend>)> {
        let own = self.own.as_ref()?;
        Some(match (self.mode, &self.base) {
            (Mode::Free, Base::Plain) => (self.map(), None),
            (Mode::Free, Base::Corners(q)) => {
                let q = q.map(|p| [f64::from(p.x), f64::from(p.y)]);
                (self.map(), Some(Bend::Corners(q)))
            }
            (Mode::Free, Base::Surface(grid)) => {
                (self.map(), Some(Bend::Surface((**grid).clone())))
            }
            (Mode::Warp, _) => own.surface(&self.grid),
            _ => own.cornered(self.quad),
        })
    }

    /// What that does to the canvas.
    pub(super) fn way(&self) -> Option<Deform> {
        let own = self.own.as_ref()?;
        let (map, bend) = self.placed()?;
        let mut to = SmartSpec::new(0, map.as_coeffs());
        to.bend = bend;
        own.spec().way_to(&to, own.size)
    }
}
