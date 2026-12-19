//! The `aimport` command, which converts scenarios, and inspects and validates
//! the files of all games.

mod convert;
mod game_file;
mod library;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use aimport_core::convert::Effort;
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
    /// score rules, the end conditions, the player, the weapons, the bots and the
    /// map are converted.
    ///
    /// If the scenario needs other files, they are looked for next to it, in the
    /// folders of its game next to that folder, in the folder of `--files` and in
    /// the game's own folder if the scenario is in a Steam library. The report
    /// lists those that are missing.
    Convert {
        /// The scenario file to read.
        input: PathBuf,
        /// The scenario file to write. The scenario is named after it, and other
        /// files that it needs get names that start with it, next to it. None of
        /// them may exist yet.
        output: PathBuf,
        /// Another folder with files that the scenario needs. It may also be the
        /// one that has the game's folders for them.
        #[arg(long, value_name = "FOLDER")]
        files: Option<PathBuf>,
        /// Search longer for settings with which some targets move even more like in
        /// the source. This takes up to half a minute for each target that needs it,
        /// such as those of VT Controlsphere, and nothing more for all others.
        #[arg(long)]
        thorough: bool,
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
        Command::Convert {
            input,
            output,
            files,
            thorough,
        } => convert::convert(&input, &output, files.as_deref(), effort(thorough)),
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

/// Returns the effort of a conversion, which is thorough if the user wants that.
fn effort(thorough: bool) -> Effort {
    if thorough {
        Effort::Thorough
    } else {
        Effort::default()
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
