//! The files of the page. `build.rs` builds them from `apps/page` (docs/app.md).

use super::server::Answer;

/// The path, the type and the content of each file.
const FILES: &[(&str, &str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/page.rs"));

/// Where the page is: at the root, and at the addresses of its pages about AimPort, which it opens itself.
const PLACES: [&str; 6] = [
    "/",
    "/about",
    "/features",
    "/game-settings",
    "/changelog",
    "/credits",
];

/// Returns the file at a path.
pub fn find(path: &str) -> Option<Answer> {
    let wanted = if PLACES.contains(&path) {
        "/index.html"
    } else {
        path
    };
    let mut files = FILES.iter();
    let (_, kind, content) = files.find(|(path, ..)| *path == wanted)?;
    Some(Answer::file(kind, content))
}

#[cfg(test)]
mod tests;
