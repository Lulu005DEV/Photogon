//! Steps and actions, run without a window.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeMap;

use photogon_core::Document;
use photogon_core::adjust::Adjustment;
use photogon_core::automate::{Run, Step};
use photogon_core::transform::Turn;

fn run_steps(doc: &mut Document, steps: &[Step]) -> Vec<String> {
    let (fonts, vars) = (common::shared_fonts(), BTreeMap::new());
    let with = Run {
        fonts: &fonts,
        vars: &vars,
        cancel: None,
    };
    steps
        .iter()
        .flat_map(|s| s.run(doc, &with).unwrap())
        .collect()
}

#[test]
fn steps_change_the_picture() {
    let mut doc = Document::new(200, 100, Some([200, 40, 40, 255]));
    run_steps(&mut doc, &[Step::Adjust(Adjustment::Invert)]);
    assert_eq!(
        doc.active_layer().unwrap().pixel8(5, 5),
        [55, 215, 215, 255]
    );
    run_steps(
        &mut doc,
        &[
            Step::Fit {
                width: 50,
                height: 50,
                enlarge: false,
            },
            Step::Turn(Turn::Clockwise),
        ],
    );
    assert_eq!((doc.width, doc.height), (25, 50));
    // A picture that is smaller than the box is left alone unless asked.
    let mut small = Document::new(10, 10, None);
    let fit = |enlarge| Step::Fit {
        width: 40,
        height: 40,
        enlarge,
    };
    run_steps(&mut small, &[fit(false)]);
    assert_eq!(small.width, 10);
    run_steps(&mut small, &[fit(true)]);
    assert_eq!(small.width, 40);
}

#[test]
fn a_step_that_changes_nothing_says_so() {
    let mut doc = Document::new(8, 8, None);
    doc.active = None;
    let (fonts, vars) = (common::shared_fonts(), BTreeMap::new());
    let with = Run {
        fonts: &fonts,
        vars: &vars,
        cancel: None,
    };
    // Nothing is active, so there is no layer to adjust.
    assert!(
        Step::Adjust(Adjustment::Invert)
            .run(&mut doc, &with)
            .is_err()
    );
    assert!(Step::Flatten.run(&mut doc, &with).is_ok());
}
