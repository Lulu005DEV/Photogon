//! Preset files of Photoshop go to their panels.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;

use common::{App, click, frames, pixel, run_command, settle, with_block};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::files::{FilePicker, Filter};
use photogon_core::doc::{LayerEffects, PatternOverlay};
use photogon_core::fill::{Pattern, PatternFill, PatternRef};

fn be16(all: &[u16]) -> Vec<u8> {
    all.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn written(name: &str, bytes: &[u8]) -> PathBuf {
    let path = common::temp_path(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn open(h: &mut App, path: PathBuf) {
    let ctx = h.ctx.clone();
    h.state_mut().open_path(&ctx, path);
    settle(h);
    frames(h);
}

#[test]
fn a_swatch_file_is_opened_into_the_swatches_panel() {
    let mut h = common::harness();
    let before = h.state().swatches.list.len();
    let red = [0u16, 65_535, 0, 0, 0];
    let mut file = be16(&[1, 1]);
    file.extend(be16(&red));
    let path = written("fire.aco", &file);
    open(&mut h, path.clone());
    assert!(h.state().tabs.is_empty(), "no picture is opened");
    let list = &h.state().swatches.list;
    assert_eq!(list.len(), before + 1);
    assert_eq!(list[before].color, [255, 0, 0, 255]);
    assert!(h.state().status.contains("Added 1 swatches"));
    std::fs::write(&path, b"nothing").unwrap();
    open(&mut h, path.clone());
    assert_eq!(h.state().swatches.list.len(), before + 1);
    click(&mut h, "OK");
    std::fs::remove_file(path).unwrap();
}

/// A style that lays a pattern over the layer.
fn woven(app: &mut App) -> (LayerEffects, Pattern) {
    let px = vec![[10, 220, 40, 255]; 64];
    let pattern = Pattern::new(7, "Green", 8, 8, px).unwrap();
    let effects = LayerEffects {
        pattern_overlay: Some(PatternOverlay {
            pattern: PatternFill {
                pattern: PatternRef::Doc(7),
                ..PatternFill::default()
            },
            ..PatternOverlay::default()
        }),
        ..LayerEffects::default()
    };
    let doc = &mut app.state_mut().tab_mut().unwrap().doc;
    doc.extras.patterns.push(pattern.clone());
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().props.effects = effects.clone();
    (effects, pattern)
}

#[test]
fn a_saved_style_brings_its_pattern_into_another_picture() {
    let mut h = with_block();
    woven(&mut h);
    settle(&mut h);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Styles);
    click(&mut h, "New Style…");
    h.get_by_label("Name").type_text("Woven");
    click(&mut h, "OK");
    assert_eq!(h.state().settings.style_presets[0].patterns.len(), 1);
    let mut other = with_block();
    std::mem::swap(
        &mut other.state_mut().tab_mut().unwrap().doc,
        &mut h.state_mut().tab_mut().unwrap().doc,
    );
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.extras.patterns.is_empty());
    settle(&mut h);
    let block = (60, 60);
    click(&mut h, "Style Woven");
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.extras.patterns.len(), 1, "the pattern came along");
    let look = photogon_core::composite::render_display(
        doc,
        photogon_core::IRect::new(block.0, block.1, 1, 1),
    );
    assert_eq!(look[0], [10, 220, 40, 255]);
}

struct From(PathBuf);

impl FilePicker for From {
    fn open(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn open_kind(&mut self, _: Option<&eframe::Frame>, _: &[Filter]) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn save(&mut self, _: Option<&eframe::Frame>, _: &str, _: &[Filter]) -> Option<PathBuf> {
        None
    }
}

#[test]
fn curves_load_a_file() {
    let mut h = with_block();
    let mut file = be16(&[4, 1, 2]);
    file.extend(be16(&[255, 0, 0, 255]));
    let path = written("upside.acv", &file);
    h.state_mut().picker = Box::new(From(path.clone()));
    let before = pixel(&h, 60, 60);
    run_command(&mut h, C::Curves);
    h.get_by_role_and_label(egui::Role::ComboBox, "Preset")
        .click();
    frames(&mut h);
    click(&mut h, "Load Preset…");
    settle(&mut h);
    let after = pixel(&h, 60, 60);
    let turned = |c: usize| (i32::from(before[c]) + i32::from(after[c]) - 255).abs() <= 1;
    assert!((0..3).all(turned), "{before:?} {after:?}");
    std::fs::remove_file(path).unwrap();
}
