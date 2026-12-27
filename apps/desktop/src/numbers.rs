//! The numbers of this crate, which are in `constants/desktop.json` (docs/constants.md).

use constants::Numbers;
use serde::Deserialize;

/// All numbers of this crate.
pub static DESKTOP: Numbers<All> = Numbers::new("desktop");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct All {
    /// Those of `app`.
    pub app: App,
    /// Those of `app::server`.
    pub app_server: AppServer,
    /// Those of `convert_all`.
    pub convert_all: ConvertAll,
    /// Those of `app::shown`.
    pub app_shown: AppShown,
}

/// The numbers of `app`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    /// The port that the page usually has.
    pub port: u16,
}

/// The numbers of `app::server`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppServer {
    /// Most bytes of a request that are read before its content.
    pub longest: u64,
    /// Most bytes of the content of a request.
    pub largest: u64,
}

/// The numbers of `convert_all`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConvertAll {
    /// Number of threads that write files. More are not faster in one folder.
    pub writers: usize,
}

/// The numbers of `app::shown`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppShown {
    /// Width and height of the window at first, and the smallest ones.
    pub sizes: [[f64; 2]; 2],
}
