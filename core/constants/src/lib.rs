//! Reads the numbers that are not in the code from JSON files (docs/constants.md).

use std::collections::HashMap;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::{env, fs};

use serde::Deserialize;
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

impl<T: Deserialize<'static>> Numbers<T> {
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

impl<T: Deserialize<'static>> Deref for Numbers<T> {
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

/// Reads the file with a name, whose text stays there until the program ends.
pub fn read<T: Deserialize<'static>>(name: &str) -> T {
    let content = CARRIED
        .get()
        .map_or_else(|| from_folder(name), |all| from_all(all, name));
    let numbers = content.and_then(parsed);
    numbers.unwrap_or_else(|error| panic!("{FOLDER}/{name}.json: {error}"))
}

/// Returns the content of the file with a name in the folder.
fn from_folder(name: &str) -> Result<&'static str, String> {
    let file = format!("{FOLDER}/{name}.json");
    let starts = [
        env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from),
        env::current_exe().ok(),
    ];
    let mut starts = starts.iter().flatten();
    let found = starts.find_map(|start| above(start, &file));
    let path = found.ok_or("the file is neither beside nor above the program")?;
    let content = fs::read_to_string(path).map_err(|error| error.to_string())?;
    Ok(content.leak())
}

/// Returns a file that is in a folder or in one above it.
fn above(start: &Path, file: &str) -> Option<PathBuf> {
    let mut paths = start.ancestors().map(|folder| folder.join(file));
    paths.find(|path| path.is_file())
}

/// Returns the content of the file with a name out of all files.
fn from_all<'a>(content: &'a str, name: &str) -> Result<&'a str, String> {
    let files: HashMap<&str, &RawValue> = parsed(content)?;
    let file = files.get(name).ok_or("the file is missing")?;
    Ok(file.get())
}

/// Reads numbers out of the content of a file.
fn parsed<'a, T: Deserialize<'a>>(content: &'a str) -> Result<T, String> {
    serde_json::from_str(content).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests;
