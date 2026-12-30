//! Stops the build if a number of the program is neither in the code of a game nor allowed by the user (docs/constants.md, "Where a number comes from").
//!
//! There is no way to turn this off. `cargo build` says what is wrong and what to do.

/// The check itself.
#[path = "src/lib.rs"]
mod sources;

use std::collections::BTreeSet;
use std::path::Path;

/// Looks at all numbers again each time that the code, the constants or the lists have changed.
fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = sources::code(&root);
    let folders: BTreeSet<_> = files.iter().filter_map(|file| file.parent()).collect();
    let watched = folders
        .into_iter()
        .chain(files.iter().map(|file| file.as_path()));
    for path in watched {
        println!("cargo::rerun-if-changed={}", path.display());
    }
    for path in [
        "constants",
        sources::LISTS,
        "core/sources/src",
        "core/sources/build.rs",
    ] {
        println!("cargo::rerun-if-changed={}", root.join(path).display());
    }
    for problem in sources::problems(&root) {
        for line in problem.lines() {
            println!("cargo::error={line}");
        }
    }
}
