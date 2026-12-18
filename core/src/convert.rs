//! Conversion between any two games, through the shared model.

use std::error::Error;

use crate::games::{Game, NewScenario};
use crate::report::Report;

/// Converts a file called `name` (without its extension) to the files of another
/// game. The session settings, the score rules and the end conditions are
/// converted, and also the player, the weapons, the bots and the map if both
/// games can do that already.
pub fn convert(
    source: &dyn Game,
    target: &dyn Game,
    file: &[u8],
    name: &str,
) -> Result<(NewScenario, Report), Box<dyn Error>> {
    let (scenario, mut report) = source.read(file, name)?;
    let files = target.write(&scenario, &mut report)?;
    report.finish();
    Ok((files, report))
}

#[cfg(test)]
mod tests;
