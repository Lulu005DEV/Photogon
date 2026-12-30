//! Opens any file named by the environment, for checking real-world files by
//! hand: `PHOTOGON_REAL_FILE=/path/to/file cargo test -p photogon-core --test
//! real_files -- --ignored --nocapture`.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

#[test]
#[ignore = "needs a file; set PHOTOGON_REAL_FILE"]
fn open_the_named_file_and_describe_it() {
    let path = PathBuf::from(std::env::var("PHOTOGON_REAL_FILE").unwrap());
    let started = std::time::Instant::now();
    let loaded = photogon_core::io::open(&path).unwrap();
    let doc = &loaded.doc;
    println!(
        "opened in {:?}: {}x{} {:?}, {} layer(s)",
        started.elapsed(),
        doc.width,
        doc.height,
        doc.depth,
        doc.layer_count()
    );
    for layer in doc.layers().take(5) {
        println!("  {} visible={}", layer.props.name, layer.props.visible);
    }
    for note in &loaded.warnings {
        println!("  note: {note}");
    }
}
