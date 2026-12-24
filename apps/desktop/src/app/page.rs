//! The files of the page. `build.rs` builds them from `cli/page` (docs/app.md).

use super::server::Answer;

/// The path, the type and the content of each file.
const FILES: &[(&str, &str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/page.rs"));

/// Returns the file at a path. The page itself is at the root.
pub fn find(path: &str) -> Option<Answer> {
    let wanted = if path == "/" { "/index.html" } else { path };
    let mut files = FILES.iter();
    let (_, kind, content) = files.find(|(path, ..)| *path == wanted)?;
    Some(Answer::file(kind, content))
}

/// Tests for the page.
#[cfg(test)]
mod tests {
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
}
