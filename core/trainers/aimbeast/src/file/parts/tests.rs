//! Tests for the names of the files.

use super::*;
use crate::file::presets::MOVEMENT_RECORDS;
use crate::file::schema::MOVEMENT;

/// Names are valid on Windows and keep both names.
#[test]
fn names_are_valid_on_windows() {
    for (scenario, profile, expected) in [
        ("Box", "target", "Box - target"),
        (" A/B: \"C\"? ", "<x>|*\\", "A_B_ _C__ - _x____"),
        ("Box", "target 0.5.. ", "Box - target 0.5"),
        ("nul.txt", "a", "_nul.txt - a"),
        ("COM1.x", "a", "_COM1.x - a"),
        ("", "", "-"),
    ] {
        assert_eq!(file_name(scenario, profile), expected);
    }
    let long = file_name(&"é".repeat(300), &"b".repeat(300));
    assert_eq!(long, format!("{} - {}", "é".repeat(100), "b".repeat(80)));
}

/// Every number that is written is finite.
#[test]
fn numbers_are_finite() {
    assert_eq!(number(1.5), Value::Float(1.5));
    assert_eq!(number(1e300), Value::Float(f32::MAX));
    assert_eq!(number(f64::NEG_INFINITY), Value::Float(f32::MIN));
}

/// Files with the same name get a number unless they are equal.
#[test]
fn names_are_unique() {
    let mut parts = Parts::new("Box");
    let mut add = |name, weight| {
        let changes = vec![("LeftWeight", number(weight))];
        let added = parts.add(&MOVEMENT, name, &MOVEMENT_RECORDS, changes);
        added.expect("the file is small")
    };
    assert_eq!(add("target", 1.0), "Box - target");
    assert_eq!(add("target", 1.0), "Box - target");
    assert_eq!(add("TARGET", 2.0), "Box - TARGET (2)");
    assert_eq!(add("target", 3.0), "Box - target (3)");
    assert_eq!(add("target", 2.0), "Box - TARGET (2)");
    assert_eq!(parts.into_files().len(), 3);
}
