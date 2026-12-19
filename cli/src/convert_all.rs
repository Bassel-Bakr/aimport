//! The `convert-all` subcommand.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use aimport_core::convert::Effort;
use aimport_core::parallel::in_parallel;

use crate::convert::convert;
use crate::game_file::{extension_of, scenario_game};

/// What to convert, and how.
pub struct Request<'a> {
    /// Folder with the scenarios to read, which may be in folders of it.
    pub input: &'a Path,
    /// Folder for all new files.
    pub output: &'a Path,
    /// Extension of the scenarios to write, which chooses the game.
    pub extension: &'a str,
    /// Text in front of the names of all new scenarios.
    pub prefix: &'a str,
    /// Another folder with files that the scenarios need.
    pub files: Option<&'a Path>,
    /// How long each conversion may take.
    pub effort: Effort,
}

/// What became of the scenarios of a folder.
#[derive(Default)]
pub struct Outcome {
    /// The reports of all that were converted, in the order of their paths.
    pub reports: Vec<String>,
    /// Why the others were not.
    pub failures: Vec<String>,
}

/// One scenario.
struct Job {
    /// Its file.
    input: PathBuf,
    /// The scenario file to write.
    output: PathBuf,
}

/// Converts all scenarios of other games in a folder. One that fails does not stop the others.
pub fn convert_all(request: &Request) -> Result<Outcome, String> {
    let target = scenario_game(request.extension)
        .ok_or_else(|| format!("no game has .{} scenarios", request.extension))?;
    let mut inputs = Vec::new();
    collect(request.input, &mut inputs)?;
    inputs.retain(|path| {
        scenario_game(&extension_of(path))
            .is_some_and(|game| game.extension() != target.extension())
    });
    inputs.sort();
    fs::create_dir_all(request.output)
        .map_err(|error| format!("{}: {error}", request.output.display()))?;
    let results = in_parallel(&name_all(inputs, request), |job| run(job, request));
    let mut outcome = Outcome::default();
    for result in results {
        match result {
            Ok(report) => outcome.reports.push(report),
            Err(failure) => outcome.failures.push(failure),
        }
    }
    Ok(outcome)
}

/// Converts one scenario, and puts its path in front of the report.
fn run(job: &Job, request: &Request) -> Result<String, String> {
    let report = convert(&job.input, &job.output, request.files, request.effort)?;
    Ok(format!("{}:\n{report}", job.input.display()))
}

/// Lists all files in a folder and in the folders of it.
fn collect(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let describe = |error| format!("{}: {error}", folder.display());
    for entry in fs::read_dir(folder).map_err(describe)? {
        let entry = entry.map_err(describe)?;
        if entry.file_type().map_err(describe)?.is_dir() {
            collect(&entry.path(), files)?;
        } else {
            files.push(entry.path());
        }
    }
    Ok(())
}

/// Chooses the file for each scenario. Those with the same name in other folders get a number,
/// because all new files are in one folder, where upper and lower case may be the same.
fn name_all(inputs: Vec<PathBuf>, request: &Request) -> Vec<Job> {
    let mut used = HashSet::new();
    let jobs = inputs.into_iter().map(|input| {
        let stem = input.file_stem().unwrap_or_default().to_string_lossy();
        let name = format!("{}{stem}", request.prefix);
        let numbered = (2..).map(|number| format!("{name} ({number})"));
        let name = std::iter::once(name.clone())
            .chain(numbered)
            .find(|name| used.insert(name.to_lowercase()))
            .unwrap_or_default();
        let output = request.output.join(format!("{name}.{}", request.extension));
        Job { input, output }
    });
    jobs.collect()
}
