//! The words of a report.

use egui::Context;
use photogon_core::Depth;

use super::{machine, notes};
use crate::app::PhotogonApp;

const HEAD: &str = "Photogon test report

It says what Photogon runs on and what went wrong. It holds no names of files
and no pictures, and Photogon sends it nowhere: it goes where you put it.

What I did:

What I expected:

What happened:

";

fn row(out: &mut String, name: &str, value: &str) {
    out.push_str(&format!("{name:<16}{value}\n"));
}

fn version() -> String {
    let kind = if cfg!(debug_assertions) {
        ", a build for testing"
    } else {
        ""
    };
    let (system, machine) = (std::env::consts::OS, std::env::consts::ARCH);
    format!(
        "{} for {system}, {machine}{kind}",
        env!("CARGO_PKG_VERSION")
    )
}

/// The open pictures by their size and kind only.
fn pictures(app: &PhotogonApp) -> Vec<String> {
    let one = |tab: &crate::session::Tab| {
        let doc = &tab.doc;
        let bits = match doc.depth {
            Depth::Eight => 8,
            Depth::Sixteen => 16,
            Depth::Float => 32,
        };
        let (mode, layers) = (doc.info.mode.short(), doc.layers().count());
        let plural = if layers == 1 { "" } else { "s" };
        format!(
            "{} x {} pixels, {mode}, {bits} bits, {layers} layer{plural}",
            doc.width, doc.height
        )
    };
    app.tabs.iter().map(one).collect()
}

/// The whole report.
pub fn gather(app: &PhotogonApp, ctx: &Context) -> String {
    let mut out = HEAD.to_owned();
    row(&mut out, "Photogon", &version());
    let scale = app.settings.ui_scale;
    let known = [
        machine::computer(),
        machine::card(),
        machine::screen(ctx, scale),
    ];
    for (name, value) in known.iter().flatten() {
        row(&mut out, name, value);
    }
    row(&mut out, "Pen", &app.report.pen.text());
    row(&mut out, "Running for", &notes::clock(notes::running()));
    let open = pictures(app);
    if open.is_empty() {
        row(&mut out, "Open pictures", "none");
    }
    for (i, picture) in open.iter().enumerate() {
        let name = if i == 0 { "Open pictures" } else { "" };
        row(&mut out, name, picture);
    }
    out.push_str("\nProblems in this run, with the time since it began:\n");
    let list = notes::list();
    out.push_str(if list.is_empty() { "  none\n" } else { &list });
    if let Some(earlier) = notes::earlier() {
        out.push_str("\nThe last time Photogon broke down:\n");
        out.push_str(&format!("  {earlier}\n"));
    }
    out
}
