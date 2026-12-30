use super::*;

fn identity_cube(n: usize) -> String {
    let mut s = format!("TITLE \"id\"\nLUT_3D_SIZE {n}\n");
    for b in 0..n {
        for g in 0..n {
            for r in 0..n {
                let f = |v: usize| v as f32 / (n - 1) as f32;
                s += &format!("{} {} {}\n", f(r), f(g), f(b));
            }
        }
    }
    s
}

#[test]
fn an_identity_cube_changes_nothing_and_an_inverting_one_inverts() {
    let table = parse(LookupKind::Cube, &identity_cube(5)).unwrap_or_else(|e| panic!("{e}"));
    let out = table.sample([0.3, 0.6, 0.9]);
    assert!((0..3).all(|c| (out[c] - [0.3, 0.6, 0.9][c]).abs() < 1e-5));
    let flipped = Lookup::new(
        "flip",
        LookupKind::Cube,
        "LUT_3D_SIZE 2\n1 1 1\n0 1 1\n1 0 1\n0 0 1\n1 1 0\n0 1 0\n1 0 0\n0 0 0\n".into(),
    );
    let out = flipped.table().map(|t| t.sample([1.0, 0.0, 0.25]));
    assert_eq!(out, Some([0.0, 1.0, 0.75]));
}

#[test]
fn a_three_dl_file_is_read_with_blue_changing_fastest() {
    let text = "0 1023\n0 0 0\n0 0 4095\n0 4095 0\n0 4095 4095\n4095 0 0\n4095 0 4095\n4095 4095 0\n4095 4095 4095\n";
    let table = parse(LookupKind::ThreeDl, text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(table.sample([0.0, 0.0, 1.0]), [0.0, 0.0, 1.0]);
    assert_eq!(table.sample([1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]);
}

#[test]
fn broken_tables_are_refused() {
    assert!(parse(LookupKind::Cube, "LUT_3D_SIZE 2\n0 0 0\n").is_err());
    assert!(parse(LookupKind::Cube, "LUT_1D_SIZE 4\n").is_err());
}
