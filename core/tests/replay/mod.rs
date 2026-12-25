//! Plays the start of a scenario and of its conversion without the games, and compares what a
//! player notices: where the start is, what is seen from there, the targets, their points and the
//! bullets.
//!
//! The rules come from the code of both games (docs/porting-followup.md), and the readers here
//! share nothing with the converter but the text encoding of KovaaKs, the parser of the save
//! format of Aimbeast and the measured sizes of props. So a wrong reading, formula or constant of the converter
//! is a difference here. The report of the converter is not looked at, because a mistake does not get better by
//! being mentioned.

use std::collections::BTreeSet;

use contracts::NewScenario;
use contracts::trainer::FindFile;

mod aimbeast;
mod dashes;
mod flights;
mod growth;
mod habits;
mod keys;
pub mod known;
mod kovaaks;
mod leaps;
pub mod rules;
mod shapes;
mod space;
mod tests;
mod tries;
mod world;

use flights::Climber;
pub use habits::Habit;
use habits::Stage;
use rules::Finding;
use world::{Target, World};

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

/// Tells whether any bot of a scenario gets pushed away from the floor or the ceiling while it can rise
/// in the air by itself.
pub fn has_pushed(file: &[u8]) -> Result<bool, String> {
    Ok(!pushed(&kovaaks::read(file)?).is_empty())
}

/// Returns the bots that are pushed while they can rise in the air by themselves.
fn pushed(world: &World) -> Vec<(&Target, Stage)> {
    let bots = world.targets.iter().filter(|it| !it.is_helper);
    let bots = bots.filter(|it| it.climber.as_ref().is_some_and(Climber::rises));
    bots.filter_map(|it| Some((it, world.stage(it)?))).collect()
}

/// Plays all pushed bots of a scenario of KovaaKs, and what became of them in some conversions. Each
/// has its name and its habits, and those of every conversion.
pub fn play_pushed(
    file: &[u8],
    conversions: &[&NewScenario],
) -> Result<Vec<(String, Vec<Habit>)>, String> {
    let before = kovaaks::read(file)?;
    let after = conversions
        .iter()
        .map(|it| aimbeast::read(&it.content, &crate::common::find_in(it)));
    let after = after.collect::<Result<Vec<_>, _>>()?;
    let bots = pushed(&before).into_iter().map(|(target, stage)| {
        let alone = stage.without_pushes();
        let others = after.iter().map(|world| {
            let found = rules::find(world, target);
            let climber = found.first().and_then(|it| it.climber.as_ref());
            climber.map(|it| Habit::new(it, &alone))
        });
        let others = others.collect::<Option<Vec<_>>>();
        let others = others.ok_or_else(|| format!("{} is gone", target.name))?;
        let own = target.climber.iter().map(|it| Habit::new(it, &stage));
        Ok((target.name.clone(), own.chain(others).collect()))
    });
    bots.collect()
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
