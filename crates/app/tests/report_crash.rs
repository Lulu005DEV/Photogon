//! What is left behind when Photogon breaks down, for the next report. In a
//! program of its own, since it listens to the whole program's trouble.

#![allow(clippy::unwrap_used)]

mod common;

use common::with_document;
use photogon::report::{gather, listen};

#[test]
fn a_breakdown_is_written_down_and_told_without_names() {
    let dir = std::env::temp_dir().join(format!("photogon-crash-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    listen(Some(dir.clone()));
    let work = std::thread::spawn(|| panic!("no room for \"Ann.psd\": 7 of 3"));
    assert!(work.join().is_err());
    log::warn!("the card is slow");
    let file = dir.join("last-problem.txt");
    let kept = std::fs::read_to_string(&file).unwrap();
    assert!(
        kept.starts_with("Photogon ") && kept.contains("Broke at"),
        "{kept}"
    );
    assert!(kept.contains("no room for \"…\": 7 of 3"), "{kept}");
    let h = with_document(40, 30);
    let text = gather(h.state(), &h.ctx);
    std::fs::remove_file(&file).unwrap();
    std::fs::remove_dir(&dir).unwrap();
    assert!(
        text.contains("The last time Photogon broke down:"),
        "{text}"
    );
    assert!(text.contains("report_crash, the card is slow"), "{text}");
    assert!(!text.contains("Ann"), "{text}");
}
