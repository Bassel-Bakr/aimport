//! Tests for reading numbers.

use super::*;

/// The content of two files as one.
const ALL: &str = r#"{"one": {"size": 1.5}, "two": {"size": 2}}"#;

/// A program that carries all files finds each by its name.
#[test]
fn files_have_names() {
    let size = |name| {
        let content = from_all(ALL, name)?;
        let numbers: HashMap<String, f64> = parsed(&content)?;
        Ok::<_, String>(numbers["size"])
    };
    assert_eq!([size("one"), size("two")], [Ok(1.5), Ok(2.0)]);
    assert!(size("three").is_err());
}

/// What a file says is what the program calculates with, up to the last digit.
#[test]
fn numbers_are_exact() {
    let numbers: Vec<f64> = parsed("[0.23076923076923078, 2.0999999046325684]").expect("valid");
    assert_eq!(numbers, [6.0 / 26.0, f64::from(2.1_f32)]);
}

/// Tests find the folder above themselves, and nothing else with that name.
#[test]
fn folders_are_above() {
    let program = env::current_exe().expect("a test has a file");
    assert!(above(&program, "constants/geometry.json").is_some());
    assert!(above(&program, "constants/unknown.json").is_none());
}
