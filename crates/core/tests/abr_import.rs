#![allow(clippy::unwrap_used)]

mod support_abr;

use std::sync::Arc;

use photogon_core::paint::abr::{AbrFile, read_abr, write_abr};
use photogon_core::paint::{Mask, TipKind, library};
use support_abr::*;

fn tip_of(file: &AbrFile, n: usize) -> Arc<Mask> {
    file.brushes[n].images.tip.clone().unwrap()
}

fn rows() -> Vec<Vec<u8>> {
    vec![vec![0, 10, 20, 30], vec![255; 4], vec![1, 2, 3, 4]]
}

#[test]
fn a_version_one_file_gives_its_sampled_tips() {
    let tip = old_entry(1, 2, "", &picture(4, 3, 8, false, &rows()));
    let round = old_entry(1, 1, "", &[0, 0, 0, 0, 0, 30, 0, 45, 0, 60, 0, 20, 0, 70]);
    let file = read_abr(&old_file(1, &[round, tip]), "Chalk").unwrap();
    assert_eq!(file.brushes.len(), 2);
    let tip = tip_of(&file, 1);
    assert_eq!((tip.w, tip.h, tip.data[1]), (4, 3, 10));
    assert_eq!(file.brushes[1].name, "Chalk 2");
    // The computed one: 30% apart, 45 across, 60% round, turned by 20, 70% hard.
    let round = file.brushes[0].settings;
    assert_eq!(round.tip, TipKind::Round);
    assert_eq!((round.size, round.angle), (45.0, -20.0));
    assert_eq!(
        (round.spacing, round.roundness, round.hardness),
        (0.3, 0.6, 0.7)
    );
    assert!(file.notes.is_empty(), "{:?}", file.notes);
}

#[test]
fn a_version_two_file_keeps_names_and_unpacks_rows() {
    let pic = picture(4, 3, 8, true, &rows());
    let file = read_abr(&old_file(2, &[old_entry(2, 2, "Grain", &pic)]), "x").unwrap();
    assert_eq!(file.brushes[0].name, "Grain");
    let data = &tip_of(&file, 0).data;
    assert_eq!(&data[4..8], &[255; 4], "a repeated row must unpack");
    assert_eq!(&data[8..], &[1, 2, 3, 4]);
    assert!(file.notes.is_empty());
}

#[test]
fn version_six_reads_both_sub_versions_and_reports_presets() {
    for sub in [1, 2] {
        let pics = [
            picture(4, 3, 8, true, &rows()),
            picture(2, 2, 8, false, &[vec![9, 9], vec![8, 8]]),
        ];
        let file = read_abr(&new_file(sub, &pics, true), "Set").unwrap();
        assert_eq!(file.brushes.len(), 2, "sub-version {sub}");
        assert_eq!(tip_of(&file, 1).data, vec![9, 9, 8, 8]);
        assert!(
            file.notes.iter().any(|n| n.contains("settings")),
            "{:?}",
            file.notes
        );
    }
}

#[test]
fn sixteen_bit_pictures_are_brought_to_eight() {
    let wide = vec![vec![200, 1, 100, 2], vec![50, 3, 0, 4]];
    let file = read_abr(&new_file(2, &[picture(2, 2, 16, false, &wide)], false), "w").unwrap();
    assert_eq!(tip_of(&file, 0).data, vec![199, 100, 50, 0]);
}

#[test]
fn garbage_and_cut_off_files_fail_with_words_not_panics() {
    assert!(read_abr(b"", "x").is_err());
    assert!(read_abr(b"this is plainly not a brush file", "x").is_err());
    let good = new_file(2, &[picture(4, 3, 8, true, &rows())], false);
    for cut in [3, 10, 40, good.len() - 3] {
        let _ = read_abr(&good[..cut], "x"); // must not panic
    }
    let msg = read_abr(&good[..10], "x").unwrap_err();
    assert!(msg.contains("could not be read"), "{msg}");
}

#[test]
fn a_tip_with_a_huge_size_or_odd_depth_is_skipped_with_a_note() {
    let big = picture(9000, 9000, 8, false, &[]);
    let odd = picture(2, 2, 12, false, &[]);
    let ok = picture(2, 2, 8, false, &[vec![1, 2], vec![3, 4]]);
    let file = read_abr(&new_file(2, &[big, odd, ok], false), "z").unwrap();
    assert_eq!(file.brushes.len(), 1);
    assert_eq!(
        file.notes
            .iter()
            .filter(|n| n.contains("was skipped"))
            .count(),
        2
    );
}

#[test]
fn the_whole_library_goes_out_and_comes_back() {
    let all = library::library();
    let bytes = write_abr(all);
    let file = read_abr(&bytes, "x").unwrap();
    assert!(file.notes.is_empty(), "{:?}", file.notes);
    assert_eq!(file.brushes.len(), all.len());
    for (a, b) in all.iter().zip(&file.brushes) {
        assert_eq!((&a.name, &a.folder), (&b.name, &b.folder));
        assert!((a.settings.size - b.settings.size).abs() < 0.01);
        if a.settings.tip != TipKind::Square {
            assert_eq!(a.settings.tip, b.settings.tip, "{}", a.name);
        }
    }
}
