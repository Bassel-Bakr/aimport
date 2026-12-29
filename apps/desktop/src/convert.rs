//! The `convert` subcommand.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::game_file::{GameFile, find_scenario_game};
use contracts::Options;
use convert::{Conversion, Played};
use platform::library::Library;

/// Converts a file and returns the report. The scenario and its parts are named
/// after the output file. Files that the old scenario needs may
/// also be in another folder. Those that the new one needs are written next to
/// it. None of them may exist yet. The options say what somebody wants of the conversion.
pub fn convert(
    input: &Path,
    output: &Path,
    files: Option<&Path>,
    options: Options,
) -> Result<String, String> {
    read(input, output, files, options)?.convert()?.save()
}

/// A scenario that has been read, and is to be converted.
pub struct Unwritten {
    /// Its file.
    pub input: PathBuf,
    /// The scenario file to write.
    output: PathBuf,
    /// Lines about oddities of its file.
    warnings: String,
    /// The scenario.
    pub conversion: Conversion<'static>,
}

/// Reads a scenario to [`convert`] it.
pub fn read(
    input: &Path,
    output: &Path,
    files: Option<&Path>,
    options: Options,
) -> Result<Unwritten, String> {
    let target = find_scenario_game(output)?;
    find_scenario_game(input)?;
    let file = GameFile::load(input)?;
    if file.game.extension() == target.extension() {
        let path = output.display();
        let game = target.name();
        return Err(format!("{path}: the input is already for {game}"));
    }
    if let Some(folder) = files.filter(|folder| !folder.is_dir()) {
        return Err(format!("{}: this is not a folder", folder.display()));
    }
    let library = Library::new(file.game, input, files);
    let find_file = |name: &_| library.find(name);
    let name = input.file_stem().unwrap_or_default().to_string_lossy();
    let new_name = output.file_stem().unwrap_or_default().to_string_lossy();
    let source = Played {
        game: file.game,
        file: &file.content,
        name: &name,
        find_file: &find_file,
    };
    let conversion = Conversion::read(source, target, &new_name, options);
    let conversion = conversion.map_err(|error| format!("{}: {error}", input.display()))?;
    Ok(Unwritten {
        input: input.to_owned(),
        output: output.to_owned(),
        warnings: file.warning_lines(input),
        conversion,
    })
}

impl Unwritten {
    /// Builds the new files.
    pub fn convert(&self) -> Result<Unsaved, String> {
        let converted = self.conversion.write();
        let (new, report) =
            converted.map_err(|error| format!("{}: {error}", self.input.display()))?;
        let parts = new.parts.into_iter();
        let parts = parts.map(|part| (self.output.with_file_name(part.file_name()), part.content));
        let mut files: Vec<_> = parts.collect();
        files.push((self.output.clone(), new.content));
        Ok(Unsaved {
            files,
            report: format!("{}{report}", self.warnings),
        })
    }
}

/// The files of a new scenario, which are not on the disk yet.
pub struct Unsaved {
    /// Where each file goes, and its content.
    files: Vec<(PathBuf, Vec<u8>)>,
    /// What became of the old scenario.
    report: String,
}

impl Unsaved {
    /// Writes the files, and returns the report with their paths.
    pub fn save(self) -> Result<String, String> {
        create_all(&self.files)?;
        let written = self.files.iter();
        let written = written.map(|(path, _)| format!("wrote {}\n", path.display()));
        Ok(self.report + &written.collect::<String>())
    }
}

/// Creates all files or none. Files that exist already stay as they are.
fn create_all(files: &[(PathBuf, Vec<u8>)]) -> Result<(), String> {
    if let Some((path, _)) = files.iter().find(|(path, _)| path.exists()) {
        return Err(format!("{}: the file exists already", path.display()));
    }
    for (index, (path, content)) in files.iter().enumerate() {
        create(path, |file| file.write_all(content))
            .map_err(|error| remove_all(&files[..index], error))?;
    }
    Ok(())
}

/// Removes files that were created before an error, and adds those that stay to
/// the error.
fn remove_all(files: &[(PathBuf, Vec<u8>)], error: String) -> String {
    let remaining = files
        .iter()
        .filter(|(path, _)| fs::remove_file(path).is_err());
    remaining.fold(error, |error, (path, _)| {
        format!("{error}, and {} is still there", path.display())
    })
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

#[cfg(test)]
mod tests;
