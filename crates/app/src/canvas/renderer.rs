//! A background thread that composites dirty tiles from document snapshots.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use egui::Context;
use photogon_core::Document;
use photogon_core::cms::ViewSettings;
use photogon_core::composite::Part;

use super::render_work::Worker;
pub use super::render_work::{Drawn, Rendered};

pub(super) struct Request {
    pub tab: u64,
    pub doc: Document,
    pub tiles: Vec<Part>,
    pub view: ViewSettings,
    pub level: u8,
    /// See `composite::small`: soon there, and not quite the picture.
    pub quick: bool,
}

enum Order {
    Draw(Box<Request>),
    /// A tab was closed.
    Forget,
}

pub struct Renderer {
    orders: Sender<Order>,
    results: Receiver<Rendered>,
    pending: usize,
    ctx: Context,
}

impl Renderer {
    pub fn new(ctx: &Context) -> Self {
        let (orders, inbox) = channel::<Order>();
        let (outbox, results) = channel::<Rendered>();
        let kept = ctx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut worker = Worker::default();
            for order in inbox {
                let done = match order {
                    Order::Draw(request) => worker.draw(*request),
                    Order::Forget => {
                        worker.forget();
                        continue;
                    }
                };
                if outbox.send(done).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            orders,
            results,
            pending: 0,
            ctx: kept,
        }
    }

    /// Queues tiles; returns false if the worker has stopped.
    pub fn submit(
        &mut self,
        tab: u64,
        doc: Document,
        tiles: Vec<Part>,
        view: ViewSettings,
        level: u8,
        quick: bool,
    ) -> bool {
        let request = Request {
            tab,
            doc,
            tiles,
            view,
            level,
            quick,
        };
        let sent = self.orders.send(Order::Draw(Box::new(request))).is_ok();
        self.pending += usize::from(sent);
        sent
    }

    /// Lets go of the small copies it keeps.
    pub fn forget(&self) {
        let _ = self.orders.send(Order::Forget);
    }

    /// Has a frame drawn later, to ask for what waits until then.
    pub fn later(&self, wait: Duration) {
        self.ctx.request_repaint_after(wait);
    }

    pub fn finished(&mut self) -> Vec<Rendered> {
        let done: Vec<Rendered> = self.results.try_iter().collect();
        self.pending = self.pending.saturating_sub(done.len());
        done
    }

    /// Waits for the next tiles, but no longer than `most`.
    pub fn wait(&mut self, most: Duration) -> Option<Rendered> {
        let done = self.results.recv_timeout(most).ok()?;
        self.pending = self.pending.saturating_sub(1);
        Some(done)
    }

    pub fn is_busy(&self) -> bool {
        self.pending > 0
    }
}
