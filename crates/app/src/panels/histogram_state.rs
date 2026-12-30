//! What the Histogram panel keeps between frames: its choices and the counts.

use std::sync::mpsc::{Receiver, channel};

use photogon_core::LayerId;
use photogon_core::adjust::{self, Histogram};
use photogon_core::mode::ColorMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// All of them over each other.
    All,
    /// One channel of the picture, counted from 1.
    One(usize),
    Luminosity,
}

impl Channel {
    /// The choices for a color mode, with their names.
    pub fn list(mode: &ColorMode) -> Vec<(Self, &'static str)> {
        let names = mode.channel_names();
        if names.len() == 1 {
            return vec![(Self::Luminosity, names[0])];
        }
        let each = names.iter().enumerate().skip(1);
        let mut list: Vec<_> = each.map(|(i, n)| (Self::One(i), *n)).collect();
        // Lab has no view of its three channels as one.
        if *mode != ColorMode::Lab {
            list.insert(0, (Self::All, names[0]));
            list.push((Self::Luminosity, "Luminosity"));
        }
        list
    }

    /// This, or the first choice if the mode does not have it.
    pub fn fitting(self, mode: &ColorMode) -> Self {
        let list = Self::list(mode);
        let has = list.iter().any(|(c, _)| *c == self);
        if has { self } else { list[0].0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Entire,
    Layer,
}

/// Which pixels are counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counted {
    Picture,
    Layer(LayerId),
    /// What an adjustment layer works on: everything below it.
    Below(LayerId),
}

/// Which counts these are for: tab, history state, steps done, pixels.
pub type Key = (u64, u64, usize, Counted);

pub struct State {
    pub channel: Channel,
    pub source: Source,
    data: Option<(Key, Histogram)>,
    asked: Option<Key>,
    incoming: Option<Receiver<(Key, Histogram)>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            channel: Channel::All,
            source: Source::Entire,
            data: None,
            asked: None,
            incoming: None,
        }
    }
}

impl State {
    /// Takes in what the counting thread has finished.
    pub fn poll(&mut self) {
        let Some(rx) = &self.incoming else {
            return;
        };
        if let Ok(done) = rx.try_recv() {
            self.data = Some(done);
            self.asked = None;
            self.incoming = None;
        }
    }

    /// The counts, if they are for this key; starts counting if not.
    pub fn counts(
        &mut self,
        ctx: &egui::Context,
        doc: &photogon_core::Document,
        key: Key,
    ) -> Option<&Histogram> {
        if self.data.as_ref().is_some_and(|(k, _)| *k == key) {
            return self.data.as_ref().map(|(_, h)| h);
        }
        if self.asked != Some(key) {
            let (tx, rx) = channel();
            let (doc, ctx) = (doc.clone(), ctx.clone());
            std::thread::spawn(move || {
                let counts = match key.3 {
                    Counted::Picture => adjust::histogram(&doc, None),
                    Counted::Layer(id) => adjust::histogram(&doc, Some(id)),
                    Counted::Below(id) => adjust::histogram(&doc.only_below(id), None),
                };
                // The panel may have moved on; nobody is listening then.
                let _ = tx.send((key, counts));
                ctx.request_repaint();
            });
            self.incoming = Some(rx);
            self.asked = Some(key);
        }
        // The last counts stay on screen until the new ones arrive.
        self.data.as_ref().map(|(_, h)| h)
    }

    /// Forgets the counts so the next frame counts again.
    pub fn refresh(&mut self) {
        self.data = None;
        self.asked = None;
        self.incoming = None;
    }
}
