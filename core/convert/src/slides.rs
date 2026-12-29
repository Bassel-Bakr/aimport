//! Finds out which bots push on through their distance in a game whose bots only push half of the time outside of it otherwise, and where they turn, so that they move most like in
//! their source (docs/porting-followup.md, C-038).
//!
//! No setting tells that, because it depends on how fast such a bot swings through its distance. So both games play the scenario, the new one with several ends. All runs have fixed
//! seeds, and nothing depends on the clock.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::CONVERT;
use crate::rebounds::{PARTS, Played, apart, mean, targets};
use contracts::scenario::Scenario;
use contracts::scenario::profiles::Bot;
use contracts::scene::Scene;
use contracts::trainer::{FileName, Trainer};
use contracts::{Effort, NewScenario, Options};
use geometry::maths::Maths;
use physics::heights::memory::Memory;
use support::parallel::in_parallel;

/// Where a kind of bot turns, as shares of its distance, if it pushes on.
type Ends = Option<[f64; 2]>;

/// Where each kind of bot turns in the scenarios that have been played so far.
static FOUND: Memory<Vec<Ends>> = Memory::new();

/// What runs tell about a kind of bot. The lists have their numbers in order, the lowest ones first.
#[derive(Debug, Clone, Default)]
struct Trace {
    /// How far its bots are from the eyes of the player at each moment.
    distances: Vec<f32>,
    /// How fast they go ahead or back.
    swings: Vec<f32>,
    /// How fast they go to a side, seen from the player.
    sides: Vec<f32>,
}

impl Trace {
    /// Adds the way of a bot from one place to the next, both from the eyes of the player.
    fn add(&mut self, [from, to]: [[f64; 3]; 2], rate: f64) {
        let distance = from[0].hypotenuse(from[1]);
        self.distances.push(distance.hypotenuse(from[2]) as f32);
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

    /// Returns how different other runs are from these ones of the source: the sum of how far their distances are off as a share of the mean one, which tells how much larger or
    /// smaller the bots look, and of how far their speeds are off as a share of the mean speed.
    fn gap(&self, other: &Self) -> f64 {
        if self.swings.is_empty() || other.swings.is_empty() {
            return f64::INFINITY;
        }
        let speed = mean(&self.swings) + mean(&self.sides);
        [
            (&self.distances, &other.distances, mean(&self.distances)),
            (&self.swings, &other.swings, speed),
            (&self.sides, &other.sides, speed),
        ]
        .map(|(own, other, unit)| apart(own, other) / unit.max(1.0))
        .iter()
        .sum()
    }
}

/// Tells whether a bot leaves a distance that it keeps in some runs, because nothing pushes it back otherwise.
fn leaves(bot: &Bot, runs: &Trace) -> bool {
    let ends = [runs.distances.first(), runs.distances.last()];
    let [Some(nearest), Some(farthest)] = ends.map(|end| end.copied().map(f64::from)) else {
        return false;
    };
    let patterns = bot.patterns.iter();
    let mut kept = patterns.filter_map(|pattern| pattern.value.distance);
    kept.any(|distance| nearest < distance.min || farthest > distance.max)
}

/// Tells whether a bot keeps a distance without times of its own ahead and back.
fn is_pushed(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    bot.character.movement.speed > 0.0
        && patterns.any(|pattern| pattern.distance.is_some() && pattern.forward.is_none())
}

/// Returns a scenario in which some kinds of bots push on.
fn with(scenario: &Scenario, choice: impl Fn(usize) -> Ends) -> Scenario {
    let mut new = scenario.clone();
    for (number, kind) in new.bots.value.kinds.iter_mut().enumerate() {
        if let Some(bot) = &mut kind.profile {
            let is_pushed = is_pushed(&bot.value);
            bot.value.character.movement.pushes_on = choice(number).filter(|_| is_pushed);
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
                    |it: &[f32; PARTS]| [0, 1, 2].map(|axis| f64::from(it[axis + 1]) - eyes[axis]);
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

/// The files that a scenario needs, by their names in small letters.
type Files = BTreeMap<String, Option<Vec<u8>>>;

/// Something that is played with several seeds.
struct Play<'a> {
    /// The game that plays it.
    game: &'a dyn Trainer,
    /// The content of its file.
    file: &'a [u8],
    /// Its name.
    name: &'a str,
    /// All other files that it needs.
    files: Files,
}

impl<'a> Play<'a> {
    /// Returns a new scenario for a game with its parts.
    fn new(game: &'a dyn Trainer, new: &'a NewScenario, name: &'a str) -> Self {
        let parts = new.parts.iter();
        let parts = parts.map(|part| (part.file_name().to_lowercase(), Some(part.content.clone())));
        Self {
            game,
            file: &new.content,
            name,
            files: parts.collect(),
        }
    }
}

/// Plays each of several scenarios once for each seed, all of them together.
fn play_all(all: &[Play], seeds: &[u64]) -> Option<Vec<Runs>> {
    let runs = (0..all.len()).flat_map(|number| seeds.iter().map(move |seed| (number, *seed)));
    let played = in_parallel(&runs.collect::<Vec<_>>(), |(number, seed)| {
        let Play {
            game,
            file,
            name,
            files,
        } = &all[*number];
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
        let scene = played.scene(*seed, CONVERT.slides.time);
        scene.as_ref().map(traces)
    });
    let played: Vec<_> = played.into_iter().collect::<Option<_>>()?;
    Some(played.chunks(seeds.len()).map(<[_]>::to_vec).collect())
}

/// Returns the files that a source needs besides its own one, and its first run, which asks for them.
fn asked(source: &Played) -> Option<(Scene, Files)> {
    let files = RefCell::new(Files::new());
    let find = |wanted: &FileName| {
        let content = (source.find_file)(wanted);
        let mut files = files.borrow_mut();
        files.insert(wanted.to_string().to_lowercase(), content.clone());
        content
    };
    let listening = Played {
        find_file: &find,
        ..*source
    };
    let first = listening.scene(0, CONVERT.slides.time)?;
    Some((first, files.into_inner()))
}

/// Returns what all runs tell together about a kind of bot.
fn joined(runs: &[Vec<Trace>], kind: usize) -> Trace {
    Trace::join(runs.iter().map(|run| &run[kind]))
}

/// Returns by how much the runs of a kind of bot differ only by chance: half of the most by which two halves of the same runs do, because two halves differ twice as much as all of them
/// together are off.
fn chance(kind: usize, all: &[&Runs]) -> f64 {
    let gaps = all.iter().map(|runs| {
        let (one, other) = runs.split_at(runs.len() / 2);
        joined(one, kind).gap(&joined(other, kind))
    });
    gaps.fold(0.0, f64::max) / 2.0
}

/// Tells for a kind of bot whether the runs in which it pushes on are closer to those of the source, by more than chance makes. Without such runs, it tells whether any could be.
fn is_closer(kind: usize, [source, plain]: [&Runs; 2], new: Option<&Runs>) -> bool {
    let own = joined(source, kind);
    let gap = |runs: &Runs| own.gap(&joined(runs, kind));
    let all: Vec<_> = [source, plain].into_iter().chain(new).collect();
    gap(plain) - new.map_or(0.0, gap) > chance(kind, &all)
}

/// Returns the scenario with the kinds of bots that push on for a game, if any does. The function writes a new scenario for that game, without a search for anything else, because these are only compared with each other. A game in which that changes no
/// file has nothing to choose. A browser has one thread, on which that would take too long.
pub(crate) fn settled(
    source: &Played,
    scenario: &Scenario,
    (game, options): (&dyn Trainer, Options),
    write: impl Fn(&Scenario) -> Option<NewScenario> + Sync,
) -> Option<Scenario> {
    let mut kinds = scenario
        .bots
        .value
        .kinds
        .iter()
        .filter_map(|kind| kind.profile.as_ref());
    let is_short = cfg!(target_family = "wasm") || options.effort == Effort::Quick;
    if is_short || !kinds.any(|bot| is_pushed(&bot.value)) {
        return None;
    }
    let key = format!("{} {} {options:?}", source.key(options.effort), game.name());
    let found = FOUND.get(key, || {
        chosen(source, scenario, game, write).unwrap_or_default()
    });
    let choice = |number: usize| found.get(number).copied().unwrap_or_default();
    let is_any = found.iter().any(Option::is_some);
    is_any.then(|| with(scenario, choice))
}

/// Lists all pairs of ends that are tried, with the nearer one first.
fn all_ends() -> Vec<Ends> {
    let shares = &CONVERT.slides.ends;
    let pairs = shares.iter().enumerate();
    let pairs =
        pairs.flat_map(|(place, near)| shares[place..].iter().map(|far| Some([*near, *far])));
    pairs.collect()
}

/// Plays the source and new scenarios, and returns where each kind of bot turns if it pushes on. If that changes no file, the bots cannot do so. No ends are tried either if they never
/// leave their distance, or already are as close as chance lets anything be while they rest.
fn chosen(
    source: &Played,
    scenario: &Scenario,
    game: &dyn Trainer,
    write: impl Fn(&Scenario) -> Option<NewScenario> + Sync,
) -> Option<Vec<Ends>> {
    let all = all_ends();
    let new = |ends: &Ends| write(&with(scenario, |_| *ends));
    let rests = new(&None)?;
    if rests == new(all.first()?)? {
        return None;
    }
    let (first, files) = asked(source)?;
    let (kinds, name) = (targets(&first), &scenario.name.value);
    let play = |new| Play::new(game, new, name);
    let own = Play {
        game: source.game,
        file: source.file,
        name: source.name,
        files,
    };
    let ways = first.tracks.len().max(1) as u64;
    let seeds = 0..CONVERT.slides.ways.div_ceil(ways).max(2);
    let seeds: Vec<_> = seeds.collect();
    let known = |plays: &[Play]| {
        let runs = play_all(plays, &seeds)?;
        let is_known = |run: &Vec<Trace>| run.len() == kinds.len();
        runs.iter().flatten().all(is_known).then_some(runs)
    };
    let [own, rests] = &known(&[own, play(&rests)])?[..] else {
        return None;
    };
    let left = kinds.iter().enumerate().filter(|(number, kind)| {
        let bot = scenario.bots.value.kinds.get(**kind);
        let bot = bot.and_then(|kind| kind.profile.as_ref());
        bot.is_some_and(|bot| leaves(&bot.value, &joined(own, *number)))
            && is_closer(*number, [own, rests], None)
    });
    let left: Vec<_> = left.collect();
    if left.is_empty() {
        return None;
    }
    let new: Vec<_> = in_parallel(&all, new).into_iter().collect::<Option<_>>()?;
    let runs = known(&new.iter().map(play).collect::<Vec<_>>())?;
    let mut found = vec![None; scenario.bots.value.kinds.len()];
    for (number, kind) in left {
        let wanted = joined(own, number);
        let gap = |runs: &Runs| wanted.gap(&joined(runs, number));
        let ways = all.iter().zip(&runs);
        let best = ways.min_by(|(_, one), (_, other)| gap(one).total_cmp(&gap(other)));
        let (ends, best) = best?;
        let is_closer = is_closer(number, [own, rests], Some(best));
        *found.get_mut(*kind)? = ends.filter(|_| is_closer);
    }
    Some(found)
}

#[cfg(test)]
mod tests;
