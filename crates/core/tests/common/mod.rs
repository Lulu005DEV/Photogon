//! Helpers shared by the integration tests.
#![allow(dead_code, clippy::expect_used)]

pub mod animation;
pub mod automate;
pub mod dng;
pub mod export;

use photogon_core::text::FontLibrary;

/// A font library with three small open fonts (Outfit, Outfit Bold, DM Mono)
/// so that text tests do not depend on what the machine has installed.
pub fn fonts() -> FontLibrary {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts");
    let load = |name: &str| std::fs::read(dir.join(name)).expect("font fixture");
    FontLibrary::new(vec![
        load("Outfit-Regular.ttf"),
        load("Outfit-Bold.ttf"),
        load("DMMono-Regular.ttf"),
    ])
}

/// The same fonts, in the form the automation code shares them.
pub fn shared_fonts() -> std::sync::Arc<std::sync::Mutex<FontLibrary>> {
    std::sync::Arc::new(std::sync::Mutex::new(fonts()))
}
