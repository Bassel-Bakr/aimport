//! The `aimport` command, which converts scenarios, and inspects and validates
//! the files of all games.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use contracts::choices::{Choice, Choices};
use contracts::{Effort, Options};
use desktop::convert_all::{Request, convert_all};
use desktop::game_file::{self, GameFile};
use desktop::{app, convert};

/// Command line arguments.
#[derive(Parser)]
#[command(
    name = "aimport",
    version,
    about = "Port scenarios between aim trainers",
    after_help = game_file::list_games()
)]
struct Cli {
    /// What to do. Without it, the app starts, so that a double click is enough.
    #[command(subcommand)]
    command: Option<Command>,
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
        /// the source, and play them by all rules of both games. This can take a minute or
        /// more for a scenario. How much closer it gets was only measured in part.
        #[arg(long)]
        thorough: bool,
        /// Let bots of KovaaKs repeat the recorded movement of Aimbeast's bots, which else move at random with
        /// similar times. They do not turn around at walls then, and the movement is in a second file (.bin).
        #[arg(long)]
        recordings: bool,
    },
    /// Convert all scenarios in a folder and report what was lost.
    ///
    /// This is much faster than converting them one by one. It also finds those in
    /// the folders of that folder, skips those that are already for the game, and
    /// goes on if one of them cannot be converted.
    ConvertAll {
        /// The folder with the scenarios to read.
        input: PathBuf,
        /// The folder for all new files. None of them may exist yet. If several
        /// scenarios have the same name, the others get a number.
        output: PathBuf,
        /// The extension of the scenarios to write, which chooses the game.
        #[arg(long, value_name = "EXTENSION")]
        to: String,
        /// A text to put in front of the names of all new scenarios.
        #[arg(long, default_value = "", hide_default_value = true)]
        prefix: String,
        /// Another folder with files that the scenarios need, as for `convert`.
        #[arg(long, value_name = "FOLDER")]
        files: Option<PathBuf>,
        /// Search longer, as for `convert`.
        #[arg(long)]
        thorough: bool,
        /// Let bots repeat recorded movement, as for `convert`.
        #[arg(long)]
        recordings: bool,
    },
    /// Open a page that plays scenarios and their conversions in 3D.
    ///
    /// It lists the installed scenarios of all games, plays one of them next to its conversion with a free
    /// camera, shows the report, and can install the conversion. Everything stays on this computer.
    App {
        /// The folder of Steam or of one of its libraries. Without it, the app looks for the games.
        #[arg(long, value_name = "FOLDER")]
        steam: Option<PathBuf>,
        /// The number of the port for the page. Without it, it is 4747 or a free one.
        #[arg(long)]
        port: Option<u16>,
        /// Do not open the page in the browser.
        #[arg(long)]
        no_browser: bool,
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
    desktop::load();
    let Some(command) = Cli::parse().command else {
        return start();
    };
    let result = match command {
        Command::Convert {
            input,
            output,
            files,
            thorough,
            recordings,
        } => convert::convert(
            &input,
            &output,
            files.as_deref(),
            options(thorough, recordings),
        ),
        Command::ConvertAll {
            input,
            output,
            to,
            prefix,
            files,
            thorough,
            recordings,
        } => convert_folder(&Request {
            input: &input,
            output: &output,
            extension: &to,
            prefix: &prefix,
            files: files.as_deref(),
            options: options(thorough, recordings),
        }),
        Command::App {
            steam,
            port,
            no_browser,
        } => app::run(app::Options {
            steam,
            port,
            is_quiet: no_browser,
        }),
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

/// Starts the app for somebody who has clicked on the program. Its window would close at once after an error, so it
/// waits.
fn start() -> ExitCode {
    let Err(message) = app::run(app::Options::default()) else {
        return ExitCode::SUCCESS;
    };
    eprintln!("error: {message}\nPress Enter to close this window.");
    _ = io::stdin().read_line(&mut String::new());
    ExitCode::FAILURE
}

/// Returns what the user wants of a conversion.
fn options(thorough: bool, uses_recordings: bool) -> Options {
    Options {
        effort: if thorough {
            Effort::Thorough
        } else {
            Effort::default()
        },
        choices: Choices::default().with(Choice::Recordings, uses_recordings),
    }
}

/// Converts all scenarios in a folder, and prints the reports. All that could not be converted are in
/// one error, with a line for each.
fn convert_folder(request: &Request) -> Result<String, String> {
    let outcome = convert_all(request)?;
    let done = outcome.reports.len();
    let text = format!("{}converted scenarios: {done}\n", outcome.reports.concat());
    if outcome.failures.is_empty() {
        return Ok(text);
    }
    print(&text)?;
    let failures = outcome.failures.join("\n");
    Err(format!(
        "some scenarios could not be converted:\n{failures}"
    ))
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
