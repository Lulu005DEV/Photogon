//! What only a Mac needs: the menu at the top of the screen, and hearing from
//! the Finder and the Dock. UNTESTED: no Mac has been near this code.

use std::sync::Arc;

use eframe::NativeOptions;
use egui::{Context, ViewportCommand};
use fmv_macos_events::{Event, Inbox, Registration};
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use objc2_app_kit::{NSEvent, NSEventModifierFlags};
use winit::platform::macos::EventLoopBuilderExtMacOS;

use crate::arrivals::{Arrival, Source};

const QUIT: &str = "quit";

/// The window library brings a menu of its own, whose Quit ends the program
/// at once. Unsaved work has to be asked about first.
pub fn without_ready_made_menu(options: &mut NativeOptions) {
    options.event_loop_builder = Some(Box::new(|builder| {
        builder.with_default_menu(false);
    }));
}

/// Puts up Photogon's own: Services and Quit. Everything else is in the
/// window, as on the other systems.
pub fn put_up_menu(ctx: &Context) -> Result<(), muda::Error> {
    let quit = MenuItem::with_id(
        QUIT,
        "Quit Photogon",
        true,
        Some(Accelerator::new(Modifiers::META, Code::KeyQ)),
    );
    let own = Submenu::with_items(
        "Photogon",
        true,
        &[
            &PredefinedMenuItem::services(None),
            &PredefinedMenuItem::separator(),
            &quit,
        ],
    )?;
    let menu = Menu::with_items(&[&own])?;
    menu.init_for_nsapp();
    // It is there for as long as the program runs.
    std::mem::forget(menu);
    let ctx = ctx.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if event.id() == QUIT {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            ctx.request_repaint();
        }
    })));
    Ok(())
}

/// Hears of the files that the Finder wants opened and of Quit in the Dock's
/// menu. To be kept until the program ends, and made before its window: the
/// file that started Photogon comes very early.
pub struct Ear {
    _kept: Registration,
    pub heard: Heard,
}

/// What came so far.
#[derive(Clone)]
pub struct Heard(Inbox);

impl Ear {
    pub fn open() -> Self {
        let (kept, inbox) = Registration::install();
        Self {
            _kept: kept,
            heard: Heard(inbox),
        }
    }
}

impl Heard {
    /// For the program to ask in every frame. Something new wakes it.
    pub fn source(self, ctx: &Context) -> Source {
        let ctx = ctx.clone();
        self.0.set_wake(move || ctx.request_repaint());
        Box::new(move || {
            let heard = self.0.drain().into_iter().filter_map(|event| match event {
                Event::Open(paths) => Some(Arrival::Open(paths)),
                Event::Quit => Some(Arrival::Quit),
                _ => None,
            });
            heard.collect()
        })
    }
}

/// Whether Caps Lock is on. The window library does not tell on a Mac.
pub fn caps_lock() -> bool {
    NSEvent::modifierFlags_class().contains(NSEventModifierFlags::CapsLock)
}
