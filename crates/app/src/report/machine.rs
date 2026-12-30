//! The computer: its system, memory, graphics card, screen and pen.

use std::sync::OnceLock;

use egui::{Context, Event};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

static CARD: OnceLock<Vec<(&'static str, String)>> = OnceLock::new();

/// Asks the window for its graphics card, the first time it can say.
pub(super) fn see_card(frame: &eframe::Frame) {
    if CARD.get().is_some() {
        return;
    }
    let Some(state) = frame.wgpu_render_state() else {
        return;
    };
    let info = state.adapter.get_info();
    let edge = state.device.limits().max_texture_dimension_2d;
    let driver = format!("{} {}", info.driver, info.driver_info);
    let _ = CARD.set(vec![
        (
            "Graphics card",
            format!("{} ({:?})", info.name, info.device_type),
        ),
        ("Its driver", driver.trim().to_owned()),
        (
            "Drawn with",
            format!("{}, up to {edge} pixels a side", info.backend),
        ),
    ]);
}

pub(super) fn card() -> Vec<(&'static str, String)> {
    let unknown = || vec![("Graphics card", "not known".to_owned())];
    CARD.get().cloned().unwrap_or_else(unknown)
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / f64::from(1 << 30))
}

/// The system, the processor and the memory.
pub(super) fn computer() -> Vec<(&'static str, String)> {
    let wanted = RefreshKind::nothing()
        .with_memory(MemoryRefreshKind::nothing().with_ram())
        .with_cpu(CpuRefreshKind::nothing());
    let unknown = || "not known".to_owned();
    let name = System::long_os_version().or_else(|_| System::name());
    let word = if cfg!(windows) { "build" } else { "kernel" };
    let kernel = System::kernel_version().map(|k| format!(" ({word} {k})"));
    let name = name.unwrap_or_else(|_| unknown()) + kernel.unwrap_or_default().as_str();
    let (mut processor, mut memory) = (unknown(), unknown());
    if let Ok(system) = System::new_with_specifics(wanted) {
        let cpus = system.cpus();
        let brand = cpus.first().map_or("", |c| c.brand().trim());
        processor = format!("{brand}, {} threads", cpus.len());
        let (all, free) = (system.total_memory(), system.available_memory());
        memory = format!("{}, {} free", gigabytes(all), gigabytes(free));
    }
    vec![
        ("System", name),
        ("Processor", processor),
        ("Memory", memory),
    ]
}

/// The screen and its scaling.
pub(super) fn screen(ctx: &Context, interface: f32) -> Vec<(&'static str, String)> {
    let points = ctx.pixels_per_point();
    let (own, size, inner) = ctx.input(|i| {
        let v = i.viewport();
        (v.native_pixels_per_point, v.monitor_size, i.content_rect())
    });
    let percent = |v: f32| format!("{:.0}%", v * 100.0);
    let pixels = |v: egui::Vec2| format!("{:.0} x {:.0} pixels", v.x * points, v.y * points);
    let screen = size.map_or_else(|| "size not known".to_owned(), pixels);
    vec![
        (
            "Screen",
            format!("{screen}, scaling {}", percent(own.unwrap_or(1.0))),
        ),
        ("Window", pixels(inner.size())),
        ("Interface size", percent(interface)),
    ]
}

/// What a pen has shown of itself in this run.
#[derive(Default)]
pub struct Pen {
    /// The lightest and the hardest it pressed.
    pressed: Option<[f32; 2]>,
}

impl Pen {
    pub(super) fn hear(&mut self, ctx: &Context) {
        ctx.input(|i| {
            for event in &i.events {
                if let Event::Touch { force: Some(f), .. } = event {
                    self.press(*f);
                }
            }
        });
    }

    fn press(&mut self, force: f32) {
        let [low, high] = self.pressed.unwrap_or([force; 2]);
        self.pressed = Some([low.min(force), high.max(force)]);
    }

    pub(super) fn text(&self) -> String {
        match self.pressed {
            None => "none that tells its pressure was used in this run".into(),
            Some([low, high]) => format!("pressed from {low:.2} to {high:.2} of 1"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_computer_says_what_it_has() {
        let all = computer();
        assert_eq!(all.len(), 3);
        assert!(
            all[2].1.contains("GB") && !all[2].1.starts_with("0.0"),
            "{all:?}"
        );
        assert!(!all[1].1.ends_with(" 0 threads"), "{all:?}");
    }

    #[test]
    fn a_pen_s_lightest_and_hardest_are_kept() {
        let mut pen = Pen::default();
        assert!(pen.text().starts_with("none"));
        [0.4, 0.1, 0.9].into_iter().for_each(|f| pen.press(f));
        assert_eq!(pen.text(), "pressed from 0.10 to 0.90 of 1");
    }
}
