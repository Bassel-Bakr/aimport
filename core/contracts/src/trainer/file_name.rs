//! Names of files that a scenario needs, which other people wrote.

use std::fmt;

/// Characters that Windows does not allow in file names.
const FORBIDDEN: &str = "<>:\"/\\|?*";

/// File names that Windows keeps for devices, whatever the extension is. The
/// numbered ones are not here.
const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// Name of a file with its extension. It never has a drive or anything else that could lead out of the folder where the file is looked for, and only one from
/// [`FileName::inside`] can have folders inside of that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileName {
    /// The folders before it, each with a slash behind it.
    folder: String,
    /// Name without the extension.
    stem: String,
    /// Extension, without the dot.
    extension: &'static str,
}

impl FileName {
    /// Builds a name from its part before the extension, unless Windows does not
    /// allow it as the name of a file.
    pub fn new(stem: &str, extension: &'static str) -> Option<Self> {
        let has_letter = stem.chars().any(|letter| !matches!(letter, '.' | ' '));
        (has_letter && stem.chars().all(is_allowed) && !is_device(stem)).then(|| Self {
            folder: String::new(),
            stem: stem.to_owned(),
            extension,
        })
    }

    /// Builds a name that may have folders before it, unless Windows does not allow one of these names or they lead out of the first folder.
    pub fn inside(path: &str, extension: &'static str) -> Option<Self> {
        let parts = parts(path)?;
        let (stem, folders) = parts.split_last()?;
        let folders = folders.iter().map(|name| Self::new(name, extension));
        let folders = folders.map(|name| Some(format!("{}/", name?.stem)));
        Some(Self {
            folder: folders.collect::<Option<_>>()?,
            ..Self::new(stem, extension)?
        })
    }

    /// Tells whether it has folders before it.
    pub fn has_folder(&self) -> bool {
        !self.folder.is_empty()
    }

    /// Returns it without these folders.
    pub fn alone(&self) -> Self {
        Self {
            folder: String::new(),
            ..self.clone()
        }
    }

    /// Returns the extension, without the dot.
    pub fn extension(&self) -> &'static str {
        self.extension
    }
}

/// Tells whether a path leads out of the folder in which it begins.
pub fn leads_out(path: &str) -> bool {
    parts(path).is_none()
}

/// Returns the names that are left of a path as Windows reads it, unless it leads out of the folder in which it begins. The last one can be empty.
fn parts(path: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let (folders, name) = path.rsplit_once(['/', '\\']).unwrap_or(("", path));
    for part in folders.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => _ = parts.pop()?,
            _ => parts.push(part),
        }
    }
    parts.push(name);
    Some(parts)
}

impl fmt::Display for FileName {
    /// Writes the name with the extension, after its folders.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}.{}", self.folder, self.stem, self.extension)
    }
}

/// Tells whether Windows allows a character in a file name.
pub fn is_allowed(character: char) -> bool {
    !FORBIDDEN.contains(character) && !character.is_control()
}

/// Tells whether Windows takes a file name for a device.
pub fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end().to_uppercase();
    let port = stem.strip_prefix("COM").or(stem.strip_prefix("LPT"));
    let is_port = port.is_some_and(|port| port.chars().count() == 1);
    is_port || DEVICES.contains(&stem.as_str())
}

#[cfg(test)]
mod tests;
