//! The program for players: the app in a window of its own, without a console (docs/app.md).

#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

/// Command line arguments.
#[derive(Parser)]
#[command(
    name = "AimPort",
    version,
    about = "Play and convert scenarios of aim trainers"
)]
struct Cli {
    /// The folder of Steam or of one of its libraries. Without it, the app looks for the games.
    #[arg(long, value_name = "FOLDER")]
    steam: Option<PathBuf>,
}

/// Shows the app until its window is closed.
fn main() -> ExitCode {
    convert::load(desktop::CONSTANTS);
    let shown = desktop::app::show(Cli::parse().steam.as_deref());
    shown.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS)
}
