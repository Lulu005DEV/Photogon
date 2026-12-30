//! The frame timeline: every frame is a saved state of the layers (which are
//! shown, how opaque they are and where they sit) with a time to stay on screen.

use serde::{Deserialize, Serialize};

use super::{Document, LayerId};

/// Frames one document may hold; a longer GIF is cut at this many on import.
pub const MAX_FRAMES: usize = 1000;
/// The shortest and longest time one frame may stay.
pub const MIN_DELAY_MS: u32 = 10;
pub const MAX_DELAY_MS: u32 = 60_000;
/// What a new frame stays for.
pub const DEFAULT_DELAY_MS: u32 = 100;
/// The most frames one tween adds.
pub const MAX_TWEEN: usize = 100;

/// What one layer looked like in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameLayer {
    pub layer: LayerId,
    pub visible: bool,
    pub opacity: f32,
    pub offset: (i32, i32),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub delay_ms: u32,
    pub layers: Vec<FrameLayer>,
}

/// The frames of a document, in playing order. No frames means no animation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    pub frames: Vec<Frame>,
    /// How many times it plays, or `None` for ever.
    pub loops: Option<u32>,
}

impl Timeline {
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// How long one play takes, in milliseconds.
    pub fn duration_ms(&self) -> u64 {
        self.frames.iter().map(|f| u64::from(f.delay_ms)).sum()
    }
}

fn clamp_delay(ms: u32) -> u32 {
    ms.clamp(MIN_DELAY_MS, MAX_DELAY_MS)
}

impl Document {
    fn layer_states(&self) -> Vec<FrameLayer> {
        self.layers()
            .map(|l| FrameLayer {
                layer: l.id,
                visible: l.props.visible,
                opacity: l.props.opacity,
                offset: l.props.offset,
            })
            .collect()
    }

    /// Adds a frame that holds the layers as they are now, so that it comes
    /// out at `at` (the end, if that is past the last frame). Returns where it
    /// went, or `None` when the timeline is full.
    pub fn add_frame(&mut self, at: usize, delay_ms: u32) -> Option<usize> {
        let frames = &mut self.extras.timeline.frames;
        if frames.len() >= MAX_FRAMES {
            return None;
        }
        let at = at.min(frames.len());
        let layers = self.layer_states();
        self.extras.timeline.frames.insert(
            at,
            Frame {
                delay_ms: clamp_delay(delay_ms),
                layers,
            },
        );
        Some(at)
    }

    /// Copies frame `i` and puts the copy after it.
    pub fn duplicate_frame(&mut self, i: usize) -> Option<usize> {
        let frames = &mut self.extras.timeline.frames;
        if frames.len() >= MAX_FRAMES {
            return None;
        }
        let copy = frames.get(i)?.clone();
        frames.insert(i + 1, copy);
        Some(i + 1)
    }

    /// Replaces the timeline's frames with one for each top-level layer, the
    /// lowest first, each showing only its layer for `delay_ms`. Returns how
    /// many frames there are now. The first frame is shown afterwards.
    pub fn frames_from_layers(&mut self, delay_ms: u32) -> usize {
        let ids: Vec<LayerId> = self.root().iter().copied().take(MAX_FRAMES).collect();
        self.extras.timeline.frames.clear();
        for (n, _) in ids.iter().enumerate() {
            for (i, id) in ids.iter().enumerate() {
                if let Some(layer) = self.layer_mut(*id) {
                    layer.props.visible = i == n;
                }
            }
            self.add_frame(usize::MAX, delay_ms);
        }
        self.show_frame(0);
        self.extras.timeline.frames.len()
    }

    /// Stores how the layers are now in frame `i`.
    pub fn update_frame(&mut self, i: usize) -> bool {
        let layers = self.layer_states();
        match self.extras.timeline.frames.get_mut(i) {
            Some(frame) => {
                frame.layers = layers;
                true
            }
            None => false,
        }
    }

    pub fn remove_frame(&mut self, i: usize) -> bool {
        let frames = &mut self.extras.timeline.frames;
        if i >= frames.len() {
            return false;
        }
        frames.remove(i);
        true
    }

    pub fn set_frame_delay(&mut self, i: usize, delay_ms: u32) -> bool {
        match self.extras.timeline.frames.get_mut(i) {
            Some(frame) => {
                frame.delay_ms = clamp_delay(delay_ms);
                true
            }
            None => false,
        }
    }

    /// Moves frame `from` so that it ends up at `to`.
    pub fn move_frame(&mut self, from: usize, to: usize) -> bool {
        let frames = &mut self.extras.timeline.frames;
        if from >= frames.len() || to >= frames.len() {
            return false;
        }
        let frame = frames.remove(from);
        frames.insert(to, frame);
        true
    }

    pub fn set_loops(&mut self, loops: Option<u32>) {
        self.extras.timeline.loops = loops.map(|n| n.clamp(1, 65_535));
    }

    /// Puts the layers into the state frame `i` saved. Layers made since are
    /// left as they are.
    pub fn show_frame(&mut self, i: usize) -> bool {
        let Some(frame) = self.extras.timeline.frames.get(i).cloned() else {
            return false;
        };
        for state in &frame.layers {
            if let Some(layer) = self.layer_mut(state.layer) {
                layer.props.visible = state.visible;
                layer.props.opacity = state.opacity;
                layer.props.offset = state.offset;
            }
        }
        true
    }

    /// A copy of the document as frame `i` shows it. The copy shares its
    /// pixels with this one, so it costs little.
    pub fn frame_document(&self, i: usize) -> Option<Document> {
        let mut copy = self.clone();
        copy.show_frame(i).then_some(copy)
    }

    /// Puts `count` frames between frame `i` and the one after it, each a step
    /// of the way from one to the other: opacity and position change evenly,
    /// and a layer shown in only one of the two fades in or out. Each new
    /// frame stays as long as frame `i` does. Returns how many were added.
    pub fn tween(&mut self, i: usize, count: usize) -> usize {
        let frames = &self.extras.timeline.frames;
        let (Some(a), Some(b)) = (frames.get(i).cloned(), frames.get(i + 1)) else {
            return 0;
        };
        let count = count
            .min(MAX_TWEEN)
            .min(MAX_FRAMES.saturating_sub(frames.len()));
        let mut added = Vec::with_capacity(count);
        for step in 1..=count {
            let t = step as f32 / (count + 1) as f32;
            let layers = a
                .layers
                .iter()
                .map(
                    |from| match b.layers.iter().find(|l| l.layer == from.layer) {
                        Some(to) => blend(from, to, t),
                        None => *from,
                    },
                )
                .collect();
            added.push(Frame {
                delay_ms: a.delay_ms,
                layers,
            });
        }
        let n = added.len();
        self.extras.timeline.frames.splice(i + 1..i + 1, added);
        n
    }
}

fn blend(from: &FrameLayer, to: &FrameLayer, t: f32) -> FrameLayer {
    let mix = |a: f32, b: f32| a + (b - a) * t;
    let (visible, opacity) = match (from.visible, to.visible) {
        (true, true) => (true, mix(from.opacity, to.opacity)),
        (true, false) => (true, mix(from.opacity, 0.0)),
        (false, true) => (true, mix(0.0, to.opacity)),
        (false, false) => (false, from.opacity),
    };
    FrameLayer {
        layer: from.layer,
        visible,
        opacity,
        offset: (
            mix(from.offset.0 as f32, to.offset.0 as f32).round() as i32,
            mix(from.offset.1 as f32, to.offset.1 as f32).round() as i32,
        ),
    }
}
