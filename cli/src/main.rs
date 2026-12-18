//! The `aimport` command, which converts scenarios, and inspects and validates
//! the files of all games.

mod convert;
mod game_file;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use game_file::GameFile;

/// Command line arguments.
#[derive(Parser)]
#[command(
    name = "aimport",
    version,
    about = "Port scenarios between aim trainers",
    after_help = game_file::list_games()
)]
struct Cli {
    /// What to do.
    #[command(subcommand)]
    command: Command,
}

/// The available subcommands.
#[derive(Subcommand)]
enum Command {
    /// Convert a scenario to another game and report what was lost.
    ///
    /// The extensions of both files choose the games. The session settings, the
    /// score rules and the end conditions are converted. The player, the weapons
    /// and the bots are converted if both games can do that already, and maps
    /// are not converted yet.
    Convert {
        /// The scenario file to read.
        input: PathBuf,
        /// The scenario file to write. Other files that it needs get similar
        /// names next to it. None of them may exist yet.
        output: PathBuf,
    },
    /// Dump a file decoded.
    Inspect {
        /// A file of any known game.
        input: PathBuf,
    },
    /// Check that a file is valid.
    Validate {
        /// A file of any known game.
        input: PathBuf,
    },
}

/// Runs the chosen subcommand. Any error is printed and gives a failing exit
/// code.
fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Convert { input, output } => convert::convert(&input, &output),
        Command::Inspect { input } => inspect(&input),
        Command::Validate { input } => GameFile::load(&input).map(|file| report(&input, &file)),
    };
    match result.and_then(|text| print(&text)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Describes the whole content of a file.
fn inspect(path: &Path) -> Result<String, String> {
    let file = GameFile::load(path)?;
    let text = file.game.describe(&file.content, &file.extension);
    text.map_err(|problem| format!("{}: {problem}", path.display()))
}

/// Describes a file that was read without errors, with its warnings first.
fn report(path: &Path, file: &GameFile) -> String {
    format!(
        "{}{}: valid, {} warnings\n",
        file.warning_lines(path),
        path.display(),
        file.warnings.len()
    )
}

/// Writes text to standard output, which may be closed early.
fn print(text: &str) -> Result<(), String> {
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(|error| format!("cannot write the output: {error}"))
}
