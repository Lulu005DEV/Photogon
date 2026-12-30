//! Layer comps: saved states of layer visibility, position and appearance.

use serde::{Deserialize, Serialize};

use super::effects::LayerEffects;
use super::{Advanced, Document, LayerId};
use crate::blend::BlendMode;

/// What one layer looked like when the comp was saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompState {
    pub layer: LayerId,
    pub visible: bool,
    pub offset: (i32, i32),
    pub opacity: f32,
    pub blend: BlendMode,
    pub effects: LayerEffects,
    pub advanced: Advanced,
}

/// A saved arrangement. The three flags say which parts it brings back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerComp {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub comment: String,
    pub visibility: bool,
    pub position: bool,
    /// Opacity, blend mode, fill, layer style and Blend If.
    pub appearance: bool,
    pub states: Vec<CompState>,
}

impl Document {
    /// Saves the current state of every layer as a new comp and returns its id.
    pub fn add_comp(&mut self, name: &str, parts: [bool; 3]) -> u32 {
        let id = self.extras.next_comp;
        self.extras.next_comp += 1;
        let states = self.comp_states();
        self.extras.comps.push(LayerComp {
            id,
            name: name.to_owned(),
            comment: String::new(),
            visibility: parts[0],
            position: parts[1],
            appearance: parts[2],
            states,
        });
        id
    }

    fn comp_states(&self) -> Vec<CompState> {
        self.layers()
            .map(|l| CompState {
                layer: l.id,
                visible: l.props.visible,
                offset: l.props.offset,
                opacity: l.props.opacity,
                blend: l.props.blend,
                effects: l.props.effects.clone(),
                advanced: l.props.advanced,
            })
            .collect()
    }

    /// Saves the layers' present state into comp `id`, keeping its flags.
    pub fn update_comp(&mut self, id: u32) -> bool {
        let states = self.comp_states();
        let Some(comp) = self.extras.comps.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        comp.states = states;
        true
    }

    pub fn rename_comp(&mut self, id: u32, name: &str) -> bool {
        match self.extras.comps.iter_mut().find(|c| c.id == id) {
            Some(comp) => {
                comp.name = name.to_owned();
                true
            }
            None => false,
        }
    }

    pub fn remove_comp(&mut self, id: u32) -> bool {
        let before = self.extras.comps.len();
        self.extras.comps.retain(|c| c.id != id);
        self.extras.comps.len() != before
    }

    /// Puts the layers into the state comp `id` saved. Layers made since, and
    /// parts the comp does not cover, are left alone.
    pub fn apply_comp(&mut self, id: u32) -> bool {
        let Some(comp) = self.extras.comps.iter().find(|c| c.id == id).cloned() else {
            return false;
        };
        for state in &comp.states {
            let Some(layer) = self.layer_mut(state.layer) else {
                continue;
            };
            let props = &mut layer.props;
            if comp.visibility {
                props.visible = state.visible;
            }
            if comp.position {
                props.offset = state.offset;
            }
            if comp.appearance {
                props.opacity = state.opacity;
                props.blend = state.blend;
                props.effects = state.effects.clone();
                props.advanced = state.advanced;
            }
        }
        true
    }
}
