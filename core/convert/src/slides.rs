//! Finds out which bots push on through their distance in a game whose bots only push half of the time outside of it otherwise, so that they move most like in their source
//! (docs/porting-followup.md, C-038).
//!
//! No setting tells that, because it depends on how fast such a bot swings through its distance. So both games play the scenario, the new one in both ways. All runs have fixed
//! seeds, and nothing depends on the clock.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::CONVERT;
use crate::rebounds::{PARTS, Played, apart, mean, spread, targets};
use contracts::scenario::Scenario;
use contracts::scenario::profiles::Bot;
use contracts::scene::Scene;
use contracts::trainer::{FileName, Trainer};
use contracts::{Effort, NewScenario, Options};
use geometry::maths::Maths;
use physics::heights::memory::Memory;
use support::parallel::in_parallel;

/// Which kinds of bots push on in the scenarios that have been played so far.
static FOUND: Memory<Vec<bool>> = Memory::new();

/// What runs tell about a kind of bot. The lists have their numbers in order, the lowest ones first.
#[derive(Debug, Clone, Default)]
struct Trace {
    /// How far its bots are from the player at each moment, seen from above.
    distances: Vec<f32>,
    /// How fast they go ahead or back.
    swings: Vec<f32>,
    /// How fast they go to a side, seen from the player.
    sides: Vec<f32>,
}

impl Trace {
    /// Adds the way of a bot from one place to the next, both from the eyes of the player and seen from above.
    fn add(&mut self, [from, to]: [[f64; 2]; 2], rate: f64) {
        let distance = from[0].hypotenuse(from[1]);
        self.distances.push(distance as f32);
        if distance > 0.0 {
            let way = [0, 1].map(|axis| (to[axis] - from[axis]) * rate);
            let ahead = (way[0] * from[0] + way[1] * from[1]) / distance;
            let side = (way[1] * from[0] - way[0] * from[1]) / distance;
            self.swings.push(ahead.abs() as f32);
            self.sides.push(side.abs() as f32);
        }
    }

    /// Joins several of them.
    fn join<'a>(all: impl Iterator<Item = &'a Self>) -> Self {
        let mut joined = Self::default();
        for one in all {
            joined.distances.extend(&one.distances);
            joined.swings.extend(&one.swings);
            joined.sides.extend(&one.sides);
        }
        for list in [&mut joined.distances, &mut joined.swings, &mut joined.sides] {
            list.sort_by(f32::total_cmp);
        }
        joined
    }

    /// Returns how different other runs are from these ones of the source: the sum of how far their distances and speeds are off, each as a share of how much the distances
    /// differ here, or of the mean speed.
    fn gap(&self, other: &Self) -> f64 {
        if self.swings.is_empty() || other.swings.is_empty() {
            return f64::INFINITY;
        }
        let speed = mean(&self.swings) + mean(&self.sides);
        [
            (&self.distances, &other.distances, spread(&self.distances)),
            (&self.swings, &other.swings, speed),
            (&self.sides, &other.sides, speed),
        ]
        .map(|(own, other, unit)| apart(own, other) / unit.max(1.0))
        .iter()
        .sum()
    }
}

/// Tells whether a bot keeps a distance without times of its own ahead and back.
fn is_pushed(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    bot.character.movement.speed > 0.0
        && patterns.any(|pattern| pattern.distance.is_some() && pattern.forward.is_none())
}

/// Returns a scenario in which some kinds of bots push on.
fn with(scenario: &Scenario, choice: impl Fn(usize) -> bool) -> Scenario {
    let mut new = scenario.clone();
    for (number, kind) in new.bots.value.kinds.iter_mut().enumerate() {
        if let Some(bot) = &mut kind.profile {
            bot.value.character.movement.pushes_on = is_pushed(&bot.value) && choice(number);
        }
    }
    new
}

/// Returns what a run tells about each kind of bot that is no helper.
fn traces(scene: &Scene) -> Vec<Trace> {
    let mut all = vec![Trace::default(); scene.bots.len()];
    let eyes = scene.eyes.map(f64::from);
    for track in &scene.tracks {
        let moments = track.as_chunks::<PARTS>().0;
        for [one, next] in moments.array_windows() {
            let kind = usize::try_from(one[0] as i64).ok();
            let kind = kind.filter(|_| one[0].total_cmp(&next[0]).is_eq());
            if let Some(trace) = kind.and_then(|kind| all.get_mut(kind)) {
                let place =
                    |it: &[f32; PARTS]| [0, 1].map(|axis| f64::from(it[axis + 1]) - eyes[axis]);
                trace.add([place(one), place(next)], scene.rate);
            }
        }
    }
    targets(scene)
        .into_iter()
        .map(|kind| std::mem::take(&mut all[kind]))
        .collect()
}

/// What each of several runs tells about each kind of bot.
type Runs = Vec<Vec<Trace>>;

/// Files that a game has asked for, by their names.
type Files = BTreeMap<String, Option<Vec<u8>>>;

/// Returns the parts of a new scenario by their names in small letters.
fn parts(new: &NewScenario) -> Files {
    let parts = new.parts.iter();
    parts
        .map(|part| (part.file_name().to_lowercase(), Some(part.content.clone())))
        .collect()
}

/// Plays the source and two new scenarios for another game, each once for each seed. Returns what these runs tell about the kinds of bots that are no helpers, and the numbers of these
/// kinds in the source. The first run finds all files that the source needs, and then all others can run together.
fn play(
    source: &Played,
    (game, new): (&dyn Trainer, [NewScenario; 2]),
    seeds: &[u64],
) -> Option<([Runs; 3], Vec<usize>)> {
    let files = RefCell::new(Files::new());
    let find = |wanted: &FileName| {
        let content = (source.find_file)(wanted);
        let mut files = files.borrow_mut();
        files.insert(wanted.to_string().to_lowercase(), content.clone());
        content
    };
    let time = CONVERT.slides.time;
    let listening = Played {
        find_file: &find,
        ..*source
    };
    let first = listening.scene(*seeds.first()?, time)?;
    let (own, name) = (source.game, source.name);
    let [plain, other] = &new;
    let all = [
        (own, source.file, files.into_inner()),
        (game, plain.content.as_slice(), parts(plain)),
        (game, other.content.as_slice(), parts(other)),
    ];
    let runs = (0..all.len()).flat_map(|number| seeds.iter().map(move |seed| (number, *seed)));
    let runs: Vec<_> = runs.skip(1).collect();
    let played = in_parallel(&runs, |(number, seed)| {
        let (game, file, files) = &all[*number];
        let find = |wanted: &FileName| {
            files
                .get(&wanted.to_string().to_lowercase())
                .cloned()
                .flatten()
        };
        let played = Played {
            game: *game,
            file,
            name,
            find_file: &find,
        };
        played.scene(*seed, time).as_ref().map(traces)
    });
    let mut played = [Some(traces(&first))].into_iter().chain(played);
    let mut next = || {
        played
            .by_ref()
            .take(seeds.len())
            .collect::<Option<Vec<_>>>()
    };
    Some(([next()?, next()?, next()?], targets(&first)))
}

/// Tells for a kind of bot whether the runs in which it pushes on are closer to those of the source, by more than chance makes. That is half of the most by which two halves
/// of the same runs differ, because two halves differ twice as much as all of them together are off.
fn is_closer(kind: usize, [source, plain, new]: [&[Vec<Trace>]; 3]) -> bool {
    let all = |runs: &[Vec<Trace>]| Trace::join(runs.iter().map(|run| &run[kind]));
    let own = all(source);
    let chance = [source, plain, new].map(|runs| {
        let (one, other) = runs.split_at(runs.len() / 2);
        all(one).gap(&all(other))
    });
    let chance = chance.into_iter().fold(0.0, f64::max) / 2.0;
    own.gap(&all(plain)) - own.gap(&all(new)) > chance
}

/// Returns the scenario with the kinds of bots that push on for a game, if any does. The function writes a new scenario for that game with these options. A game in which that changes no
/// file has nothing to choose.
pub(crate) fn settled(
    source: &Played,
    scenario: &Scenario,
    (game, options): (&dyn Trainer, Options),
    write: impl Fn(&Scenario) -> Option<NewScenario>,
) -> Option<Scenario> {
    let mut kinds = scenario
        .bots
        .value
        .kinds
        .iter()
        .filter_map(|kind| kind.profile.as_ref());
    if options.effort == Effort::Quick || !kinds.any(|bot| is_pushed(&bot.value)) {
        return None;
    }
    let key = format!("{} {} {options:?}", source.key(options.effort), game.name());
    let found = FOUND.get(key, || {
        chosen(source, scenario, game, write).unwrap_or_default()
    });
    let choice = |number: usize| found.get(number).copied().unwrap_or_default();
    found.contains(&true).then(|| with(scenario, choice))
}

/// Plays the source and both new scenarios, and tells for each kind of bot whether it pushes on.
fn chosen(
    source: &Played,
    scenario: &Scenario,
    game: &dyn Trainer,
    write: impl Fn(&Scenario) -> Option<NewScenario>,
) -> Option<Vec<bool>> {
    let [plain, new] = [false, true].map(|choice| write(&with(scenario, |_| choice)));
    let (plain, new) = (plain?, new?);
    if plain == new {
        return None;
    }
    let numbers = &CONVERT.slides;
    let seeds: Vec<_> = (0..numbers.runs).collect();
    let (runs, places) = play(source, (game, [plain, new]), &seeds)?;
    let is_known = |runs: &Runs| runs.iter().all(|run| run.len() == places.len());
    if !runs.iter().all(is_known) {
        return None;
    }
    let mut all = vec![false; scenario.bots.value.kinds.len()];
    for (number, place) in places.iter().enumerate() {
        *all.get_mut(*place)? = is_closer(number, runs.each_ref().map(Vec::as_slice));
    }
    Some(all)
}

#[cfg(test)]
mod tests;
