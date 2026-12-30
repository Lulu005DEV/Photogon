//! Writes the automatic selections of a picture as red-overlay PNGs so a
//! person can look at them. Does nothing unless `PHOTOGON_SCENE` names a PNG and
//! `PHOTOGON_SAMPLE_DIR` a folder to write to.

#![allow(clippy::unwrap_used)]

use std::path::Path;

use photogon_core::Document;
use photogon_core::segment::{
    Image, Lasso, LassoSettings, Refine, RegionSettings, cut_out_box, find_sky, find_subject,
    focus_area, grow_region_scaled, refine,
};

fn load(path: &Path) -> Image {
    let img = image::open(path).unwrap().to_rgb8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let px = img
        .pixels()
        .map(|p| [p[0], p[1], p[2]].map(|c| f32::from(c) / 255.0))
        .collect();
    Image::new(w, h, px)
}

/// The picture with a red wash over everything the mask leaves out.
fn save_overlay(image: &Image, mask: &[f32], to: &Path) {
    let mut out = image::RgbImage::new(image.w as u32, image.h as u32);
    for (i, (p, m)) in image.px.iter().zip(mask).enumerate() {
        let wash = 0.6 * (1.0 - m.clamp(0.0, 1.0));
        let rgb = [
            p[0] * (1.0 - wash) + wash,
            p[1] * (1.0 - wash),
            p[2] * (1.0 - wash),
        ];
        let c = rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        out.put_pixel((i % image.w) as u32, (i / image.w) as u32, image::Rgb(c));
    }
    out.save(to).unwrap();
}

fn unit(mask: &[u8]) -> Vec<f32> {
    mask.iter().map(|&v| f32::from(v) / 255.0).collect()
}

#[test]
fn write_the_selections_of_a_scene() {
    let (Some(scene), Some(dir)) = (
        std::env::var_os("PHOTOGON_SCENE"),
        std::env::var_os("PHOTOGON_SAMPLE_DIR"),
    ) else {
        return;
    };
    let (dir, img) = (Path::new(&dir), load(Path::new(&scene)));
    let _ = Document::new(1, 1, None);
    if let Some(m) = find_sky(&img) {
        save_overlay(&img, &m, &dir.join("sky.png"));
    }
    if let Some(m) = find_subject(&img) {
        save_overlay(&img, &m, &dir.join("subject.png"));
    }
    if let Some(m) = cut_out_box(&img, (240, 200, 180, 190)) {
        save_overlay(&img, &m, &dir.join("object.png"));
    }
    let stroke = [(300.0, 280.0), (360.0, 300.0)];
    let quick = RegionSettings {
        radius: 12.0,
        tolerance: 0.2,
        edge: 0.12,
        brush_only: false,
    };
    let m = grow_region_scaled(&img, &stroke, quick);
    save_overlay(&img, &unit(&m), &dir.join("quick.png"));
    let m = focus_area(&img, 4.0, 3.0);
    save_overlay(&img, &unit(&m), &dir.join("focus.png"));
    // Rough circles, too big by 4, 8 and 16 px, pulled in by Select and Mask.
    for off in [4.0f32, 8.0, 16.0] {
        let rough: Vec<u8> = (0..img.w * img.h)
            .map(|i| {
                let (x, y) = ((i % img.w) as f32, (i / img.w) as f32);
                u8::from((x - 330.0).hypot(y - 290.0) < 70.0 + off) * 255
            })
            .collect();
        for radius in [10.0f32, 24.0] {
            let settings = Refine {
                radius,
                smooth: 2.0,
                ..Refine::default()
            };
            let fitted = refine(&img, &rough, settings);
            let name = format!("fit_{off}_{radius}.png");
            save_overlay(&img, &unit(&fitted), &dir.join(name));
        }
    }
    // Magnetic Lasso clicked loosely around the ball.
    let mut lasso = Lasso::new(
        &img,
        LassoSettings {
            width: 12,
            contrast: 0.1,
            frequency: 40,
        },
    );
    lasso.start((330, 212));
    for p in [(410, 290), (330, 368), (252, 290)] {
        lasso.click(p);
    }
    let poly = lasso.close();
    let mut mask = vec![0.0f32; img.w * img.h];
    let inside = |x: f32, y: f32| {
        let mut c = false;
        let n = poly.len();
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + n - 1) % n]);
            if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                c = !c;
            }
        }
        c
    };
    for (i, v) in mask.iter_mut().enumerate() {
        *v = f32::from(u8::from(inside(
            (i % img.w) as f32 + 0.5,
            (i / img.w) as f32 + 0.5,
        )));
    }
    save_overlay(&img, &mask, &dir.join("magnetic.png"));
}
