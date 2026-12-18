//! Names of files that a scenario needs, which other people wrote.

use std::fmt;

/// Characters that Windows does not allow in file names.
const FORBIDDEN: &str = "<>:\"/\\|?*";

/// File names that Windows keeps for devices, whatever the extension is. The
/// numbered ones are not here.
const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// Name of a file with its extension. It never has a folder, a drive or
/// anything else that could lead out of the folder where the file is looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileName {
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
            stem: stem.to_owned(),
            extension,
        })
    }
}

impl fmt::Display for FileName {
    /// Writes the name with the extension.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.stem, self.extension)
    }
}

/// Tells whether Windows allows a character in a file name.
pub(super) fn is_allowed(character: char) -> bool {
    !FORBIDDEN.contains(character) && !character.is_control()
}

/// Tells whether Windows takes a file name for a device.
pub(super) fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end().to_uppercase();
    let port = stem.strip_prefix("COM").or(stem.strip_prefix("LPT"));
    let is_port = port.is_some_and(|port| port.chars().count() == 1);
    is_port || DEVICES.contains(&stem.as_str())
}

/// Tests for the names.
#[cfg(test)]
mod tests {
    use super::*;

    /// Names with dots and other alphabets are fine, and get their extension.
    #[test]
    fn names_get_an_extension() {
        for name in ["PISTOL", "a..b", "V1.5 hard", "über", "COMBO", ".a"] {
            let found = FileName::new(name, "bot").expect(name);
            assert_eq!(found.to_string(), format!("{name}.bot"));
        }
    }

    /// No name leads to another folder, a drive, a stream or a device.
    #[test]
    fn names_cannot_leave_their_folder() {
        for name in [
            "",
            " ",
            ".",
            "..",
            ". .",
            "../a",
            "..\\a",
            "a/b",
            "a\\b",
            "/a",
            "\\\\host\\a",
            "C:a",
            "C:\\a",
            "a:b",
            "a\0",
            "a\nb",
            "*",
            "a?",
            "NUL",
            "con",
            "com1",
            "LPT9.x",
            "aux .b",
        ] {
            assert_eq!(FileName::new(name, "bot"), None, "{name:?}");
        }
    }
}
