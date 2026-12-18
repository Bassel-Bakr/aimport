//! The `convert` subcommand.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use aimport_core::convert::{Report, kovaaks_to_aimbeast};
use aimport_core::formats::aimbeast::Container;
use aimport_core::formats::kovaaks::Document;

use crate::scenario_file::{ScenarioFile, has_extension};

/// Converts a file and returns the report. The output must not exist yet.
pub fn convert(input: &Path, output: &Path) -> Result<String, String> {
    let file = ScenarioFile::load(input)?;
    let (content, report) = match &file {
        ScenarioFile::Kovaaks(_, document) if has_extension(output, "scen") => {
            to_scen(document).map_err(|error| format!("{}: {error}", input.display()))?
        }
        ScenarioFile::Aimbeast(_) if has_extension(output, "sce") => {
            return Err("converting .scen to .sce is not implemented yet".to_owned());
        }
        _ => {
            let path = output.display();
            return Err(format!(
                "{path}: convert writes a .sce file as a .scen file"
            ));
        }
    };
    create(output, |file| file.write_all(&content))?;
    Ok(format!(
        "{}{report}wrote {}\n",
        file.warning_lines(input),
        output.display()
    ))
}

/// Converts a KovaaKs scenario to the bytes of an Aimbeast file.
fn to_scen(document: &Document) -> Result<(Vec<u8>, Report), String> {
    let (scenario, report) = kovaaks_to_aimbeast(document).map_err(|error| error.to_string())?;
    let payload = scenario.encode().map_err(|problem| problem.to_string())?;
    let file = Container::from(payload).write();
    Ok((file.map_err(|error| error.to_string())?, report))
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
