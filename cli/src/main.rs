//! The `aimport` command, which converts, inspects and validates scenario files.

mod convert;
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
    /// Convert a KovaaKs scenario to Aimbeast and report what was lost.
    ///
    /// Only the session settings, the score rules and the kill limit are
    /// converted so far.
    Convert {
        /// A .sce file.
        input: PathBuf,
        /// The .scen file to write, which must not exist yet.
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
        Command::Convert { input, output } => convert::convert(&input, &output),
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
    format!(
        "{}{}: valid, {} warnings\n",
        file.warning_lines(path),
        path.display(),
        file.warnings().len()
    )
}

/// Writes text to standard output, which may be closed early.
fn print(text: &str) -> Result<(), String> {
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(|error| format!("cannot write the output: {error}"))
}
