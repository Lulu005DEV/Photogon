//! Starts the Photogon window.

// No console window behind the app in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use photogon::PhotogonApp;
use photogon::dialogs::NewDocument;
use photogon::speed::SpeedTest;

/// `--smoke-test` opens a document, waits until it is drawn, then exits.
struct SmokeTest {
    app: PhotogonApp,
    passed: Arc<AtomicBool>,
    frames: u32,
}

impl eframe::App for SmokeTest {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.ui(ui, frame);
        self.frames += 1;
        let drawn = !self.app.is_busy() && self.app.tab().is_some_and(|t| t.cache.tile_count() > 0);
        if (drawn && self.frames > 5) || self.frames > 600 {
            self.passed.store(drawn, Ordering::SeqCst);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.ctx().request_repaint();
    }
}

fn main() -> ExitCode {
    let began = Instant::now();
    photogon::report::listen(
        photogon::settings::Config::from_environment().map(|c| c.dir().clone()),
    );
    let mut args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    // `--droplet` and `--run-job` run a saved job with no window.
    if let Some(job) = photogon::automate::cli::parse(&args) {
        return if photogon::automate::cli::run(&job) {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let smoke = args.iter().any(|a| a.as_os_str() == "--smoke-test");
    let speed = args.iter().any(|a| a.as_os_str() == "--speed-test");
    args.retain(|a| a.as_os_str() != "--smoke-test" && a.as_os_str() != "--speed-test");

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Photogon")
        .with_app_id("photogon")
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([900.0, 600.0]);
    let icon = include_bytes!("../../../assets/icon.png");
    if cfg!(target_os = "macos") {
        // None: the Dock shows the one that belongs to Photogon.app.
        viewport = viewport.with_icon(egui::IconData::default());
    } else if let Ok(icon) = eframe::icon_data::from_png_bytes(icon) {
        viewport = viewport.with_icon(icon);
    }
    #[allow(unused_mut, reason = "changed on a Mac only")]
    let mut options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..eframe::NativeOptions::default()
    };
    #[cfg(target_os = "macos")]
    photogon::mac::without_ready_made_menu(&mut options);
    #[cfg(target_os = "macos")]
    let ear = photogon::mac::Ear::open();
    #[cfg(target_os = "macos")]
    let heard = ear.heard.clone();
    let passed = Arc::new(AtomicBool::new(false));
    let report = passed.clone();
    let result = eframe::run_native(
        "Photogon",
        options,
        Box::new(move |cc| {
            #[cfg(target_os = "macos")]
            if let Err(e) = photogon::mac::put_up_menu(&cc.egui_ctx) {
                log::warn!("no menu at the top of the screen: {e}");
            }
            let mut app = PhotogonApp::new(&cc.egui_ctx);
            #[cfg(target_os = "macos")]
            {
                app.arrivals = Some(heard.source(&cc.egui_ctx));
            }
            if speed {
                return Ok(Box::new(SpeedTest::new(app, args, began)));
            }
            app.open_paths(&cc.egui_ctx, args);
            if !smoke {
                // For trying an update out; a released Photogon asks GitHub only.
                if cfg!(debug_assertions) {
                    app.updates.from = std::env::var("PHOTOGON_UPDATES_FROM").ok();
                }
                app.begin_updates(&cc.egui_ctx);
                return Ok(Box::new(app));
            }
            app.new_untitled(NewDocument::default().create([app.foreground, app.background]));
            Ok(Box::new(SmokeTest {
                app,
                passed: report,
                frames: 0,
            }))
        }),
    );
    #[cfg(target_os = "macos")]
    drop(ear);
    match result {
        Err(e) => {
            log::error!("could not start: {e}");
            eprintln!("Photogon could not start: {e}");
            // A release build has no console, so say it on screen too.
            if !smoke {
                rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Error)
                    .set_title("Photogon could not start")
                    .set_description(format!(
                        "{e}\n\nSetting the WGPU_BACKEND environment variable \
                         to vulkan, dx12 or gl may help."
                    ))
                    .show();
            }
            ExitCode::FAILURE
        }
        Ok(()) if smoke && !passed.load(Ordering::SeqCst) => {
            eprintln!("smoke test failed: the canvas was never drawn");
            ExitCode::FAILURE
        }
        Ok(()) => ExitCode::SUCCESS,
    }
}
