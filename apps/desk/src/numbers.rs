//! The numbers of this crate, which are in `constants/desk.json` (docs/constants.md).

use constants::Numbers;
use serde::Deserialize;

/// All numbers of this crate.
pub static DESK: Numbers<All> = Numbers::new("desk");

/// All numbers of this crate, by the module that uses them.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct All {
    /// Those of `lib`.
    pub general: General,
    /// Those of `movement`.
    pub movement: Movement,
}

/// The numbers of `lib`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct General {
    /// Shortest and longest time in seconds for which a scenario is played.
    pub times: [f64; 2],
    /// Shortest time in seconds after which bots can die.
    pub shortest_life: f64,
    /// Seconds for which a scenario is played to compare it with others.
    pub look: f64,
    /// Seconds after which bots die then, if somebody clicks on them.
    pub clicked: f64,
    /// The number from which all chance comes then.
    pub same: u64,
    /// Most characters of the name of a copy. Its files have even longer ones.
    pub longest: usize,
}

/// The numbers of `movement`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Movement {
    /// How many runs are played for each movement that is wanted, because some have no new one.
    pub tries: usize,
    /// Most movements that are saved together, so that no request runs for hours.
    pub most: f64,
    /// A way in centimetres from one moment to the next that is a jump to another place.
    pub jump: f64,
    /// Distance in centimetres from a straight way within which a path has no turn.
    pub beside: f64,
    /// Slowest mean speed of a path in centimetres a second.
    pub slowest: f64,
}
