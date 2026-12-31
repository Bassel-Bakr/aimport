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

/// A name can only have folders before it where somebody asks for that, and never leads out of the first one. Windows reads such a path in the same way.
#[test]
fn folders_stay_inside() {
    for (path, expected) in [
        ("a", "a.bot"),
        ("more/a", "more/a.bot"),
        ("more\\V1.5\\a", "more/V1.5/a.bot"),
        ("/more//./a", "more/a.bot"),
        ("more/../a", "a.bot"),
    ] {
        let found = FileName::inside(path, "bot").expect(path);
        assert_eq!(found.to_string(), expected);
        assert_eq!(found.has_folder(), expected.contains('/'));
        assert_eq!(found.alone().to_string(), "a.bot");
        assert!(!leads_out(path), "{path}");
    }
    for path in ["", "more/", "more/..", "C:/a", "nul/a", "a/b?", "*/a"] {
        assert_eq!(FileName::inside(path, "bot"), None, "{path}");
        assert!(!leads_out(path), "{path}");
    }
    for path in ["../a", "..\\a", "more/../../a", "/../a"] {
        assert_eq!(FileName::inside(path, "bot"), None, "{path}");
        assert!(leads_out(path), "{path}");
    }
}
