//! Tests for the opened files.

use super::*;
use contracts::choices::Choices;

/// The end of each scenario of KovaaKs.
const MAP: &str = "\n[Map Data]\n{\"version\":\"1.0.0\",\"objects\":[]}";

/// Files with the same name take the place of older ones, and only scenarios are in the list.
#[test]
fn files_are_opened() {
    let mut shelf = Shelf::default();
    for (name, text) in [
        ("b.sce", "Name=1"),
        ("A.sce", "Name=2"),
        ("B.SCE", "Name=3"),
    ] {
        let text = format!("{text}{MAP}");
        shelf.open(name, text.as_bytes()).expect("it is valid");
    }
    let lines = shelf.lines();
    let lines: Vec<_> = lines.iter().map(|it| (it.id, it.name.as_str())).collect();
    assert_eq!(lines, [(1, "A"), (0, "B")]);
    let name = FileName::new("b", "sce").expect("it is valid");
    let expected = format!("Name=3{MAP}").into_bytes();
    assert_eq!(shelf.find(&name), Some(expected.clone()));
    let deep = FileName::inside("more/b", "sce").expect("it is valid");
    assert_eq!(shelf.find(&deep), None);
    assert_eq!(shelf.find_for_run(&deep), Some(expected));
    for (name, text) in [("a.txt", "Name=1"), ("a.scen", "Name=1"), ("a", "")] {
        assert!(shelf.open(name, text.as_bytes()).is_err(), "{name}");
    }
    assert!(
        shelf
            .old(Some(2.0), Choices::default(), &|_| None, &|_, _| None)
            .is_err()
    );
}
