#![allow(clippy::unwrap_used)]

use super::*;

/// Two by two fields, 96 × 64, stored lying on its side with a note to turn
/// it, as an iPhone held upright does it. Made for these tests.
const PHOTO: &[u8] = include_bytes!("../../tests/fixtures/turned.heic");

fn names(list: &[&[u8; 4]]) -> Vec<u8> {
    let mut file = (8 + 4 * list.len() as u32 + 4).to_be_bytes().to_vec();
    file.extend_from_slice(b"ftyp");
    file.extend_from_slice(list[0]);
    file.extend_from_slice(&[0; 4]);
    for name in &list[1..] {
        file.extend_from_slice(*name);
    }
    file.extend_from_slice(b"\0\0\0\x08mdat");
    file
}

#[test]
fn a_photo_is_told_by_its_first_bytes() {
    assert!(is_heic(PHOTO));
    assert!(is_heic(&names(&[b"heic", b"mif1", b"heic"])));
    assert!(is_heic(&names(&[b"mif1", b"mif1", b"heix"])));
    assert!(is_heic(&names(&[b"mif1", b"miaf"])));
    assert!(!is_heic(&names(&[b"avif", b"mif1", b"miaf"])));
    assert!(!is_heic(&names(&[b"mif1", b"avif"])));
    assert!(!is_heic(&names(&[b"isom", b"mp42"])));
    assert!(!is_heic(b"\x89PNG\r\n\x1a\n and more"));
    assert!(!is_heic(b""));
    assert!(!is_heic(b"\xff\xff\xff\xffftyp"));
}

/// Stands in for a program of the system: a command of the shell, given the
/// two files.
#[cfg(unix)]
macro_rules! stand_in {
    ($ending:literal, $script:expr) => {
        Converter {
            program: "/bin/sh",
            ending: $ending,
            arguments: |from, to| {
                let mut all: Vec<OsString> = ["-c", $script].map(OsString::from).into();
                all.extend([from.into(), to.into()]);
                all
            },
        }
    };
}

/// The photo as TIFF, laid out like the ones a Mac writes: the high byte of
/// each number first, in strips, with the note to turn it.
#[cfg(unix)]
const TURNED_TIFF: Converter = stand_in!(
    "tiff",
    concat!(
        "cp '",
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/turned.tiff' \"$1\""
    )
);

/// As PNG, with the same note.
#[cfg(unix)]
const TURNED_PNG: Converter = stand_in!(
    "png",
    concat!(
        "cp '",
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/turned.png' \"$1\""
    )
);

/// The colors near the four corners, by row.
fn corners(loaded: &Loaded) -> [[u8; 4]; 4] {
    let doc = &loaded.doc;
    let picture = doc.active_layer().unwrap();
    let (right, bottom) = (doc.width as i32 - 4, doc.height as i32 - 4);
    [(3, 3), (right, 3), (3, bottom), (right, bottom)].map(|(x, y)| picture.pixel8(x, y))
}

/// Blue, red, white and green: how it was held.
fn is_upright(loaded: &Loaded) {
    assert_eq!((loaded.doc.width, loaded.doc.height), (64, 96));
    let wanted = [[30, 30, 220], [220, 30, 30], [240, 240, 240], [30, 200, 30]];
    for (found, wanted) in corners(loaded).iter().zip(wanted) {
        for (a, b) in found.iter().zip(wanted) {
            assert!(a.abs_diff(b) < 6, "{found:?} should be {wanted:?}");
        }
    }
}

#[cfg(unix)]
#[test]
fn what_the_system_hands_out_is_opened_and_turned() {
    let loaded = open_with(&[TURNED_TIFF], PHOTO, Path::new("IMG_0042.HEIC")).unwrap();
    is_upright(&loaded);
    assert_eq!(loaded.doc.active_layer().unwrap().props.name, "Background");
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    // What the camera wrote stays, and nobody turns the picture twice.
    let exif = &loaded.doc.info.meta.exif;
    assert!(String::from_utf8_lossy(exif).contains("iPhone test"));
    assert_eq!(crate::io::meta::exif::orientation(exif), 1);
    is_upright(&open_with(&[TURNED_PNG], PHOTO, Path::new("a.heif")).unwrap());
}

#[cfg(unix)]
#[test]
fn the_next_way_is_tried_when_one_fails() {
    const GONE: Converter = Converter {
        program: "/no/such/program",
        ending: "tiff",
        arguments: |_, _| Vec::new(),
    };
    const SAYS_NO: Converter = stand_in!("tiff", "echo \"$0: cannot do that\" >&2; exit 1");
    const NO_PICTURE: Converter = stand_in!("png", "echo nonsense > \"$1\"");
    // Success is reported, and nothing was written.
    const SILENT: Converter = stand_in!("tiff", "true");
    let name = Path::new("a.heic");
    let all = [GONE, SAYS_NO, NO_PICTURE, SILENT, TURNED_TIFF];
    is_upright(&open_with(&all, PHOTO, name).unwrap());

    let why = open_with(&all[..2], PHOTO, name).unwrap_err().to_string();
    assert!(why.contains("cannot do that"), "{why}");
    assert!(!why.contains("photogon-heic"), "{why}");
    let why = open_with(&[SILENT], PHOTO, name).unwrap_err().to_string();
    assert!(why.contains("may be damaged"), "{why}");
    let why = open_with(&[GONE], PHOTO, name).unwrap_err().to_string();
    assert_eq!(why, MISSING);
}

#[cfg(unix)]
#[test]
fn nothing_is_left_behind() {
    const WHERE: Converter = stand_in!("png", "echo \"$0\" >&2");
    let why = convert(&WHERE, PHOTO).unwrap_err().to_string();
    // The folder was cut out of the message, so look for any of this test.
    assert!(why.ends_with("photo.heic"), "{why}");
    let folder = Folder::new("png").unwrap();
    let at = folder.at.clone();
    std::fs::write(&folder.files[1], b"x").unwrap();
    assert!(at.is_dir());
    drop(folder);
    assert!(!at.exists());
}

/// With the real thing, where it is installed.
#[cfg(target_os = "linux")]
#[test]
fn a_real_photo_opens_with_the_tool_of_this_system() {
    match open(PHOTO, Path::new("IMG_0042.HEIC")) {
        Ok(loaded) => is_upright(&loaded),
        Err(e) => assert!(
            e.to_string() == MISSING || e.to_string().contains("could not be read"),
            "{e}"
        ),
    }
    assert!(open(&PHOTO[..200], Path::new("cut.heic")).is_err());
}
