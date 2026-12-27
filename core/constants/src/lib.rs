//! Reads the numbers that are not in the code from JSON files (docs/constants.md).

use std::collections::HashMap;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::{env, fs};

use serde::de::DeserializeOwned;
use serde_json::value::RawValue;

/// The folder with the files.
const FOLDER: &str = "constants";

/// All files as one, if the program carries them.
static CARRIED: OnceLock<&str> = OnceLock::new();

/// The numbers of a crate, which are read once.
#[derive(Debug)]
pub struct Numbers<T> {
    /// The name of their file.
    name: &'static str,
    /// The numbers, if they have been read.
    all: OnceLock<T>,
}

impl<T: DeserializeOwned> Numbers<T> {
    /// Returns those in the file with a name, which is not read yet.
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            all: OnceLock::new(),
        }
    }

    /// Reads them, unless that has happened before.
    #[cold]
    pub fn load(&self) -> &T {
        self.all.get_or_init(|| read(self.name))
    }
}

impl<T: DeserializeOwned> Deref for Numbers<T> {
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &T {
        match self.all.get() {
            Some(all) => all,
            None => self.load(),
        }
    }
}

/// Gives the program all files as one object with their names, so that it does not look for the folder. Without content, it
/// still does.
pub fn carry(content: &'static str) {
    if !content.is_empty() {
        CARRIED.get_or_init(|| content);
    }
}

/// Reads the file with a name.
fn read<T: DeserializeOwned>(name: &str) -> T {
    let numbers = CARRIED.get().map_or_else(
        || from_folder(name),
        |content| from_all(content, name).and_then(|content| parsed(&content)),
    );
    numbers.unwrap_or_else(|error| panic!("{FOLDER}/{name}.json: {error}"))
}

/// Reads the file with a name out of the folder.
fn from_folder<T: DeserializeOwned>(name: &str) -> Result<T, String> {
    let file = format!("{FOLDER}/{name}.json");
    let starts = [
        env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from),
        env::current_exe().ok(),
    ];
    let mut starts = starts.iter().flatten();
    let found = starts.find_map(|start| above(start, &file));
    let path = found.ok_or("the file is neither beside nor above the program")?;
    parsed(&fs::read_to_string(path).map_err(|error| error.to_string())?)
}

/// Returns a file that is in a folder or in one above it.
fn above(start: &Path, file: &str) -> Option<PathBuf> {
    let mut paths = start.ancestors().map(|folder| folder.join(file));
    paths.find(|path| path.is_file())
}

/// Returns the content of the file with a name out of all files.
fn from_all(content: &str, name: &str) -> Result<String, String> {
    let mut files: HashMap<String, Box<RawValue>> = parsed(content)?;
    let file = files.remove(name).ok_or("the file is missing")?;
    Ok(file.get().to_owned())
}

/// Reads numbers out of the content of a file.
fn parsed<T: DeserializeOwned>(content: &str) -> Result<T, String> {
    serde_json::from_str(content).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests;
