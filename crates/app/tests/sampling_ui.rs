//! The Eyedropper's average and ring, and the Paint Bucket's soft edge.

#![allow(clippy::unwrap_used)]

mod common;

use common::mouse::{hold_drag, let_go};
use common::{App, choose, drag, pixel, screen, settle, with_document};
use egui::{Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;

fn grey(v: i32) -> [u8; 4] {
    let v = v.clamp(0, 255) as u8;
    [v, v, v, 255]
}

/// A 640 by 420 document whose only layer is painted by `f`.
fn picture(f: impl Fn(i32, i32) -> [u8; 4]) -> App {
    let mut h = with_document(640, 420);
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    let layer = doc.active_layer_mut().unwrap();
    for y in 0..420 {
        for x in 0..640 {
            layer.pixels.set8(x, y, f(x, y));
        }
    }
    settle(&mut h);
    h
}

#[test]
fn the_eyedropper_averages_and_shows_its_ring_while_it_is_down() {
    let mut h = picture(|x, _| if x < 320 { grey(0) } else { grey(200) });
    choose(&mut h, Tool::Eyedropper);
    h.get_by_label("Show Sampling Ring");
    h.get_by_label("Sample Size");
    h.state_mut().tools.options.sample_size = 101;
    let p = screen(&h, 320.5, 200.5);
    hold_drag(&mut h, p, p, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().tools.sampled_from, Some([0, 0, 0, 255]));
    let c = h.state().foreground;
    assert!(c[0].abs_diff(101) < 3, "{c:?}");
    let_go(&mut h, p, PointerButton::Primary);
    assert_eq!(h.state().tools.sampled_from, None);
}

#[test]
fn an_anti_aliased_bucket_runs_into_the_edge_of_what_it_fills() {
    let disc = |x: i32, y: i32| {
        let r = (((x - 320).pow(2) + (y - 200).pow(2)) as f32).sqrt();
        let v = ((r - 99.5).clamp(0.0, 1.0) * 255.0) as i32;
        grey(v)
    };
    let fringe = |anti_alias: bool| {
        let mut h = picture(disc);
        h.state_mut().foreground = [0, 0, 255, 255];
        choose(&mut h, Tool::Fill);
        h.state_mut().tools.options.fill_anti_alias = anti_alias;
        drag(&mut h, (320.0, 200.0), (320.0, 200.0));
        assert_eq!(pixel(&h, 320, 200), [0, 0, 255, 255]);
        assert_eq!(pixel(&h, 100, 200), [255; 4]);
        (100..300)
            .filter(|&y| {
                let row: Vec<_> = (300..440).map(|x| pixel(&h, x, y)).collect();
                row.iter().any(|p| p[2] > p[0] && p[0] > 20)
            })
            .count()
    };
    assert_eq!(fringe(false), 0);
    assert!(fringe(true) > 50);
}
