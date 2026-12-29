//! Finds settings with which bots move most like in their source where no rule of the other game does the same: where they turn while they keep a distance, how strong they jump and
//! fall if their own game brakes them in all directions together, and what they do at a floor and a ceiling if they fly (docs/porting-followup.md, C-038, C-076 and C-103).
//!
//! No setting of the source tells them. So both games play the scenario by all of their rules, the new one with several settings. All runs have fixed seeds, and nothing depends on the clock.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::iter;

use crate::CONVERT;
use crate::rebounds::{PARTS, Played, apart, mean, targets};
use contracts::scenario::Scenario;
use contracts::scenario::profiles::{Bot, Tuning};
use contracts::scene::Scene;
use contracts::trainer::{FileName, Trainer};
use contracts::{Effort, NewScenario, Options};
use geometry::maths::Maths;
use physics::heights::memory::Memory;
use support::parallel::in_parallel;

/// What has been found for the kinds of bots in the scenarios that have been played so far.
static FOUND: Memory<Vec<Tuning>> = Memory::new();

/// What runs tell about a kind of bot. The lists have their numbers in order, the lowest ones first.
#[derive(Debug, Clone, Default)]
struct Trace {
    /// How far its bots are from the eyes of the player at each moment.
    distances: Vec<f32>,
    /// How high they are above the eyes.
    heights: Vec<f32>,
    /// How fast they go ahead or back.
    swings: Vec<f32>,
    /// How fast they go to a side, seen from the player.
    sides: Vec<f32>,
    /// How fast they go up or down.
    climbs: Vec<f32>,
    /// What of it counts.
    view: View,
}

/// What of some runs is compared.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum View {
    /// Everything.
    #[default]
    Whole,
    /// The heights and the speeds up and down, for settings that change nothing else.
    Upright,
    /// Only the heights.
    Heights,
}

impl Trace {
    /// Returns its lists.
    fn lists(&self) -> [&Vec<f32>; 5] {
        let Self {
            distances,
            heights,
            swings,
            sides,
            climbs,
            ..
        } = self;
        [distances, heights, swings, sides, climbs]
    }

    /// Adds the way of a bot from one place to the next, both from the eyes of the player.
    fn add(&mut self, [from, to]: [[f64; 3]; 2], rate: f64) {
        let level = from[0].hypotenuse(from[1]);
        self.distances.push(level.hypotenuse(from[2]) as f32);
        self.heights.push(from[2] as f32);
        let way = [0, 1, 2].map(|axis| (to[axis] - from[axis]) * rate);
        self.climbs.push(way[2].abs() as f32);
        if level > 0.0 {
            let ahead = (way[0] * from[0] + way[1] * from[1]) / level;
            let side = (way[1] * from[0] - way[0] * from[1]) / level;
            self.swings.push(ahead.abs() as f32);
            self.sides.push(side.abs() as f32);
        }
    }

    /// Joins several of them.
    fn join<'a>(all: impl Iterator<Item = &'a Self>) -> Self {
        let mut joined = Self::default();
        for one in all {
            joined.view = one.view;
            joined.distances.extend(&one.distances);
            joined.heights.extend(&one.heights);
            joined.swings.extend(&one.swings);
            joined.sides.extend(&one.sides);
            joined.climbs.extend(&one.climbs);
        }
        for list in [
            &mut joined.distances,
            &mut joined.heights,
            &mut joined.swings,
            &mut joined.sides,
            &mut joined.climbs,
        ] {
            list.sort_by(f32::total_cmp);
        }
        joined
    }

    /// Returns how different other runs are from these ones of the source: the sum of how far their distances and heights are off as a share of the mean distance, which tells how much larger or
    /// smaller the bots look and how far they are from their place in the view, and of how far their speeds are off as a share of the mean speed. If only the ways up and down count, the heights are a share of how far apart the lowest and
    /// the highest one are.
    fn gap(&self, other: &Self) -> f64 {
        if self.swings.is_empty() || other.swings.is_empty() {
            return f64::INFINITY;
        }
        if self.view != View::Whole {
            let ends = [self.heights.first(), self.heights.last()];
            let [low, high] = ends.map(|end| end.copied().map_or(0.0, f64::from));
            let heights = apart(&self.heights, &other.heights) / (high - low).max(1.0);
            let climbs = apart(&self.climbs, &other.climbs) / mean(&self.climbs).max(1.0);
            return match self.view {
                View::Heights => heights,
                _ => heights + climbs,
            };
        }
        let far = mean(&self.distances);
        let speed = mean(&self.swings) + mean(&self.sides) + mean(&self.climbs);
        let units = [far, far, speed, speed, speed];
        let lists = self.lists().into_iter().zip(other.lists()).zip(units);
        lists
            .map(|((own, other), unit)| apart(own, other) / unit.max(1.0))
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

/// Tells whether a bot keeps a distance while it moves.
fn is_kept(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    bot.character.movement.speed > 0.0 && patterns.any(|pattern| pattern.distance.is_some())
}

/// Tells whether its game brakes a bot in all directions together, and it jumps.
fn is_braked(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    movement.drag.is_some() && !movement.floats() && patterns.any(|pattern| pattern.jumps.is_some())
}

/// Tells whether a bot flies up and down by its own times.
fn is_flying(bot: &Bot) -> bool {
    let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
    bot.character.movement.flight.is_some() && patterns.any(|pattern| pattern.upward.is_some())
}

/// Something that is searched for one after the other.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// Where a bot turns.
    Ends,
    /// How strong it jumps and is pulled down.
    Jumps,
    /// How much its falls are braked.
    Brakes,
    /// Whether it waits at floors and ceilings.
    Waits,
}

impl Step {
    /// Lists what is tried for a bot, based on the best settings until now.
    fn tries(self, bot: &Bot, best: Tuning) -> Vec<Tuning> {
        let numbers = &CONVERT.tuning;
        let has_times = |bot: &Bot| {
            let mut patterns = bot.patterns.iter().map(|pattern| &pattern.value);
            patterns.any(|pattern| pattern.distance.is_some() && pattern.forward.is_some())
        };
        match self {
            Self::Ends if is_kept(bot) => {
                let [near, far] = if has_times(bot) {
                    &numbers.ends
                } else {
                    &numbers.pushed_ends
                };
                let pairs = near
                    .iter()
                    .flat_map(|near| far.iter().map(move |far| [*near, *far]));
                let is_wide = |[near, far]: &[f64; 2]| near < far || near <= far && !has_times(bot);
                pairs
                    .filter(is_wide)
                    .map(|ends| Tuning {
                        ends: Some(ends),
                        ..best
                    })
                    .collect()
            }
            Self::Jumps if is_braked(bot) => {
                let pairs = numbers
                    .jumps
                    .iter()
                    .flat_map(|jump| numbers.pulls.iter().map(move |pull| (*jump, *pull)));
                pairs
                    .map(|(jump, pull)| Tuning { jump, pull, ..best })
                    .collect()
            }
            Self::Brakes if is_braked(bot) => {
                let brakes = numbers.brakes.iter();
                brakes
                    .map(|brake| Tuning {
                        brake: Some(*brake),
                        ..best
                    })
                    .collect()
            }
            Self::Waits if is_flying(bot) => {
                let waits = numbers.waits.iter();
                waits
                    .map(|wait| Tuning {
                        wait: Some(*wait),
                        ..best
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}

/// Returns a scenario whose kinds of bots have some settings.
fn with(scenario: &Scenario, all: &[Tuning]) -> Scenario {
    let mut new = scenario.clone();
    for (kind, tuning) in new.bots.value.kinds.iter_mut().zip(all) {
        if let Some(bot) = &mut kind.profile {
            bot.value.character.movement.tuning = *tuning;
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

/// The seed of a run, and how many frames each of its pictures has, if not as many as usual.
type Round = (u64, Option<u32>);

/// Returns runs with each seed for each number of frames.
fn rounds(rates: &[Option<u32>], seeds: &[u64]) -> Vec<Round> {
    let of = |rate: &Option<u32>| {
        let rate = *rate;
        seeds.iter().map(move |seed| (*seed, rate))
    };
    rates.iter().flat_map(of).collect()
}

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

/// Plays each of several scenarios in each round, all of them together.
fn play_all(all: &[Play], rounds: &[Round]) -> Option<Vec<Runs>> {
    let runs = (0..all.len()).flat_map(|number| rounds.iter().map(move |round| (number, *round)));
    let played = in_parallel(&runs.collect::<Vec<_>>(), |(number, (seed, frames))| {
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
        let scene = played.scene_with(*seed, CONVERT.tuning.time, *frames);
        scene.as_ref().map(traces)
    });
    let played: Vec<_> = played.into_iter().collect::<Option<_>>()?;
    Some(played.chunks(rounds.len()).map(<[_]>::to_vec).collect())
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
    let first = listening.scene(0, CONVERT.tuning.time)?;
    Some((first, files.into_inner()))
}

/// Decides what counts in all of some runs.
fn view(all: &mut [Runs], view: View) {
    let traces = all.iter_mut().flatten().flatten();
    traces.for_each(|trace| trace.view = view);
}

/// Tells whether new runs of a kind of bot have no other heights than those of the source by more than chance makes, or not more so than the present ones. That is always so if everything counts, because the heights are a part of that.
fn keeps_heights(kind: usize, all: [&[Runs]; 3]) -> bool {
    let is_whole = |runs: &[Runs]| {
        runs.iter()
            .flatten()
            .flatten()
            .all(|it| it.view == View::Whole)
    };
    if is_whole(all[0]) {
        return true;
    }
    let [source, plain, new] = all.map(|runs| {
        let mut runs = runs.to_vec();
        view(&mut runs, View::Heights);
        runs
    });
    let gain = distance(kind, &source, &plain) - distance(kind, &source, &new);
    gain >= -chance(kind, &[&source, &plain, &new])
}

/// Returns what all runs tell together about a kind of bot.
fn joined(runs: &[Vec<Trace>], kind: usize) -> Trace {
    Trace::join(runs.iter().map(|run| &run[kind]))
}

/// Returns how different the runs of a kind of bot are in two scenarios, on average over all frame rates that both have.
fn distance(kind: usize, own: &[Runs], other: &[Runs]) -> f64 {
    let gaps = own
        .iter()
        .zip(other)
        .map(|(own, other)| joined(own, kind).gap(&joined(other, kind)));
    gaps.sum::<f64>() / own.len().min(other.len()) as f64
}

/// Returns by how much the runs of a kind of bot differ only by chance: half of the most by which two halves of the same runs do, because two halves differ twice as much as all of them
/// together are off.
fn chance(kind: usize, all: &[&[Runs]]) -> f64 {
    let gaps = all.iter().map(|rates| {
        let halves = rates.iter().map(|runs| {
            let (one, other) = runs.split_at(runs.len() / 2);
            joined(one, kind).gap(&joined(other, kind))
        });
        halves.sum::<f64>() / rates.len() as f64
    });
    gaps.fold(0.0, f64::max) / 2.0
}

/// Tells for a kind of bot whether any runs could be closer to those of the source than some are, because these differ by more than chance makes.
fn is_off(kind: usize, source: &[Runs], plain: &[Runs]) -> bool {
    distance(kind, source, plain) > chance(kind, &[source, plain])
}

/// Tells for a kind of bot whether new runs are closer to those of the source than others by more than chance makes, on average over all frame rates, and farther by more than that at none.
fn is_closer(kind: usize, [source, plain, new]: [&[Runs]; 3]) -> bool {
    let gain = |all: [&[Runs]; 3]| {
        let [source, plain, new] = all;
        let gain = distance(kind, source, plain) - distance(kind, source, new);
        (gain, chance(kind, &all))
    };
    let (whole, least) = gain([source, plain, new]);
    let mut rates = source.chunks(1).zip(plain.chunks(1)).zip(new.chunks(1));
    let is_farther = rates.any(|((source, plain), new)| {
        let (gain, least) = gain([source, plain, new]);
        gain < -least
    });
    whole > least && !is_farther
}

/// Returns the places of some scenarios in a list, with the one first whose runs of a kind of bot are closest to those of the source.
fn ranked(own: &[Runs], all: &[Vec<Runs>], kind: usize) -> Vec<usize> {
    let gaps: Vec<_> = all.iter().map(|runs| distance(kind, own, runs)).collect();
    let mut places: Vec<_> = (0..all.len()).collect();
    places.sort_by(|one, other| gaps[*one].total_cmp(&gaps[*other]));
    places
}

/// Writes new scenarios.
pub(crate) struct Writers<W, Q> {
    /// Writes one as it is in the end.
    pub whole: W,
    /// Writes one without a search for anything else. Such ones are only compared with each other.
    pub quick: Q,
}

/// Returns the scenario with the settings that bring its bots closer to the source in a game, if any do. A browser has one thread, on which that would take too long.
pub(crate) fn settled(
    source: &Played,
    scenario: &Scenario,
    (game, options): (&dyn Trainer, Options),
    writers: Writers<
        impl Fn(&Scenario) -> Option<NewScenario>,
        impl Fn(&Scenario) -> Option<NewScenario> + Sync,
    >,
) -> Option<Scenario> {
    let mut kinds = scenario
        .bots
        .value
        .kinds
        .iter()
        .filter_map(|kind| kind.profile.as_ref());
    let is_short = cfg!(target_family = "wasm") || options.effort == Effort::Quick;
    let is_open = |bot: &Bot| is_kept(bot) || is_braked(bot) || is_flying(bot);
    if is_short || !kinds.any(|bot| is_open(&bot.value)) {
        return None;
    }
    let key = format!("{} {} {options:?}", source.key(options.effort), game.name());
    let found = FOUND.get(key, || {
        search(source, scenario, game, writers).unwrap_or_default()
    });
    let is_any = found.iter().any(|tuning| *tuning != Tuning::default());
    is_any.then(|| with(scenario, &found))
}

/// Some runs with the number of the settings that they were played with.
type Candidate = (usize, Vec<Runs>);

/// Returns those of some runs of a kind of bot that are closer to the source than the present ones, with the closest first. Only the first frame rate counts.
fn candidates(number: usize, [own, now]: [&[Runs]; 2], all: Vec<Candidate>) -> Vec<Candidate> {
    let runs: Vec<_> = all.iter().map(|(_, runs)| runs.clone()).collect();
    let order = ranked(own, &runs, number).into_iter();
    order
        .filter(|rank| {
            let all = [&own[..1], &now[..1], &runs[*rank]];
            is_closer(number, all) && keeps_heights(number, all)
        })
        .map(|rank| all[rank].clone())
        .collect()
}

/// Returns the best settings with others for some kinds of bots, which come by their place in a list and the number of the kind.
fn mixed(
    best: &[Tuning],
    places: &[usize],
    other: impl Fn(usize, usize) -> Option<Tuning>,
) -> Vec<Tuning> {
    let mut all = best.to_vec();
    for (number, kind) in places.iter().enumerate() {
        all[*kind] = other(number, *kind).unwrap_or(all[*kind]);
    }
    all
}

/// Plays the source and new scenarios, and returns the best settings for each kind of bot. One after the other, each step goes on with the best ones of the last. Nothing is played for a step that changes no
/// file, and nothing is tried for bots that already are as close as chance lets anything be. All settings of a step are played once, and only the best ones as often as the source. The best of these that is closer also has to be so at all other frame rates together, and
/// farther at none of them, or the next one gets its turn.
fn search(
    source: &Played,
    scenario: &Scenario,
    game: &dyn Trainer,
    writers: Writers<
        impl Fn(&Scenario) -> Option<NewScenario>,
        impl Fn(&Scenario) -> Option<NewScenario> + Sync,
    >,
) -> Option<Vec<Tuning>> {
    let kinds = &scenario.bots.value.kinds;
    let mut best = vec![Tuning::default(); kinds.len()];
    let bot = |kind: usize| kinds.get(kind)?.profile.as_ref().map(|bot| &bot.value);
    let quick = |all: &Vec<Tuning>| (writers.quick)(&with(scenario, all));
    let lists = |step: Step, best: &[Tuning], left: &dyn Fn(usize) -> bool| -> Vec<Vec<Tuning>> {
        let tries = |kind: usize| {
            bot(kind)
                .filter(|_| left(kind))
                .map_or_else(Vec::new, |bot| step.tries(bot, best[kind]))
        };
        let tries: Vec<_> = (0..kinds.len()).map(tries).collect();
        let count = tries.iter().map(Vec::len).max().unwrap_or_default();
        let nth = |number: usize| {
            tries
                .iter()
                .zip(best)
                .map(|(all, best)| all.get(number).copied().unwrap_or(*best))
                .collect()
        };
        (0..count).map(nth).collect()
    };
    let steps = [Step::Waits, Step::Ends, Step::Jumps, Step::Brakes];
    let usual = quick(&best)?;
    let changes = |step: &Step| {
        lists(*step, &best, &|_| true)
            .last()
            .is_some_and(|all| quick(all).is_some_and(|new| new != usual))
    };
    let steps: Vec<_> = steps.into_iter().filter(changes).collect();
    if steps.is_empty() {
        return None;
    }
    let (first, files) = asked(source)?;
    let (places, name) = (targets(&first), &scenario.name.value);
    let ways = first.tracks.len().max(1) as u64;
    let seeds: Vec<_> = (0..CONVERT.tuning.ways.div_ceil(ways).max(2)).collect();
    let frames = CONVERT.tuning.frames.iter().map(|frames| Some(*frames));
    let rates: Vec<_> = iter::once(None).chain(frames).collect();
    let known = |plays: &[Play], rounds: &[Round]| {
        let runs = play_all(plays, rounds)?;
        let is_known = |run: &Vec<Trace>| run.len() == places.len();
        runs.iter().flatten().all(is_known).then_some(runs)
    };
    let replay = |all: &[Vec<Tuning>], rounds: &[Round]| {
        let new = in_parallel(all, quick).into_iter();
        let new: Vec<_> = new.collect::<Option<_>>()?;
        let plays: Vec<_> = new.iter().map(|new| Play::new(game, new, name)).collect();
        known(&plays, rounds)
    };
    let source = Play {
        game: source.game,
        file: source.file,
        name: source.name,
        files,
    };
    let whole = (writers.whole)(scenario)?;
    let pair = [source, Play::new(game, &whole, name)];
    let usual = known(&pair, &rounds(&rates[..1], &seeds))?;
    let is_left = |step: Step, number: usize, own: &[Runs], now: &[Runs]| {
        let mut bots = places.get(number).into_iter().filter_map(|kind| bot(*kind));
        let is_out =
            !matches!(step, Step::Ends) || bots.any(|bot| leaves(bot, &joined(&own[0], number)));
        is_out && is_off(number, &own[..1], &now[..1])
    };
    let [mut own, rests] = [0, 1].map(|play| usual[play..=play].to_vec());
    let mut now = vec![rests; places.len()];
    let others = rounds(&rates[1..], &seeds);
    let split = |runs: Runs| {
        runs.chunks(seeds.len())
            .map(<[_]>::to_vec)
            .collect::<Vec<_>>()
    };
    for step in steps {
        let seen = match step {
            Step::Waits => View::Upright,
            _ => View::Whole,
        };
        view(&mut own, seen);
        now.iter_mut().for_each(|runs| view(runs, seen));
        let replay = |all: &[Vec<Tuning>], rounds: &[Round]| {
            let mut runs = replay(all, rounds)?;
            view(&mut runs, seen);
            Some(runs)
        };
        let left: Vec<_> = (0..places.len())
            .map(|number| is_left(step, number, &own, &now[number]))
            .collect();
        let is_left = |kind: usize| {
            let mut all = places.iter().zip(&left);
            all.any(|(place, is_left)| *place == kind && *is_left)
        };
        let tries = lists(step, &best, &is_left);
        if tries.is_empty() {
            continue;
        }
        let first = replay(&tries, &rounds(&rates[..1], &seeds[..1]))?;
        let first: Vec<_> = first.into_iter().map(|runs| vec![runs]).collect();
        let ranks: Vec<_> = (0..places.len())
            .map(|number| ranked(&own, &first, number))
            .collect();
        let count = CONVERT.tuning.finalists.min(tries.len());
        let finalists = (0..count).map(|rank| {
            mixed(&best, &places, |number, kind| {
                left[number].then(|| tries[ranks[number][rank]][kind])
            })
        });
        let later = replay(
            &finalists.collect::<Vec<_>>(),
            &rounds(&rates[..1], &seeds[1..]),
        )?;
        let mut hopeful: Vec<_> = (0..places.len())
            .map(|number| {
                let ranks = ranks[number].iter().filter(|_| left[number]);
                let whole = later
                    .iter()
                    .zip(ranks)
                    .map(|(later, place)| (*place, vec![[&first[*place][0][..], later].concat()]));
                candidates(number, [&own, &now[number]], whole.collect())
            })
            .collect();
        if hopeful.iter().any(|all| !all.is_empty()) && own.len() == 1 {
            let mut runs = known(&pair, &others)?;
            view(&mut runs, seen);
            let mut runs = runs.into_iter();
            own.extend(split(runs.next()?));
            let rests = split(runs.next()?);
            now.iter_mut().for_each(|now| now.extend(rests.clone()));
        }
        while hopeful.iter().any(|all| !all.is_empty()) {
            let next: Vec<_> = hopeful
                .iter_mut()
                .map(|all| (!all.is_empty()).then(|| all.remove(0)))
                .collect();
            let all = mixed(&best, &places, |number, kind| {
                let (place, _) = next[number].as_ref()?;
                Some(tries[*place][kind])
            });
            let runs = split(replay(std::slice::from_ref(&all), &others)?.pop()?);
            for (number, (_, usual)) in next
                .into_iter()
                .enumerate()
                .filter_map(|(number, next)| Some((number, next?)))
            {
                let new: Vec<_> = usual.into_iter().chain(runs.clone()).collect();
                let runs = [&own[..], &now[number], &new];
                if is_closer(number, runs) && keeps_heights(number, runs) {
                    hopeful[number].clear();
                    (best[places[number]], now[number]) = (all[places[number]], new);
                }
            }
        }
    }
    Some(best)
}

#[cfg(test)]
mod tests;
