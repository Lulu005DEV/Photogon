//! Windows Ink by way of `octotablet`.

use std::panic::{AssertUnwindSafe, catch_unwind};

use octotablet::events::{Event, ToolEvent};
use octotablet::tool::Type;
use octotablet::{Builder, Manager};

use super::Word;

#[derive(Default)]
pub struct Ink {
    manager: Option<Manager>,
    /// It did not work once, so it is not tried again.
    failed: bool,
}

impl Ink {
    pub fn start(&mut self, frame: &eframe::Frame) {
        if self.manager.is_some() || self.failed {
            return;
        }
        let Some(window) = frame.winit_window() else {
            return;
        };
        let builder = Builder::new().emulate_tool_from_mouse(false);
        // Without Windows Ink the crate gives up with a panic.
        let made = catch_unwind(AssertUnwindSafe(|| builder.build_shared(window)));
        self.manager = made.ok().and_then(Result::ok);
        self.failed = self.manager.is_none();
        if self.failed {
            log::warn!("Windows Ink is not there, so a pen's lean and turn are not known.");
        }
    }

    pub fn stop(&mut self) {
        self.manager = None;
    }

    /// Hands on what the pen has said since the last call. True when it has
    /// said anything.
    pub fn words(&mut self, mut hear: impl FnMut(Word)) -> bool {
        let Some(manager) = &mut self.manager else {
            return false;
        };
        let mut any = false;
        let mut lost = false;
        match manager.pump() {
            Ok(events) => {
                for event in events {
                    let Event::Tool { tool, event } = event else {
                        continue;
                    };
                    let word = match event {
                        ToolEvent::In { .. } => Word::Near {
                            eraser: tool.tool_type == Some(Type::Eraser),
                        },
                        ToolEvent::Out | ToolEvent::Removed => Word::Away,
                        ToolEvent::Pose(p) => {
                            let slider = p.slider.get().map(|v| (v + 1.0) / 2.0);
                            Word::Held {
                                pressure: p.pressure.get(),
                                tilt: p.tilt,
                                roll: p.roll.get(),
                                // The wheel of an airbrush comes as either.
                                wheel: slider.or(p.button_pressure.get()),
                            }
                        }
                        _ => continue,
                    };
                    any = true;
                    hear(word);
                }
            }
            Err(e) => {
                log::warn!("Windows Ink stopped: {e}");
                lost = true;
            }
        }
        if lost {
            self.manager = None;
            self.failed = true;
        }
        any
    }
}
