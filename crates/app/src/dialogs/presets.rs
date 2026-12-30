//! Size presets for New Document and the start screen.

use photogon_core::units::Unit;

pub struct Preset {
    pub name: &'static str,
    pub width: f64,
    pub height: f64,
    pub unit: Unit,
    pub dpi: f32,
}

const fn preset(name: &'static str, width: f64, height: f64, unit: Unit, dpi: f32) -> Preset {
    Preset {
        name,
        width,
        height,
        unit,
        dpi,
    }
}

const fn px(name: &'static str, width: f64, height: f64) -> Preset {
    preset(name, width, height, Unit::Pixels, 72.0)
}

const fn mm(name: &'static str, width: f64, height: f64) -> Preset {
    preset(name, width, height, Unit::Millimetres, 300.0)
}

const fn inches(name: &'static str, width: f64, height: f64) -> Preset {
    preset(name, width, height, Unit::Inches, 300.0)
}

pub const GROUPS: [(&str, &[Preset]); 6] = [
    (
        "Photo",
        &[
            inches("4 × 6 in", 6.0, 4.0),
            inches("5 × 7 in", 7.0, 5.0),
            inches("8 × 10 in", 10.0, 8.0),
            inches("2 × 3 in", 3.0, 2.0),
            mm("10 × 15 cm", 150.0, 100.0),
            mm("13 × 18 cm", 180.0, 130.0),
        ],
    ),
    (
        "Print",
        &[
            mm("A4", 210.0, 297.0),
            mm("A3", 297.0, 420.0),
            mm("A5", 148.0, 210.0),
            mm("A6", 105.0, 148.0),
            mm("B5", 176.0, 250.0),
            inches("US Letter", 8.5, 11.0),
            inches("US Legal", 8.5, 14.0),
            inches("Tabloid", 11.0, 17.0),
        ],
    ),
    (
        "Art & Illustration",
        &[
            inches("Poster 18 × 24 in", 18.0, 24.0),
            inches("Postcard 6 × 4 in", 6.0, 4.0),
            px("Square 2048 × 2048", 2048.0, 2048.0),
            px("Pixel art 128 × 128", 128.0, 128.0),
        ],
    ),
    (
        "Web",
        &[
            px("Full HD 1920 × 1080", 1920.0, 1080.0),
            px("Laptop 1366 × 768", 1366.0, 768.0),
            px("Web page 1280 × 1024", 1280.0, 1024.0),
            px("Web banner 1200 × 628", 1200.0, 628.0),
        ],
    ),
    (
        "Mobile",
        &[
            px("Phone 1170 × 2532", 1170.0, 2532.0),
            px("Phone 1080 × 2400", 1080.0, 2400.0),
            px("Tablet 2048 × 2732", 2048.0, 2732.0),
            px("Watch 396 × 484", 396.0, 484.0),
        ],
    ),
    (
        "Film & Video",
        &[
            px("HD 1280 × 720", 1280.0, 720.0),
            px("HDTV 1920 × 1080", 1920.0, 1080.0),
            px("4K UHD 3840 × 2160", 3840.0, 2160.0),
            px("Cinema 4K 4096 × 2160", 4096.0, 2160.0),
        ],
    ),
];
