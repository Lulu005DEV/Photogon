//! The question what is under the pointer. Its answers come one after
//! another: a part, and then the larger things that belongs to.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::Context;
use photogon_ai::{Kit, Map};

use super::finder::Look;
use super::finder::Of;
use super::{edge, find};

pub(super) struct Growing {
    pub of: Of,
    answers: Receiver<Map>,
    stop: Arc<AtomicBool>,
}

impl Drop for Growing {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What came in since the last look.
pub(super) enum News {
    Nothing,
    Larger(Map),
    /// There is no more to come, after perhaps a last answer.
    Done(Option<Map>),
}

impl Growing {
    /// Asks about the point `at` of a picture of this `size`.
    pub fn ask(
        ctx: &Context,
        kit: Arc<Kit>,
        look: Look,
        of: Of,
        (at, size): ((f32, f32), (f32, f32)),
    ) -> Self {
        let (sender, answers) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (ctx, given_up) = (ctx.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut last: Vec<f32> = Vec::new();
            let place = (at.0 / size.0, at.1 / size.1);
            let say = |m: Map| {
                if m.data != last {
                    if let Some(map) = edge::shown(&look.small, &m, place) {
                        // Nobody listens once the program is closed.
                        let _ = sender.send(map);
                        ctx.request_repaint();
                    }
                    last = m.data;
                }
                !given_up.load(Ordering::Relaxed)
            };
            // A model that fails finds nothing; choosing with it says why.
            let _ = kit
                .click()
                .and_then(|model| find::at_point(&model, &look.seen, at, say));
            ctx.request_repaint();
        });
        Self { of, answers, stop }
    }

    pub fn news(&self) -> News {
        let mut newest = None;
        loop {
            match self.answers.try_recv() {
                Ok(m) => newest = Some(m),
                Err(TryRecvError::Disconnected) => return News::Done(newest),
                Err(TryRecvError::Empty) => {
                    return newest.map_or(News::Nothing, News::Larger);
                }
            }
        }
    }
}
