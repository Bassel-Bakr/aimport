//! Tables of settings that are JSON files next to the code that uses them. They are part of the
//! program, and each is read once, when it is first needed.

use std::sync::LazyLock;

use serde::Deserialize;

/// A table that is read when it is first needed.
pub type Table<T> = LazyLock<T>;

/// Reads the content of a table.
pub fn read<T: Deserialize<'static>>(content: &'static str) -> T {
    serde_json::from_str(content).expect("the tables of the program are valid")
}
