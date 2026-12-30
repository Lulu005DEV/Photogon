//! The pages of Brush Settings after the tip: how a brush varies along the
//! stroke, what breaks it up, and how it follows the hand.

use egui::Ui;
use photogon_core::paint::{BrushSettings, Control, Symmetry, Turning};

use super::brush_grain;
use super::brush_parts::Part;
use super::brush_ui::{percent, pick, slider};
use crate::app::PhotogonApp;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui, part: Part) {
    match part {
        Part::Texture => return brush_grain::texture(app, ui),
        Part::Dual => return brush_grain::dual(app, ui),
        _ => {}
    }
    let Some(b) = app.tools.brush_mut() else {
        return;
    };
    match part {
        Part::Shape => dynamics(ui, b),
        Part::Scattering => scattering(ui, b),
        Part::Color => color(ui, b),
        Part::Transfer => transfer(ui, b),
        Part::Pose => pose(ui, b),
        Part::Smoothing => {
            percent(ui, "Smoothing amount", &mut b.smoothing);
            ui.separator();
            crate::tools::following::ways(ui, b);
        }
        Part::Symmetry => symmetry(ui, b),
        _ => {}
    }
}

/// A value with something that drives it, and the least it falls to.
fn driven(ui: &mut Ui, name: &str, control: &mut Control, jitter: &mut f32, least: &mut f32) {
    percent(ui, &format!("{name} jitter"), jitter);
    pick(ui, &format!("{name} control"), control, &Control::ALL);
    if *control != Control::Off {
        percent(ui, &format!("Minimum {}", name.to_lowercase()), least);
    }
}

fn fade(ui: &mut Ui, controls: &[Control], steps: &mut f32) {
    if controls.contains(&Control::Fade) {
        slider(ui, "Fade steps", steps, 1.0..=1000.0);
    }
}

fn dynamics(ui: &mut Ui, b: &mut BrushSettings) {
    let d = &mut b.dynamics;
    driven(ui, "Size", &mut d.size, &mut d.size_jitter, &mut d.size_min);
    if d.size == Control::Tilt {
        let mut scale = d.tilt_scale * 100.0;
        slider(ui, "Tilt scale", &mut scale, 0.0..=200.0);
        d.tilt_scale = scale / 100.0;
    }
    ui.separator();
    percent(ui, "Angle jitter", &mut d.angle_jitter);
    // Older brushes only knew whether to follow the stroke.
    (d.angle, d.follow_direction) = (d.turning(), false);
    pick(ui, "Angle control", &mut d.angle, &Turning::ALL);
    ui.separator();
    let (control, jitter) = (&mut d.roundness, &mut d.roundness_jitter);
    percent(ui, "Roundness jitter", jitter);
    pick(ui, "Roundness control", control, &Control::ALL);
    if *control != Control::Off || *jitter > 0.0 {
        percent(ui, "Minimum roundness", &mut d.roundness_min);
    }
    ui.checkbox(&mut d.flip_x, "Flip X jitter");
    ui.checkbox(&mut d.flip_y, "Flip Y jitter");
    ui.checkbox(&mut d.projection, "Brush Projection")
        .on_hover_text("The lean and turn of the pen change the tip as if it were solid");
    let turning = if d.angle == Turning::Fade {
        Control::Fade
    } else {
        Control::Off
    };
    fade(ui, &[d.size, d.roundness, turning], &mut d.fade_steps);
}

fn scattering(ui: &mut Ui, b: &mut BrushSettings) {
    let s = &mut b.scatter;
    slider(ui, "Scatter", &mut s.amount, 0.0..=10.0);
    ui.checkbox(&mut s.both_axes, "Both axes");
    pick(ui, "Scatter control", &mut s.control, &Control::ALL);
    ui.separator();
    let mut count = f32::from(s.count);
    slider(ui, "Scatter count", &mut count, 1.0..=16.0);
    s.count = count.round() as u8;
    percent(ui, "Count jitter", &mut s.count_jitter);
    pick(ui, "Count control", &mut s.count_control, &Control::ALL);
    fade(
        ui,
        &[s.control, s.count_control],
        &mut b.dynamics.fade_steps,
    );
}

fn color(ui: &mut Ui, b: &mut BrushSettings) {
    let c = &mut b.colour;
    let mut each = !c.per_stroke;
    ui.checkbox(&mut each, "Apply Per Tip")
        .on_hover_text("A new color for each dab, not one for the whole stroke");
    c.per_stroke = !each;
    let name = "Foreground/background jitter";
    percent(ui, name, &mut c.foreground_background);
    pick(ui, "Color control", &mut c.control, &Control::ALL);
    fade(ui, &[c.control], &mut b.dynamics.fade_steps);
    ui.separator();
    percent(ui, "Hue jitter", &mut c.hue);
    percent(ui, "Saturation jitter", &mut c.saturation);
    percent(ui, "Brightness jitter", &mut c.brightness);
    let mut purity = c.purity * 100.0;
    slider(ui, "Purity", &mut purity, -100.0..=100.0);
    c.purity = purity / 100.0;
}

fn transfer(ui: &mut Ui, b: &mut BrushSettings) {
    let d = &mut b.dynamics;
    let (control, jitter, least) = (&mut d.opacity, &mut d.opacity_jitter, &mut d.opacity_min);
    driven(ui, "Opacity", control, jitter, least);
    ui.separator();
    driven(ui, "Flow", &mut d.flow, &mut d.flow_jitter, &mut d.flow_min);
    for (name, by) in [("Wetness", &mut d.wet), ("Mix", &mut d.mix)] {
        ui.separator();
        driven(ui, name, &mut by.control, &mut by.jitter, &mut by.least);
    }
    ui.weak("Wetness and mix are for the Mixer Brush.");
    let all = [d.opacity, d.flow, d.wet.control, d.mix.control];
    fade(ui, &all, &mut d.fade_steps);
}

fn pose(ui: &mut Ui, b: &mut BrushSettings) {
    let p = &mut b.pose;
    let tilt = |ui: &mut Ui, name: &str, value: &mut f32| {
        let mut shown = *value * 100.0;
        slider(ui, name, &mut shown, -100.0..=100.0);
        *value = shown / 100.0;
    };
    let over = |ui: &mut Ui, name: &str, on: &mut bool| {
        ui.checkbox(on, format!("Override {name}"))
            .on_hover_text("Use this even when a pen tells its own");
    };
    tilt(ui, "Tilt X", &mut p.tilt_x);
    over(ui, "Tilt X", &mut p.override_x);
    tilt(ui, "Tilt Y", &mut p.tilt_y);
    over(ui, "Tilt Y", &mut p.override_y);
    slider(ui, "Rotation", &mut p.rotation, 0.0..=360.0);
    over(ui, "Rotation", &mut p.override_rotation);
    percent(ui, "Pressure", &mut p.pressure);
    over(ui, "Pressure", &mut p.override_pressure);
}

fn symmetry(ui: &mut Ui, b: &mut BrushSettings) {
    let radial = matches!(b.symmetry, Symmetry::Radial(_));
    let mut kind = if radial {
        Symmetry::Radial(6)
    } else {
        b.symmetry
    };
    pick(
        ui,
        "Symmetry lines",
        &mut kind,
        &[
            (Symmetry::Off, "Off"),
            (Symmetry::Vertical, "Vertical mirror"),
            (Symmetry::Horizontal, "Horizontal mirror"),
            (Symmetry::Both, "Both mirrors"),
            (Symmetry::Radial(6), "Radial"),
        ],
    );
    let now_radial = matches!(kind, Symmetry::Radial(_));
    if now_radial != radial || !now_radial {
        b.symmetry = kind;
    }
    if let Symmetry::Radial(n) = &mut b.symmetry {
        let mut copies = f32::from(*n);
        slider(ui, "Radial copies", &mut copies, 2.0..=32.0);
        *n = copies.round() as u8;
    }
}
