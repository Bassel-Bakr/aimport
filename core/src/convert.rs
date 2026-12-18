//! Conversion between any two games, through the shared model.

use std::error::Error;

use crate::games::Game;
use crate::report::Report;

/// Converts a file called `name` (without its extension) to a file of another
/// game. The session settings, the score rules and the end conditions are
/// converted. The names of the map, character and bots are copied, but not
/// their content.
pub fn convert(
    source: &dyn Game,
    target: &dyn Game,
    file: &[u8],
    name: &str,
) -> Result<(Vec<u8>, Report), Box<dyn Error>> {
    let (scenario, mut report) = source.read(file, name)?;
    let content = target.write(&scenario, &mut report)?;
    report.finish();
    Ok((content, report))
}

#[cfg(test)]
mod tests;
