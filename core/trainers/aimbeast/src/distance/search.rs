//! Searches for the ends and the pauses with which a bot moves about in its distance like in the source.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use crate::common::trials::Trial;
use constants::Numbers;
use contracts::Effort;
use contracts::scenario::profiles::{Bot, Directions, Range, Swing};
use physics::distances::crossing::{Crossing, Sweep};
use physics::distances::{Body, Course, Keeper, Tape, Yardstick};
use physics::heights::memory::Memory;
use physics::heights::search::{Genes, Size, search};
use simulation::SIMULATION;
use simulation::judge::Judge;
use std::ops;
use std::sync::{Mutex, PoisonError};
use support::parallel::in_parallel;

/// Number of numbers that are searched: both ends of the distance as shares of its size, the chance of a
/// pause, and the ends of its time as shares of the mean time of a way.
const GENES: usize = 5;

/// Numbers with which each search begins. Most bots need similar ones.
static TYPICAL: Numbers<Vec<Genes<GENES>>> = Numbers::new("aimbeast/distances");

/// Reads the numbers with which each search begins.
pub(crate) fn load() {
    TYPICAL.load();
}

/// What the searches have found so far.
static FOUND: Memory<Option<Sweep>> = Memory::new();

/// How large a search is, with the number of runs for each settings.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Plan {
    /// Number of settings and of generations.
    size: Size,
    /// Number of runs.
    runs: u64,
}

impl Plan {
    /// Returns the search for an effort, if it allows any.
    pub(crate) fn new(effort: Effort) -> Option<Self> {
        let [usual, thorough] = AIMBEAST.distance_search.sizes;
        let [people, generations, runs] = match effort {
            Effort::Quick => return None,
            Effort::Usual => usual,
            Effort::Thorough => thorough,
        };
        let size = Size {
            people,
            generations,
            patience: f64::INFINITY,
            reachable: 0.0,
        };
        Some(Self {
            size,
            runs: runs as u64,
        })
    }
}

/// Some long runs of a new bot.
#[derive(Debug, Clone)]
pub(crate) struct Far {
    /// How it keeps its distance.
    pub sweep: Sweep,
    /// The numbers of the runs.
    pub runs: ops::Range<u64>,
}

/// A bot that needs other settings to keep its distance. This is all that a search depends on.
#[derive(Debug)]
pub(crate) struct Target {
    /// The bot in the source.
    pub(crate) keeper: Keeper,
    /// How far from the player it starts, if that is known.
    pub(crate) start: Option<Range>,
    /// Its speed in Aimbeast.
    pub speed: f64,
    /// The settings by the formula.
    pub(crate) formula: Sweep,
    /// Plays it in its room, if that is known.
    pub(crate) judge: Option<Judge>,
    /// Plays the new bot by the rules of the game, if that is possible. Returns how far from the player it is at fixed times.
    pub(crate) trial: Option<Trial<Far, Vec<Vec<f32>>>>,
    /// How to search.
    pub plan: Plan,
}

impl Target {
    /// Returns everything that the result depends on.
    pub(crate) fn key(&self) -> String {
        format!("{self:?}")
    }

    /// Returns the settings that let the bot move most like in the source, unless the formula does.
    pub(crate) fn find(&self) -> Option<Sweep> {
        FOUND.get(self.key(), || self.tune())
    }

    /// Returns the best settings, unless they are those of the formula. In a room, they may be others than without
    /// walls.
    pub(crate) fn tune(&self) -> Option<Sweep> {
        let open = self.ranked(&self.keeper)?;
        let best = self.in_room(&open).or(open.first().copied())?;
        (best != self.formula).then_some(best)
    }

    /// Searches for settings for a bot. The best ones and those of the formula are compared in runs that the search
    /// has not seen, and returned in their order.
    fn ranked(&self, keeper: &Keeper) -> Option<Vec<Sweep>> {
        let Plan { size, runs } = self.plan;
        let course = Course::new(keeper, self.start, 0..runs)?;
        let Range { min, max } = self.formula.ends;
        let [min, max] = [min, max].map(|end| {
            course.share(end).clamp(
                AIMBEAST.distance_search.limits[0][0],
                AIMBEAST.distance_search.limits[0][1],
            )
        });
        let first = [min, max, 0.0, 0.0, 0.0];
        let starts = [&[first], TYPICAL.as_slice()].concat();
        let found = search(
            &starts,
            &AIMBEAST.distance_search.limits,
            size,
            |genes, highest| self.race(&course, &self.express(&course, genes), highest),
        );
        let last = Course::new(
            keeper,
            self.start,
            AIMBEAST.distance_search.last
                ..AIMBEAST.distance_search.last + AIMBEAST.distance_search.last_runs,
        )?;
        let best = found.iter().take(AIMBEAST.distance_search.finalists);
        let best = best.map(|genes| self.express(&course, genes));
        let finalists = [self.formula].into_iter().chain(best).collect();
        Some(sorted(finalists, |settings| self.gap(&last, settings)))
    }

    /// Returns the best settings in the room of the bot, if those of the first search do not fit there: because walls
    /// keep it from an end of its distance, or because it drifts on in its jumps.
    fn in_room(&self, open: &[Sweep]) -> Option<Sweep> {
        let runs = self.judge.as_ref()?.distances()?;
        let own = runs.concat();
        let reached = self.reached(&own);
        let yardstick = Yardstick::new(reached.unwrap_or(self.keeper.distance), &own)?;
        let few = runs.chunks(SIMULATION.judge.first_long_runs as usize);
        let spread = few.map(|few| yardstick.gap(&few.concat()));
        let stage = Stage {
            target: self,
            yardstick: &yardstick,
            spread: spread.fold(0.0, f64::max),
            known: Mutex::default(),
        };
        let now = stage.gap(open.first()?);
        if now <= AIMBEAST.distance_search.fits {
            return None;
        }
        let steady = open.iter().map(|sweep| Sweep {
            chance: 0.0,
            pause: Range::default(),
            ..*sweep
        });
        let mut choices: Vec<_> = open.iter().copied().chain(steady).collect();
        if let Some(reached) = reached {
            choices.extend(self.before_walls(open, reached)?);
        }
        let (best, gap) = stage.best(&distinct(choices))?;
        (reached.is_some() || gap < AIMBEAST.distance_search.clearly * now).then_some(best)
    }

    /// Returns how far from the player the new bot is at fixed times of some long runs with some settings. Without a trial by the rules of the game, it moves
    /// by simpler ones.
    fn play(&self, sweep: Sweep, runs: ops::Range<u64>) -> Option<Vec<Vec<f32>>> {
        match &self.trial {
            Some(trial) => (trial.play)(Far { sweep, runs }),
            None => {
                let judge = self.judge.as_ref()?;
                judge.changed_far(|bot| self.apply(bot), Some(sweep), runs)
            }
        }
    }

    /// Lets a bot move as fast as in Aimbeast, which has one speed for all directions.
    fn apply(&self, bot: &mut Bot) {
        let movement = &mut bot.character.movement;
        movement.speed = self.speed;
        movement.directions = Directions {
            ahead_part: movement.directions.ahead_part,
            back_part: movement.directions.back_part,
            ..Directions::default()
        };
    }

    /// Returns settings for a bot that only reaches a part of its distance: those of the first search and of one for that
    /// part, also with far ends that are closer to the player.
    fn before_walls(&self, open: &[Sweep], reached: Range) -> Option<Vec<Sweep>> {
        let limited = Keeper {
            distance: reached,
            ..self.keeper
        };
        let found = self.ranked(&limited)?;
        let size = reached.max - reached.min;
        let choices = open.iter().chain(&found).flat_map(|sweep| {
            AIMBEAST.distance_search.closer.map(|share| {
                let far = sweep.ends.max.min(reached.max - share * size);
                let ends = Range::new(sweep.ends.min.min(far), far);
                Sweep { ends, ..*sweep }
            })
        });
        Some(choices.collect())
    }

    /// Returns the part of its distance in which a bot is, if that is not all of it.
    fn reached(&self, distances: &[f32]) -> Option<Range> {
        let own = self.keeper.distance;
        let places = distances.iter().copied().map(f64::from);
        let nearest = places.clone().fold(f64::INFINITY, f64::min);
        let farthest = places.fold(0.0, f64::max);
        let reached = Range::new(own.min.max(nearest), own.max.min(farthest));
        (reached != own && reached.min < reached.max).then_some(reached)
    }

    /// Returns the settings for some genes.
    fn express(&self, course: &Course, genes: &Genes<GENES>) -> Sweep {
        let [near, far, chance, short, long] = *genes;
        let Swing { there, back, .. } = self.keeper.swing;
        let mean = f64::midpoint(there.mean(), back.mean());
        Sweep {
            ends: Range::new(course.place(near), course.place(far)),
            chance,
            pause: Range::new(short * mean, long * mean),
            rests: None,
            delay: 0.0,
        }
    }

    /// Returns how far the bot is from that in the source with some settings.
    pub(crate) fn gap(&self, course: &Course, settings: &Sweep) -> f64 {
        self.race(course, settings, f64::INFINITY)[1]
    }

    /// Returns how far the bot is from that in the source with some settings, in the first group of the runs
    /// and in all of them. Sweep that are hopeless after the first group do not play the others.
    fn race(&self, course: &Course, settings: &Sweep, highest: f64) -> [f64; 2] {
        let body = Body {
            speeds: [self.speed; 3],
            ..self.keeper.body
        };
        let mut tape = Tape::default();
        let rule = |dice| Crossing::new(*settings, self.keeper.swing, dice);
        course.play(&mut tape, &body, 0..1, rule);
        let first = course.gap(&tape);
        if first > highest * AIMBEAST.distance_search.hopeless {
            return [first, f64::INFINITY];
        }
        course.play(&mut tape, &body, 1..course.groups(), rule);
        [first, course.gap(&tape)]
    }
}

/// What some settings have shown.
struct Shown {
    /// The settings.
    sweep: Sweep,
    /// Whether these are the first runs, and not the others.
    is_first: bool,
    /// How far from the player the bot is at fixed times, if it can be played.
    distances: Option<Vec<f32>>,
}

/// Compares settings of a new bot in its room.
struct Stage<'a> {
    /// The bot.
    target: &'a Target,
    /// Compares the distances of a bot with those in the source.
    yardstick: &'a Yardstick,
    /// How far a few runs in the source are from all of them at most, as many as all settings get first.
    spread: f64,
    /// What the first runs and the others have shown so far.
    known: Mutex<Vec<Shown>>,
}

impl Stage<'_> {
    /// Returns the distances in the first runs with some settings, or in the others. Nothing is played twice.
    fn play(&self, sweep: &Sweep, is_first: bool) -> Option<Vec<f32>> {
        let known = || self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let is_it = |shown: &&Shown| shown.sweep == *sweep && shown.is_first == is_first;
        let same = known().iter().find(is_it).map(|it| it.distances.clone());
        same.unwrap_or_else(|| {
            let ops::Range { start, end } = SIMULATION.judge.long_runs;
            let middle = start + SIMULATION.judge.first_long_runs;
            let runs = if is_first { start..middle } else { middle..end };
            let found = self.target.play(*sweep, runs);
            let found = found.map(|runs| runs.concat());
            known().push(Shown {
                sweep: *sweep,
                is_first,
                distances: found.clone(),
            });
            found
        })
    }

    /// Returns how far some settings are from the source in all runs.
    fn gap(&self, sweep: &Sweep) -> f64 {
        let parts = in_parallel(&[true, false], |is_first| self.play(sweep, *is_first));
        let runs: Option<Vec<_>> = parts.into_iter().collect();
        runs.map_or(f64::INFINITY, |runs| self.yardstick.gap(&runs.concat()))
    }

    /// Returns the best settings with their gap. After a few runs, only the best two go on, and only one if the second is worse by more than chance.
    fn best(&self, choices: &[Sweep]) -> Option<(Sweep, f64)> {
        let first = |sweep: &Sweep| {
            let found = self.play(sweep, true);
            found.map_or(f64::INFINITY, |found| self.yardstick.gap(&found))
        };
        let gaps = in_parallel(choices, first);
        let mut pairs: Vec<_> = choices.iter().zip(gaps).collect();
        pairs.sort_by(|(_, one), (_, other)| one.total_cmp(other));
        let least = pairs.first()?.1;
        let left = pairs.iter().take(2);
        let left = left.filter(|(_, gap)| *gap <= least + self.spread);
        let left: Vec<_> = left.map(|(sweep, _)| **sweep).collect();
        let gaps = in_parallel(&left, |sweep| self.gap(sweep));
        let pairs = left.into_iter().zip(gaps);
        pairs.min_by(|(_, one), (_, other)| one.total_cmp(other))
    }
}

/// Leaves out settings that are the same as others before them.
fn distinct(settings: Vec<Sweep>) -> Vec<Sweep> {
    let mut all = Vec::with_capacity(settings.len());
    for sweep in settings {
        if !all.contains(&sweep) {
            all.push(sweep);
        }
    }
    all
}

/// Returns some settings in the order of their gaps, with the smallest first.
fn sorted(settings: Vec<Sweep>, gap: impl Fn(&Sweep) -> f64 + Sync) -> Vec<Sweep> {
    let gaps = in_parallel(&settings, gap);
    let mut pairs: Vec<_> = settings.into_iter().zip(gaps).collect();
    pairs.sort_by(|(_, one), (_, other)| one.total_cmp(other));
    pairs.into_iter().map(|(settings, _)| settings).collect()
}
