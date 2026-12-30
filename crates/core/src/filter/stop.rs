//! Giving up on work that is no longer wanted, and saying how far it is.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// What the thread that waits and the one that works share.
#[derive(Clone, Default)]
pub struct Watch {
    pub stop: Arc<AtomicBool>,
    /// Thousandths that are done; 0 while nothing is known.
    done: Arc<AtomicU32>,
}

impl Watch {
    /// How much is done, from 0 to 1, if the work can tell.
    pub fn done(&self) -> Option<f32> {
        let done = self.done.load(Ordering::Relaxed);
        (done > 0).then_some(done as f32 / 1000.0)
    }
}

thread_local! {
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

/// Runs `work`, whose filters leave off soon after `stop` is set. What they
/// leave is only good to be thrown away.
pub fn until<R>(stop: Arc<AtomicBool>, work: impl FnOnce() -> R) -> R {
    let done = Arc::default();
    watched(Watch { stop, done }, work)
}

/// The same, and it says how far it is on the way.
pub fn watched<R>(watch: Watch, work: impl FnOnce() -> R) -> R {
    let before = WATCH.replace(Some(watch));
    let out = work();
    WATCH.replace(before);
    out
}

pub(super) fn wanted() -> bool {
    let on = |w: &Watch| !w.stop.load(Ordering::Relaxed);
    WATCH.with_borrow(|w| w.as_ref().is_none_or(on))
}

/// Notes that `share` of the work is done, 0 to 1.
pub(super) fn note(share: f32) {
    let done = (share.clamp(0.0, 1.0) * 1000.0) as u32;
    WATCH.with_borrow(|w| {
        if let Some(w) = w {
            w.done.store(done, Ordering::Relaxed);
        }
    });
}
