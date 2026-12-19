//! Plays the start of a scenario and of its conversion without the games, and compares what a
//! player notices: where the start is, what is seen from there, the targets, their points and the
//! bullets.
//!
//! The rules come from the code of both games (docs/porting-followup.md), and the readers here
//! share nothing with the converter but the text encoding of KovaaKs and the parser of the save
//! format of Aimbeast. So a wrong reading, formula or constant of the converter is a difference
//! here. The report of the converter is not looked at, because a mistake does not get better by
//! being mentioned.

use std::collections::BTreeSet;

use aimport_core::games::FindFile;

mod aimbeast;
mod dashes;
mod flights;
mod keys;
pub mod known;
mod kovaaks;
pub mod rules;
mod shapes;
mod space;
mod tests;
mod tries;
mod world;

use rules::Finding;
use world::World;

/// What the comparison of a scenario with its conversion found.
pub struct Outcome {
    /// Everything that differs.
    pub findings: Vec<Finding>,
    /// What was not compared.
    pub unchecked: BTreeSet<String>,
}

/// Reads a scenario of one of the games.
fn read(extension: &str, file: &[u8], files: FindFile) -> Result<World, String> {
    if extension == "sce" {
        kovaaks::read(file)
    } else {
        aimbeast::read(file, files)
    }
}

/// Compares a scenario with its conversion. Both have their extension, the file and a way to find
/// the files that it needs. The whole map of the conversion may be higher by a distance, which
/// nobody notices. Any other difference in height is still one.
pub fn compare(
    before: (&str, &[u8], FindFile),
    after: (&str, &[u8], FindFile),
    lift: f64,
) -> Result<Outcome, String> {
    let before = read(before.0, before.1, before.2)?;
    let mut after = read(after.0, after.1, after.2)?;
    after.lower(lift);
    let worlds = [&before, &after];
    let shapes = worlds.iter().flat_map(|world| &world.unknown_shapes);
    let shapes = shapes.map(|shape| format!("start and view, because of the {shape}"));
    let points = worlds.iter().flat_map(|world| &world.unknown_points);
    let points = points.map(|points| format!("points, because of {points}"));
    let others = worlds
        .iter()
        .flat_map(|world| world.unknown.iter().cloned());
    Ok(Outcome {
        unchecked: shapes.chain(points).chain(others).collect(),
        findings: rules::judge(&before, &after),
    })
}
