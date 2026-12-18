//! The `aimport` command, which inspects and validates scenario files.

mod scenario_file;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use scenario_file::ScenarioFile;

/// Command line arguments.
#[derive(Parser)]
#[command(
    name = "aimport",
    version,
    about = "Port aim-training scenarios between KovaaKs and Aimbeast"
)]
struct Cli {
    /// What to do.
    #[command(subcommand)]
    command: Command,
}

/// The available subcommands.
#[derive(Subcommand)]
enum Command {
    /// Convert a scenario between games (not implemented yet).
    Convert {
        /// Scenario file to read.
        input: PathBuf,
        /// Scenario file to write.
        output: PathBuf,
    },
    /// Dump a scenario file decoded.
    Inspect {
        /// A .sce or .scen file.
        input: PathBuf,
    },
    /// Check that a scenario file is valid.
    Validate {
        /// A .sce or .scen file.
        input: PathBuf,
    },
}

/// Runs the chosen subcommand. Any error is printed and gives a failing exit
/// code.
fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Convert { input, output } => Err(format!(
            "cannot convert {} to {}: convert is not implemented yet",
            input.display(),
            output.display()
        )),
        Command::Inspect { input } => ScenarioFile::load(&input).map(|file| file.dump()),
        Command::Validate { input } => ScenarioFile::load(&input).map(|file| report(&input, &file)),
    };
    match result.and_then(|text| print(&text)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Describes a file that was read without errors, with its warnings first.
fn report(path: &Path, file: &ScenarioFile) -> String {
    let path = path.display();
    let warnings = file.warnings();
    let mut text: String = warnings
        .iter()
        .map(|warning| format!("warning: {path}: {warning}\n"))
        .collect();
    text.push_str(&format!("{path}: valid, {} warnings\n", warnings.len()));
    text
}

/// Writes text to standard output, which may be closed early.
fn print(text: &str) -> Result<(), String> {
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(|error| format!("cannot write the output: {error}"))
}
