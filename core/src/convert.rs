//! Conversion between any two games, through the shared model.

use std::error::Error;

use crate::games::{FindFile, Game, NewScenario};
use crate::report::Report;

/// Converts a file called `name` (without its extension) to the files of another
/// game: the session settings, the score rules, the end conditions, the player,
/// the weapons, the bots and the map. `find_file` finds the other files that the
/// source needs. Each one that is missing or damaged is reported, and the new
/// scenario gets something plain instead.
pub fn convert(
    source: &dyn Game,
    target: &dyn Game,
    file: &[u8],
    name: &str,
    find_file: FindFile,
) -> Result<(NewScenario, Report), Box<dyn Error>> {
    let (scenario, mut report) = source.read(file, name, find_file)?;
    let files = target.write(&scenario, &mut report)?;
    report.finish();
    Ok((files, report))
}

#[cfg(test)]
mod tests;
