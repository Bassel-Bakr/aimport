//! Tests for the names.

use super::*;

/// Names with dots and other alphabets are fine, and get their extension.
#[test]
fn names_get_an_extension() {
    for name in ["PISTOL", "a..b", "V1.5 hard", "über", "COMBO", ".a"] {
        let found = FileName::new(name, "bot").expect(name);
        assert_eq!(found.to_string(), format!("{name}.bot"));
    }
}

/// No name leads to another folder, a drive, a stream or a device.
#[test]
fn names_cannot_leave_their_folder() {
    for name in [
        "",
        " ",
        ".",
        "..",
        ". .",
        "../a",
        "..\\a",
        "a/b",
        "a\\b",
        "/a",
        "\\\\host\\a",
        "C:a",
        "C:\\a",
        "a:b",
        "a\0",
        "a\nb",
        "*",
        "a?",
        "NUL",
        "con",
        "com1",
        "LPT9.x",
        "aux .b",
    ] {
        assert_eq!(FileName::new(name, "bot"), None, "{name:?}");
    }
}
