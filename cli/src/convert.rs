//! The `convert` subcommand.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use crate::game_file::{GameFile, find_scenario_game};

/// Converts a file and returns the report. The output must not exist yet.
pub fn convert(input: &Path, output: &Path) -> Result<String, String> {
    let target = find_scenario_game(output)?;
    find_scenario_game(input)?;
    let file = GameFile::load(input)?;
    if file.game.extension() == target.extension() {
        let path = output.display();
        let game = target.name();
        return Err(format!("{path}: the input is already for {game}"));
    }
    let name = input.file_stem().unwrap_or_default().to_string_lossy();
    let converted = aimport_core::convert::convert(file.game, target, &file.content, &name);
    let (content, report) = converted.map_err(|error| format!("{}: {error}", input.display()))?;
    create(output, |file| file.write_all(&content))?;
    Ok(format!(
        "{}{report}wrote {}\n",
        file.warning_lines(input),
        output.display()
    ))
}

/// Creates a file and removes it again if it cannot be written. An existing
/// file is an error and stays as it is.
fn create(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> Result<(), String> {
    let describe = |error: io::Error| format!("{}: {error}", path.display());
    let mut file = File::create_new(path).map_err(describe)?;
    let written = write(&mut file);
    drop(file);
    written.map_err(|error| match fs::remove_file(path) {
        Ok(()) => describe(error),
        Err(_) => format!(
            "{}, and the incomplete file is still there",
            describe(error)
        ),
    })
}

/// Tests for writing files.
#[cfg(test)]
mod tests {
    use super::*;

    /// A write that fails halfway leaves no file.
    #[test]
    fn create_removes_an_incomplete_file() {
        let name = format!("aimport-incomplete-{}.scen", std::process::id());
        let path = std::env::temp_dir().join(name);
        let result = create(&path, |file| {
            file.write_all(b"half")?;
            Err(io::Error::other("the disk is full"))
        });
        let error = result.expect_err("the write fails");
        assert!(error.ends_with("the disk is full"), "{error}");
        assert!(!path.exists());
    }
}
