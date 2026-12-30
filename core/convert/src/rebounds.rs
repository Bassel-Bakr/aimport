//! Finds out how strong bots have to jump and fall in a game whose walls only stop them, so that they move like in a source whose walls throw them back
//! (docs/porting-followup.md, C-042).
//!
//! No formula knows how high a bot gets between walls that are not upright. So both games play the scenario. First comes the source, which tells whether its walls
//! throw bots up at all. Then the new one is played with some choices, and with others around the best of these. The one that moves most like the source wins, but
//! only if it is closer than a bot without all that by more than chance makes. All of them have the same seeds, and nothing depends on the clock.

use std::array::from_fn;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range as Numbers;
use std::slice;
use std::sync::Arc;

use crate::CONVERT;
use crate::numbers::Round;
use contracts::scenario::profiles::{Level, Rebound, Trial};
use contracts::scenario::{BotKind, Scenario};
use contracts::scene::{Scene, Show, Wish};
use contracts::trainer::{FileName, FindFile, Trainer};
use contracts::{Effort, NewScenario, Options};
use geometry::maths::Maths;
use physics::heights::memory::Memory;
use physics::obstacles::Obstacles;
use simulation::session::finish;
use support::parallel::in_parallel;

/// Count of numbers for each moment of a bot in [`Scene::tracks`].
pub(crate) const PARTS: usize = 6;

/// What the sources did that have been played so far.
static SEEN: Memory<Option<Arc<Bounces>>> = Memory::new();

/// What has been found for their new scenarios.
static FOUND: Memory<Vec<Option<Rebound>>> = Memory::new();

/// What a run tells about a kind of bot. The lists have their numbers in order, the lowest ones first.
#[derive(Debug, Clone, Default)]
struct Trace {
    /// How high its bots are above the eyes of the player at each moment.
    heights: Vec<f32>,
    /// How fast they go up.
    climbs: Vec<f32>,
    /// How fast they go to a side, seen from the player.
    sides: Vec<f32>,
    /// For how many seconds they were there.
    time: f64,
    /// Number of their turns between left and right.
    turns: f64,
    /// Number of those that come right after another one.
    quick: f64,
    /// Number of their jumps off the ground.
    jumps: f64,
    /// Whether something throws them up in the air.
    is_thrown: bool,
}

/// What a bot has done during its life.
#[derive(Debug)]
struct Life {
    /// Its last places from the eyes of the player, the oldest one first.
    places: Vec<[f32; 3]>,
    /// Its last way: to the right above 0, and to the left below.
    way: f32,
    /// How long it lives.
    time: f64,
    /// When it has turned around last.
    turn: f64,
}

/// A scenario file that can be played.
#[derive(Clone, Copy)]
pub struct Played<'a> {
    /// The game.
    pub game: &'a dyn Trainer,
    /// The content of the file.
    pub file: &'a [u8],
    /// Its name.
    pub name: &'a str,
    /// Finds the other files that it needs.
    pub find_file: FindFile<'a>,
}

/// How the bots of a source move between its walls.
#[derive(Debug)]
pub(crate) struct Bounces {
    /// Everything that it depends on, as text.
    key: String,
    /// Two halves of its runs, each with what they tell about each kind of bot that is no helper.
    halves: [Vec<Trace>; 2],
    /// Both together.
    all: Vec<Trace>,
    /// Whether walls throw a kind up or down.
    thrown: Vec<bool>,
    /// The place of each of these kinds in the scenario.
    places: Vec<usize>,
    /// How many times as many runs as usual the search has.
    times: u64,
}

impl Life {
    /// Begins one at a place.
    fn new(place: [f32; 3]) -> Self {
        Self {
            places: vec![place],
            way: 0.0,
            time: 0.0,
            turn: f64::NEG_INFINITY,
        }
    }

    /// Tells whether a bot can have come from its last place to another one.
    fn reaches(&self, place: [f32; 3]) -> bool {
        let last = self.places.last();
        last.is_some_and(|last| {
            length(from_fn(|axis| place[axis] - last[axis])) < CONVERT.rebounds.farthest
        })
    }

    /// Goes on to a place after a time, and adds what that tells.
    fn go_on(&mut self, place: [f32; 3], beat: f64, trace: &mut Trace) {
        let numbers = &CONVERT.rebounds;
        let last = self.places[self.places.len() - 1];
        let [x, y, height] = place;
        let turn = f64::from(y).arctangent_over(x.into())
            - f64::from(last[1]).arctangent_over(last[0].into());
        let turn = turn - (turn / TAU).round() * TAU;
        let side = (turn * f64::from(x).hypotenuse(y.into()) / beat) as f32;
        self.time += beat;
        trace.time += beat;
        trace
            .climbs
            .push(((f64::from(height) - f64::from(last[2])) / beat) as f32);
        trace.sides.push(side.abs());
        if side.abs() > numbers.slowest {
            if self.way * side < 0.0 {
                trace.turns += 1.0;
                let is_quick = self.turn > numbers.quick && self.time - self.turn < numbers.quick;
                trace.quick += f64::from(u8::from(is_quick));
                self.turn = self.time;
            }
            self.way = side;
        }
        self.places.push(place);
        if let [.., one, two, three, four, five] = self.places[..] {
            trace.is_thrown |= is_thrown([one, two, three, four, five], beat);
        }
        if let [.., first, second, third, fourth] = self.places[..] {
            let [before, after] = [[first, second], [third, fourth]]
                .map(|[from, to]| f64::from(to[2] - from[2]) / beat);
            let least = f64::from(numbers.landing);
            trace.jumps += f64::from(u8::from(before < -least && after > least));
        }
    }
}

/// Tells whether something throws a bot up at the third of five places one after the other: it turns back to where it came from there, seen from above, and goes up faster
/// than before. Gravity only makes it slower. On the ground, it could have jumped.
fn is_thrown(places: [[f32; 3]; 5], beat: f64) -> bool {
    let [before, after] = [0, 3].map(|first| {
        from_fn::<_, 3, _>(|axis| f64::from(places[first + 1][axis] - places[first][axis]) / beat)
    });
    let turns = before[0] * after[0] + before[1] * after[1] < 0.0;
    turns && before[2] > 0.0 && after[2] - before[2] > CONVERT.rebounds.gain
}

/// Returns the length of a way.
fn length(way: [f32; 3]) -> f32 {
    way[0].hypotenuse(way[1]).hypotenuse(way[2])
}

impl Trace {
    /// Returns its lists.
    fn lists(&self) -> [&Vec<f32>; 3] {
        [&self.heights, &self.climbs, &self.sides]
    }

    /// Puts all lists in their order.
    fn sort(&mut self) {
        for list in [&mut self.heights, &mut self.climbs, &mut self.sides] {
            list.sort_by(f32::total_cmp);
        }
    }

    /// Adds what another run tells.
    fn join(&mut self, other: &Self) {
        let own = [&mut self.heights, &mut self.climbs, &mut self.sides];
        own.into_iter()
            .zip(other.lists())
            .for_each(|(own, other)| own.extend(other));
        self.time += other.time;
        self.turns += other.turns;
        self.quick += other.quick;
        self.jumps += other.jumps;
        self.is_thrown |= other.is_thrown;
    }

    /// Returns how different another run is from this one of the source: the sum of how far its heights, its speeds up and those to the side are off, each as a share of how
    /// much these differ here, how many turns and quick turns it has more or less, as a share of the turns here, and how much longer or shorter the bots stay in the air from one jump to the next.
    fn gap(&self, other: &Self) -> f64 {
        if self.heights.is_empty() || other.heights.is_empty() {
            return f64::INFINITY;
        }
        let [heights, climbs, _] = self.lists().map(|own| spread(own));
        let units = [heights, climbs, mean(&self.sides)];
        let lists = self.lists().into_iter().zip(other.lists()).zip(units);
        let lists = lists.map(|((own, other), unit)| apart(own, other) / unit.max(1.0));
        let [turns, quick] = [(self.turns, other.turns), (self.quick, other.quick)]
            .map(|(own, other_count)| (other_count / other.time - own / self.time).abs());
        let flights = [self, other].map(|run| run.time / run.jumps.max(1.0));
        let flights = (flights[1] - flights[0]).abs() / flights[0];
        lists.sum::<f64>() + (turns + quick) * self.time / self.turns.max(1.0) + flights
    }

    /// Returns its quick turns per second.
    fn haste(&self) -> f64 {
        self.quick / self.time
    }
}

/// Returns what two halves of the same runs tell together.
fn together(halves: [&Trace; 2]) -> Trace {
    let mut all = halves[0].clone();
    all.join(halves[1]);
    all.sort();
    all
}

/// Returns how far two sorted lists are apart on average, from their lowest to their highest numbers.
pub(crate) fn apart(one: &[f32], other: &[f32]) -> f64 {
    let parts = CONVERT.rebounds.parts;
    let shares = (0..parts).map(|part| (part as f64 + 0.5) / parts as f64);
    shares
        .map(|share| f64::from((at(one, share) - at(other, share)).abs()))
        .sum::<f64>()
        / parts as f64
}

/// Returns the mean of some numbers.
pub(crate) fn mean(all: &[f32]) -> f64 {
    all.iter().map(|number| f64::from(*number)).sum::<f64>() / all.len() as f64
}

/// Returns how far the numbers of a list are from their mean on average.
fn spread(all: &[f32]) -> f64 {
    let mean = mean(all);
    all.iter()
        .map(|number| (f64::from(*number) - mean).abs())
        .sum::<f64>()
        / all.len() as f64
}

/// Returns the value of a sorted list before which such a share of it is.
fn at(sorted: &[f32], share: f64) -> f32 {
    let last = sorted.len() - 1;
    sorted[((share * last as f64).round() as usize).min(last)]
}

/// Returns what a run tells about each kind of bot that is no helper.
fn traces(scene: &Scene) -> Vec<Trace> {
    let mut all = vec![Trace::default(); scene.bots.len()];
    for track in &scene.tracks {
        let mut life: Option<(f32, Life)> = None;
        for &[kind, x, y, z, ..] in track.as_chunks::<PARTS>().0 {
            let place = from_fn(|axis| [x, y, z][axis] - scene.eyes[axis]);
            let old = life
                .take()
                .filter(|(last, life)| *last == kind && life.reaches(place));
            if kind < 0.0 {
                continue;
            }
            let trace = &mut all[kind as usize];
            trace.heights.push(place[2]);
            life = Some(match old {
                Some((_, mut life)) => {
                    life.go_on(place, 1.0 / scene.rate, trace);
                    (kind, life)
                }
                None => (kind, Life::new(place)),
            });
        }
    }
    all.iter_mut().for_each(Trace::sort);
    let kinds = all.into_iter().zip(&scene.bots);
    kinds
        .filter(|(_, bot)| !bot.is_helper)
        .map(|(trace, _)| trace)
        .collect()
}

/// Returns the numbers of the kinds of bots in a scene that are no helpers.
pub(crate) fn targets(scene: &Scene) -> Vec<usize> {
    let bots = scene.bots.iter().enumerate();
    bots.filter(|(_, bot)| !bot.is_helper)
        .map(|(number, _)| number)
        .collect()
}

/// Returns a scenario whose bots all make up for walls that do not throw them back, if these do that in the source.
fn with_all(scenario: &Scenario) -> Scenario {
    let mut new = scenario.clone();
    let kinds = new.bots.value.kinds.iter_mut();
    for kind in kinds.filter(|kind| bounces(kind)) {
        if let Some(bot) = &mut kind.profile {
            bot.value.character.movement.rebound = landings().first().copied();
        }
    }
    new
}

/// Tells whether something in a map leans upward, because nothing else throws a bot up. A map that nobody knows may have that.
fn leans(scenario: &Scenario) -> bool {
    let map = scenario.geometry.as_ref();
    map.is_none_or(|map| Obstacles::of(&map.value).has_slope(CONVERT.rebounds.leaning))
}

/// Tells whether walls throw a kind of bot back in the air.
fn bounces(kind: &BotKind) -> bool {
    kind.profile
        .as_ref()
        .is_some_and(|bot| bot.value.character.movement.bounces)
}

impl Played<'_> {
    /// Plays it for some seconds with a player who does nothing.
    pub fn scene(&self, seed: u64, time: f64) -> Option<Scene> {
        self.scene_with(seed, time, None)
    }

    /// Does the same with so many frames in each picture, or as many as usual.
    pub fn scene_with(&self, seed: u64, time: f64, frames: Option<u32>) -> Option<Scene> {
        let wish = Wish {
            time,
            life: None,
            seed,
            frames,
            is_plain: true,
            is_uneven: false,
        };
        finish(
            self.game
                .play(self.file, self.name, self.find_file, Show::Watch(wish)),
        )?
        .ok()
    }

    /// Returns what all this depends on, as text.
    pub fn key(&self, effort: Effort) -> String {
        let mut hasher = DefaultHasher::new();
        self.file.hash(&mut hasher);
        format!(
            "{} {} {effort:?} {:x}",
            self.game.name(),
            self.name,
            hasher.finish()
        )
    }
}

/// Returns the choice with which the search begins, and the same one with a turn back at each landing.
fn landings() -> Vec<Rebound> {
    let [jump, fall] = CONVERT.rebounds.start;
    let trial = None;
    [false, true]
        .map(|returns| Rebound {
            jump,
            fall,
            returns,
            trial,
        })
        .into()
}

/// Returns each jump with each fall that is tried first, with the same turns at a landing as a choice.
fn all_strengths(best: Rebound) -> Vec<Rebound> {
    let numbers = &CONVERT.rebounds;
    let falls = |jump: &f64| {
        numbers
            .falls
            .iter()
            .map(|fall| (*jump, *fall))
            .collect::<Vec<_>>()
    };
    let all = numbers.jumps.iter().flat_map(falls);
    all.map(|(jump, fall)| Rebound { jump, fall, ..best })
        .collect()
}

/// Returns what several runs tell together about each kind of bot.
fn join(runs: &[Vec<Trace>]) -> Vec<Trace> {
    let mut all = vec![Trace::default(); runs.first().map_or(0, Vec::len)];
    for run in runs {
        all.iter_mut()
            .zip(run)
            .for_each(|(trace, other)| trace.join(other));
    }
    all.iter_mut().for_each(Trace::sort);
    all
}

/// Plays a new scenario, and returns what that tells about each kind of bot.
fn replay(game: &dyn Trainer, new: &NewScenario, name: &str, seed: u64) -> Option<Vec<Trace>> {
    let find = |wanted: &FileName| {
        let mut parts = new.parts.iter();
        let part = parts.find(|part| part.file_name().eq_ignore_ascii_case(&wanted.to_string()));
        part.map(|part| part.content.clone())
    };
    let played = Played {
        game,
        file: &new.content,
        name,
        find_file: &find,
    };
    let scene = played.scene(seed, CONVERT.rebounds.time);
    scene.as_ref().map(traces)
}

/// Writes and plays new scenarios.
struct Player<'a, W> {
    /// The scenario of the source.
    scenario: &'a Scenario,
    /// The game that plays them.
    game: &'a dyn Trainer,
    /// Writes one.
    write: W,
}

impl Bounces {
    /// Plays a source that has been read, if it has bots that walls throw back, there is time for it, and a new scenario could make up for that at all, which writing one tells. A browser has one thread, on which that would take minutes.
    pub fn of<T: PartialEq>(
        source: Played,
        scenario: &Scenario,
        effort: Effort,
        write: impl Fn(&Scenario) -> Option<T>,
    ) -> Option<Arc<Self>> {
        let times = match effort {
            _ if cfg!(target_family = "wasm") => return None,
            Effort::Quick => return None,
            Effort::Usual => 1,
            Effort::Thorough => CONVERT.rebounds.thorough,
        };
        let kinds = &scenario.bots.value.kinds;
        if !kinds.iter().any(bounces) || !leans(scenario) {
            return None;
        }
        if write(scenario)? == write(&with_all(scenario))? {
            return None;
        }
        let key = source.key(effort);
        SEEN.get(key.clone(), || {
            Self::watch(source, kinds, (times, key)).map(Arc::new)
        })
    }

    /// Plays such a source. The first run finds all files that it needs, and then the others can run together.
    fn watch(source: Played, kinds: &[BotKind], (times, key): (u64, String)) -> Option<Self> {
        let files = RefCell::new(BTreeMap::new());
        let find = |wanted: &FileName| {
            let content = (source.find_file)(wanted);
            files
                .borrow_mut()
                .insert(wanted.to_string(), content.clone());
            content
        };
        let first = Played {
            find_file: &find,
            ..source
        }
        .scene(0, CONVERT.rebounds.time)?;
        let files = files.into_inner();
        let (places, count) = (targets(&first), first.bots.len());
        let known = traces(&first);
        let is_thrown = |(trace, place): (&Trace, &usize)| {
            trace.is_thrown && kinds.get(*place).is_some_and(bounces)
        };
        if count != kinds.len() || !known.iter().zip(&places).any(is_thrown) {
            return None;
        }
        let (game, file, name) = (source.game, source.file, source.name);
        let seeds: Vec<_> = (1..CONVERT.rebounds.source_runs * times).collect();
        let others = in_parallel(&seeds, |seed| {
            let find = |wanted: &FileName| files.get(&wanted.to_string()).cloned().flatten();
            let played = Played {
                game,
                file,
                name,
                find_file: &find,
            };
            Some(traces(&played.scene(*seed, CONVERT.rebounds.time)?))
        });
        let mut runs = vec![known];
        runs.extend(others.into_iter().collect::<Option<Vec<_>>>()?);
        let (one, other) = runs.split_at(runs.len() / 2);
        let all = join(&runs);
        Some(Self {
            key,
            halves: [join(one), join(other)],
            thrown: all.iter().zip(&places).map(is_thrown).collect(),
            all,
            places,
            times,
        })
    }

    /// Returns the scenario with what throws its bots up and down like in the source, if something brings them closer to that. The function writes a new
    /// scenario for a game with these options, which is then played.
    pub fn settle(
        &self,
        scenario: &Scenario,
        (game, options): (&dyn Trainer, Options),
        write: impl Fn(&Scenario) -> Option<NewScenario> + Sync,
    ) -> Option<Scenario> {
        let key = format!("{} {} {options:?}", self.key, game.name());
        let player = Player {
            scenario,
            game,
            write,
        };
        let found = FOUND.get(key, || self.search(&player).unwrap_or_default());
        found
            .iter()
            .any(Option::is_some)
            .then(|| self.with(scenario, &found))
    }

    /// Returns a scenario with something that throws each kind of bot up and down that walls throw up in the source.
    fn with(&self, scenario: &Scenario, choices: &[Option<Rebound>]) -> Scenario {
        let mut new = scenario.clone();
        for ((place, choice), is_thrown) in self.places.iter().zip(choices).zip(&self.thrown) {
            if let Some(bot) = &mut new.bots.value.kinds[*place].profile {
                bot.value.character.movement.rebound = choice.filter(|_| *is_thrown);
            }
        }
        new
    }

    /// Tries for each kind whether it turns back at a landing, and then how strong it jumps and falls. The last one is compared in other runs with none at all. If the first
    /// choice changes no file, no bot can have one, and the writer reports why. If none at all is closer than both ways to land for every kind, the search ends there.
    fn search(
        &self,
        player: &Player<impl Fn(&Scenario) -> Option<NewScenario> + Sync>,
    ) -> Option<Vec<Option<Rebound>>> {
        let numbers = &CONVERT.rebounds;
        let first = vec![landings().first().copied(); self.all.len()];
        let none = vec![None; first.len()];
        let write =
            |choice: &[Option<Rebound>]| (player.write)(&self.with(player.scenario, choice));
        if write(&none)? == write(&first)? {
            return Some(first);
        }
        let mut seed = numbers.tried_seed;
        let all = vec![landings(); first.len()];
        let plain = self.play(
            player,
            slice::from_ref(&none),
            seed..seed + numbers.landing_runs * self.times,
        )?;
        let landing = [Round {
            choices: landings().len(),
            runs: numbers.landing_runs,
        }];
        let best = self.best(player, all, &landing, &mut seed)?;
        let mut kinds = self.all.iter().zip(&plain[0]).zip(&best).zip(&self.thrown);
        if !kinds.any(|(((own, plain), (_, new)), is_thrown)| {
            *is_thrown && own.gap(new) < own.gap(plain)
        }) {
            return Some(none);
        }
        let all = best
            .into_iter()
            .map(|(choice, _)| all_strengths(choice))
            .collect();
        let best = self.best(player, all, &numbers.rounds, &mut seed)?;
        let best: Vec<_> = best.into_iter().map(|(choice, _)| Some(choice)).collect();
        let last = [none, best.clone()];
        let runs = numbers.last_runs * self.times;
        let halves =
            [0, runs].map(|first| numbers.last_seed + first..numbers.last_seed + first + runs);
        let [one, other] = halves.map(|seeds| self.play(player, &last, seeds));
        let halves = [one?, other?];
        let found = best.into_iter().enumerate().map(|(kind, best)| {
            let both = [0, 1].map(|choice| halves.each_ref().map(|half| &half[choice][kind]));
            let best = best.filter(|_| self.is_closer(kind, both))?;
            let trial = Some(self.trial(kind, both.map(together)));
            Some(Rebound { trial, ..best })
        });
        Some(found.collect())
    }

    /// Returns the best of some choices for each kind of bot, which all have as many, and what its runs tell. Each round goes on with the best ones of the last, and all runs of a choice count together.
    fn best(
        &self,
        player: &Player<impl Fn(&Scenario) -> Option<NewScenario> + Sync>,
        all: Vec<Vec<Rebound>>,
        rounds: &[Round],
        seed: &mut u64,
    ) -> Option<Vec<(Rebound, Trace)>> {
        let fresh = |all: Vec<Rebound>| {
            all.into_iter()
                .map(|choice| (choice, Trace::default()))
                .collect()
        };
        let mut left: Vec<Vec<(Rebound, Trace)>> = all.into_iter().map(fresh).collect();
        for Round { choices, runs } in rounds {
            let ranked = |rank: usize| {
                left.iter()
                    .map(|all| all.get(rank).map(|(choice, _)| *choice))
                    .collect()
            };
            let count = (*choices).min(left.first()?.len());
            let ranked: Vec<Vec<_>> = (0..count).map(ranked).collect();
            let runs = runs * self.times;
            let played = self.play(player, &ranked, *seed..*seed + runs)?;
            *seed += runs;
            for ((kind, own), left) in self.all.iter().enumerate().zip(&mut left) {
                left.truncate(count);
                for ((_, trace), run) in left.iter_mut().zip(&played) {
                    trace.join(&run[kind]);
                    trace.sort();
                }
                left.sort_by(|(_, one), (_, other)| own.gap(one).total_cmp(&own.gap(other)));
            }
        }
        left.into_iter().map(|all| all.into_iter().next()).collect()
    }

    /// Tells whether a kind of bot that walls throw up moves more like in the source with a choice than with none, and by more than chance makes. That is half of the most by
    /// which two halves of the same runs differ, in the source or in one of both, because two halves differ twice as much as all of them together are off. It must not turn around twice in a row more often than in both of them. Both have two halves, and the
    /// one with none comes first.
    fn is_closer(&self, kind: usize, both: [[&Trace; 2]; 2]) -> bool {
        let own = &self.all[kind];
        let [none, new] = both.map(|halves| {
            let all = together(halves);
            (own.gap(&all), halves[0].gap(halves[1]), all.haste())
        });
        let [one, other] = &self.halves;
        let chance = one[kind].gap(&other[kind]).max(none.1).max(new.1) / 2.0;
        self.thrown[kind] && none.0 - new.0 > chance && new.2 <= none.2.max(own.haste())
    }

    /// Returns what the last runs showed about a kind of bot, first without a choice and then with it.
    fn trial(&self, kind: usize, runs: [Trace; 2]) -> Trial {
        let (numbers, source) = (&CONVERT.rebounds, &self.all[kind]);
        let level = |share| Level {
            share,
            source: at(&source.heights, share).into(),
            new: runs.each_ref().map(|run| at(&run.heights, share).into()),
        };
        Trial {
            runs: 2 * numbers.last_runs * self.times,
            time: numbers.time,
            heights: numbers.told.map(level),
            gaps: runs
                .each_ref()
                .map(|run| apart(&source.heights, &run.heights)),
        }
    }

    /// Plays new scenarios, of which each has one choice for each kind of bot, and returns what that tells about each kind.
    fn play(
        &self,
        player: &Player<impl Fn(&Scenario) -> Option<NewScenario> + Sync>,
        choices: &[Vec<Option<Rebound>>],
        seeds: Numbers<u64>,
    ) -> Option<Vec<Vec<Trace>>> {
        let new = in_parallel(choices, |choice| {
            (player.write)(&self.with(player.scenario, choice))
        });
        let new: Vec<_> = new.into_iter().collect::<Option<_>>()?;
        let runs: Vec<_> = new
            .iter()
            .flat_map(|new| seeds.clone().map(move |seed| (new, seed)))
            .collect();
        let name = &player.scenario.name.value;
        let runs = in_parallel(&runs, |(new, seed)| replay(player.game, new, name, *seed));
        let runs: Vec<_> = runs.into_iter().collect::<Option<_>>()?;
        let is_known = runs.iter().all(|run| run.len() == self.all.len());
        let each = seeds.count();
        is_known.then(|| runs.chunks(each).map(join).collect())
    }
}

#[cfg(test)]
mod tests;
