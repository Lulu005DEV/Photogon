//! Save for Web (Legacy), basic: the picture before and after, and a small
//! file as the result. Slices, color table editing, GIF animation controls
//! and device colors are left out.

mod side;

use egui::{Context, Ui, vec2};
use photogon_core::Document;
use photogon_core::composite::flatten;
use photogon_core::io::{ExportFormat, Options, Rendered, Resize};
use photogon_core::transform::Method;

use super::render_job::RenderJob;
use super::{Outcome, PicturePane, last_line, modal};
use crate::app::PhotogonApp;
use crate::files::FileRequest;
use crate::settings::{WebKind, WebSettings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Original,
    Optimized,
    Both,
}

pub struct WebDialog {
    pub set: WebSettings,
    pub look: Look,
    /// The size of the file in pixels.
    pub size: (u32, u32),
    pub method: Method,
    original: Rendered,
    pub job: RenderJob,
    before: PicturePane,
    after: PicturePane,
    animated: bool,
}

impl WebDialog {
    pub fn new(app: &mut PhotogonApp) -> Option<Self> {
        let set = app.settings.web;
        let tab = app.tab_mut()?;
        tab.finish_gesture();
        let doc = &tab.doc;
        Some(Self {
            set,
            look: Look::Optimized,
            size: (doc.width, doc.height),
            method: Method::Automatic,
            original: picture(doc),
            job: RenderJob::default(),
            before: PicturePane::default(),
            after: PicturePane::default(),
            animated: !doc.extras.timeline.is_empty(),
        })
    }

    fn format(&self) -> ExportFormat {
        if self.animated && self.set.kind == WebKind::Gif {
            ExportFormat::GifAnimated
        } else {
            self.set.format()
        }
    }

    fn options(&self) -> Options {
        let own = (self.original.width, self.original.height);
        Options {
            resize: if self.size == own {
                Resize::Original
            } else {
                Resize::Fit {
                    width: self.size.0,
                    height: self.size.1,
                }
            },
            method: self.method,
            ..self.set.options()
        }
    }
}

fn picture(doc: &Document) -> Rendered {
    Rendered {
        bytes: doc.width as usize * doc.height as usize * 3,
        width: doc.width,
        height: doc.height,
        pixels: flatten(doc),
    }
}

/// What the row of buttons at the bottom was asked to do.
enum Press {
    Save,
    Done,
    Cancel,
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut WebDialog) -> Outcome {
    let Some(tab) = app.tab() else {
        return Outcome::Close;
    };
    let id = tab.id;
    d.job.update(ctx, &tab.doc, d.format(), d.options());
    let room = ctx.content_rect().size() - vec2(110.0, 170.0);
    let (width, height) = (room.x.min(1120.0), room.y.clamp(320.0, 640.0));
    let mut press = None;
    let closed = modal(ctx, width, |ui| {
        ui.heading("Save for Web (Legacy)");
        ui.horizontal(|ui| {
            for (look, name) in [
                (Look::Original, "Original"),
                (Look::Optimized, "Optimized"),
                (Look::Both, "2-Up"),
            ] {
                ui.selectable_value(&mut d.look, look, name);
            }
        });
        ui.horizontal_top(|ui| {
            ui.set_height(height);
            let middle = width - 270.0;
            ui.vertical(|ui| {
                ui.set_width(middle);
                pictures(ui, d, middle, height);
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(240.0);
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .min_scrolled_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| side::show(ui, d));
            });
        });
        ui.separator();
        last_line(ui, |ui| {
            for (name, does) in [
                ("Done", Press::Done),
                ("Cancel", Press::Cancel),
                ("Save…", Press::Save),
            ] {
                let button = ui.button(name);
                let button = match does {
                    Press::Done => button.on_hover_text("Keeps these settings and writes nothing"),
                    _ => button,
                };
                if button.clicked() {
                    press = Some(does);
                }
            }
        });
    });
    match press {
        Some(Press::Save) => {
            app.settings.web = d.set;
            app.requests.push(FileRequest::Export {
                tab: id,
                format: d.format(),
                options: d.options(),
                sizes: Vec::new(),
            });
            Outcome::Close
        }
        Some(Press::Done) => {
            app.settings.web = d.set;
            Outcome::Close
        }
        Some(Press::Cancel) => Outcome::Close,
        None if closed => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn pictures(ui: &mut Ui, d: &mut WebDialog, width: f32, height: f32) {
    let info = caption(d);
    let whole = vec2(width, height - 60.0);
    let half = vec2((width - 14.0) / 2.0, height - 60.0);
    ui.horizontal_top(|ui| {
        if d.look != Look::Optimized {
            let size = if d.look == Look::Both { half } else { whole };
            ui.vertical(|ui| {
                ui.set_width(size.x);
                let own = Some((&d.original, 0));
                d.before.show(ui, size, own, "Original picture");
                ui.weak(format!(
                    "Original: {} in memory",
                    crate::shell::status::bytes(d.original.bytes)
                ));
            });
        }
        if d.look != Look::Original {
            let size = if d.look == Look::Both { half } else { whole };
            ui.vertical(|ui| {
                ui.set_width(size.x);
                d.after.show(ui, size, d.job.picture(), "Optimized picture");
                ui.weak(info);
            });
        }
    });
}

/// The kind of file, how big it is and how long it takes to load.
fn caption(d: &WebDialog) -> String {
    if let Some(why) = &d.job.trouble {
        return why.clone();
    }
    let name = WebKind::ALL
        .iter()
        .find(|k| k.0 == d.set.kind)
        .map_or("", |k| k.1);
    match &d.job.done {
        Some(done) if !d.job.busy() => {
            // 2 megabits a second, a slow phone line.
            let seconds = done.bytes as f64 * 8.0 / 2.0e6;
            format!(
                "{name}, {}, {seconds:.1} s at 2 Mbps",
                crate::shell::status::bytes(done.bytes)
            )
        }
        _ => format!("{name}, working…"),
    }
}
