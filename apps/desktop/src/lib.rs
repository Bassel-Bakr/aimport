//! The app on this computer, and what its commands share. `aimport` has the commands and serves the app to a browser, and
//! `aimport-window` shows it in a window (docs/app.md).

pub mod app;
pub mod convert;
pub mod convert_all;
pub mod game_file;
pub mod numbers;

use archive::ARCHIVE;
use desk::DESK;
pub use numbers::DESKTOP;

/// The numbers that a finished program carries. It is empty in others, which look for the folder (docs/constants.md).
const CONSTANTS: &str = include_str!(concat!(env!("OUT_DIR"), "/constants.json"));

/// Reads all numbers once, which every program does before anything else (docs/constants.md).
pub fn load() {
    ::convert::load(CONSTANTS);
    DESK.load();
    ARCHIVE.load();
    DESKTOP.load();
}
