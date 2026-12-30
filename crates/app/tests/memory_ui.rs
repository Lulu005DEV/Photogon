//! Pictures that take more memory than allowed: the history and other tabs go
//! to the scratch disk and come back. One test, since the memory is counted
//! for the whole program.

#![allow(clippy::unwrap_used)]

mod common;

use common::{frames, pixel, run_command, settle};
use photogon::commands::Command;
use photogon_core::{Document, rest};

#[test]
fn what_is_not_needed_moves_to_the_scratch_disk() {
    let folder = common::temp_path("scratch-disk");
    std::fs::create_dir_all(&folder).unwrap();
    let mut h = common::harness();
    h.state_mut().settings.memory.scratch = Some(folder.clone());
    for color in [[200, 30, 30, 255], [30, 200, 30, 255]] {
        let doc = Document::new(1500, 1500, Some(color));
        h.state_mut().new_untitled(doc);
        settle(&mut h);
    }
    for _ in 0..3 {
        run_command(&mut h, Command::Invert);
        settle(&mut h);
    }
    let now = pixel(&h, 700, 700);
    let full = rest::in_memory();
    assert_eq!(rest::in_use(), 0);
    h.state_mut().resting.limit = Some(1 << 20);
    for _ in 0..60 {
        h.step();
    }
    let less = rest::in_memory();
    assert!(rest::in_use() > 10 << 20, "{}", rest::in_use());
    assert!(less < full / 2, "{full} to {less}");
    assert_eq!(pixel(&h, 700, 700), now, "the picture in front stays");
    run_command(&mut h, Command::Undo);
    settle(&mut h);
    assert_ne!(pixel(&h, 700, 700), now, "and can still be undone");
    h.state_mut().switch_to(0);
    frames(&mut h);
    settle(&mut h);
    assert_eq!(pixel(&h, 700, 700), [200, 30, 30, 255]);
    assert!(!rest::lost_something());
    drop(h);
    rest::close();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir(&folder).unwrap();
}
