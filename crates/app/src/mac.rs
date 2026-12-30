//! What only a Mac needs: the menu at the top of the screen. UNTESTED: no Mac
//! has been near this code.

use std::sync::Arc;

use eframe::NativeOptions;
use egui::{Context, ViewportCommand};
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use winit::platform::macos::EventLoopBuilderExtMacOS;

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
