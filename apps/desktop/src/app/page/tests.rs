//! Tests for the page.

use super::*;

/// All files that the page names are there, and nothing else is found.
#[test]
fn files_are_there() {
    let (_, _, page) = FILES
        .iter()
        .find(|(path, ..)| *path == "/index.html")
        .unwrap();
    let page = String::from_utf8_lossy(page);
    for name in ["main.js", "styles.css"] {
        assert!(page.contains(name), "{name}");
        assert!(find(&format!("/{name}")).is_some(), "{name}");
    }
    assert!(find("/").is_some());
    assert!(find("/../Cargo.toml").is_none());
}
