//! Filling holes with the model.

use std::sync::{Arc, OnceLock};

use photogon_ai::fill::{Filler as Model, SIDE};
use photogon_ai::{Kit, Map, Picture};
use photogon_core::paint::Filler;

/// Hands squares to the model, which is opened by the first one.
#[derive(Debug)]
pub struct ByModel {
    kit: Arc<Kit>,
    model: OnceLock<Option<Arc<Model>>>,
    problem: OnceLock<String>,
}

impl ByModel {
    pub fn new(kit: Arc<Kit>) -> Self {
        Self {
            kit,
            model: OnceLock::new(),
            problem: OnceLock::new(),
        }
    }

    /// Why the model could not do it, once the work is done.
    pub fn problem(&self) -> Option<String> {
        self.problem.get().map(|e| super::find::instead(e))
    }

    fn keep<T>(&self, made: photogon_ai::Result<T>) -> Option<T> {
        made.map_err(|e| self.problem.get_or_init(|| e.to_string()))
            .ok()
    }
}

impl Filler for ByModel {
    fn side(&self) -> usize {
        SIDE
    }

    fn fill(&self, rgb: Vec<[f32; 3]>, hole: &[bool]) -> Option<Vec<[f32; 3]>> {
        let open = || self.keep(self.kit.fill());
        let model = self.model.get_or_init(open).as_ref()?;
        let (w, h) = (SIDE, SIDE);
        let data = hole.iter().map(|h| f32::from(*h)).collect();
        let filled = model.square(&Picture { w, h, rgb }, &Map { w, h, data });
        self.keep(filled).map(|p| p.rgb)
    }
}
