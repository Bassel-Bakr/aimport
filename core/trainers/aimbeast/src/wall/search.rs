//! Searches for the ranges, the times and the speed with which a bot moves about between walls like in the source.

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use std::cmp::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::{fmt, iter, ops, ptr};

use crate::common::profiles::PROFILES;
use crate::common::steering::Steering;
use crate::common::trials::Trial;
use crate::wall::looking::Looking;
use contracts::scenario::profiles::{Bot, Movement, Swing};
use physics::distances::crossing::Sweep;
use physics::heights::memory::Memory;
use physics::walls::{Course, Walker};
use simulation::SIMULATION;
use simulation::judge::{Habit, Judge};
use support::parallel::in_parallel;

/// What has been found so far.
static FOUND: Memory<Settings> = Memory::new();

/// How a new bot turns around between left and right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    /// How many times stronger its control in the air is.
    pub(crate) strength: f64,
    /// How many times faster it is.
    pub(crate) speed: f64,
    /// How close a wall has to be until the bot turns away from it: at its sides, and ahead and back.
    pub(crate) ranges: [f64; 2],
    /// The times of its movement profiles, if they are not their own ones.
    pub(crate) sideways: [Option<Swing>; PROFILES.len()],
}

/// One way in which a new bot may move about.
#[derive(Debug)]
pub(crate) struct Gait {
    /// How many times stronger its control in the air is.
    strength: f64,
    /// How many times faster it is.
    speed: f64,
    /// How it moves with both.
    movement: Movement,
}

impl Gait {
    /// Returns how a new bot for one of the source moves.
    pub(crate) fn new(bot: &Bot, strength: f64, speed: f64) -> Self {
        let movement = Steering::of_bot(bot, strength).applied(&bot.character.movement);
        Self {
            strength,
            speed,
            movement: Movement {
                speed: speed * movement.speed,
                ..movement
            },
        }
    }
}

/// How a new bot keeps its distance to the player. Finding that out may take long.
pub(crate) struct Keeping {
    /// Everything that it depends on.
    pub key: String,
    /// Finds it out.
    pub sweep: Box<dyn Fn() -> Sweep + Send + Sync>,
}

impl fmt::Debug for Keeping {
    /// Writes everything that it depends on.
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(&self.key)
    }
}

/// Some runs of a new bot.
#[derive(Debug, Clone)]
pub(crate) struct Way {
    /// How it turns around.
    pub settings: Settings,
    /// How it keeps its distance, if it keeps one.
    pub sweep: Option<Sweep>,
    /// The number of its movement profile.
    pub number: usize,
    /// The numbers of the runs.
    pub runs: ops::Range<u64>,
}

/// The angles in which the player sees a bot in some runs.
type Angles = Arc<[Vec<f64>]>;

/// How a bot looks by itself.
#[derive(Debug, Clone, Copy)]
struct Own {
    /// How it looks in all runs.
    habit: Habit,
    /// How far both halves of these runs are from each other by chance.
    chance: f64,
    /// How far a few of them are from all at most, as many as each choice gets first.
    spread: f64,
}

impl Own {
    /// Returns what some runs tell.
    fn new(runs: &[Vec<f64>]) -> Option<Self> {
        let habit = Habit::new(runs)?;
        let (one, other) = runs.split_at(runs.len() / 2);
        let few = runs.chunks(SIMULATION.judge.first_runs as usize);
        let gaps = few.filter_map(|few| Some(Habit::new(few)?.gap(&habit)));
        Some(Self {
            habit,
            chance: Habit::new(one)?.gap(&Habit::new(other)?),
            spread: gaps.fold(0.0, f64::max),
        })
    }
}

/// What has been played for a bot while its settings are chosen, so that nothing is played twice.
#[derive(Default)]
struct Trials {
    /// How the bot looks by itself, by the number of its movement profile.
    own: [OnceLock<Option<Own>>; PROFILES.len()],
    /// What its choices show in their first runs, and in the others.
    angles: [Played<Option<Angles>>; 2],
    /// How different the course of a movement profile is with a choice, first in the usual runs and then in the longer ones.
    gaps: [Played<f64>; 2],
}

/// What came out of some choices, each with the number of its movement profile.
struct Played<T>(Mutex<Vec<(usize, Choice, T)>>);

impl<T> Default for Played<T> {
    fn default() -> Self {
        Self(Mutex::new(Vec::new()))
    }
}

impl<T: Clone> Played<T> {
    /// Returns what came out of a choice for a movement profile, and plays it only if nobody has.
    fn get(&self, number: usize, choice: &Choice, play: impl FnOnce() -> T) -> T {
        let is_it = |(own, other, _): &&(usize, Choice, T)| *own == number && other == choice;
        let known = self
            .all()
            .iter()
            .find(is_it)
            .map(|(.., found)| found.clone());
        known.unwrap_or_else(|| {
            let found = play();
            self.all().push((number, *choice, found.clone()));
            found
        })
    }

    /// Returns all that is known.
    fn all(&self) -> MutexGuard<'_, Vec<(usize, Choice, T)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A bot that turns around at walls, or because it is slow. This is all that its settings depend on.
#[derive(Debug)]
pub(crate) struct Target {
    /// The bot with each of its movement profiles, if it turns around with it.
    pub walkers: Vec<Option<Walker>>,
    /// The judges for each of them, if there are any.
    pub judges: Vec<Judge>,
    /// Plays the new bot by the rules of the game, if that is possible.
    pub trial: Option<Trial<Way, Vec<Vec<f64>>>>,
    /// The one that it uses most.
    pub main: usize,
    /// How it may move. The first one is its own way.
    pub gaits: Vec<Gait>,
    /// How far it looks for walls if it turns around as soon as it touches one at an angle, or 0 if walls do not turn it around in the source.
    pub touch: f64,
    /// How far it may look for walls at its sides.
    pub sides: Vec<f64>,
    /// How far it may look ahead and back.
    pub ends: Vec<f64>,
    /// How the new bot keeps its distance, if it keeps one.
    pub(crate) keeping: Option<Keeping>,
    /// Whether these are chosen one after the other, because there are too many combinations.
    pub in_turn: bool,
    /// Number of runs with which settings are compared.
    pub runs: u64,
}

impl Target {
    /// Returns everything that the result depends on.
    pub(crate) fn key(&self) -> String {
        format!("{self:?}")
    }

    /// Returns the settings that let the bot move most like in the source.
    pub(crate) fn find(&self) -> Settings {
        FOUND.get(self.key(), || self.tune())
    }

    /// Chooses the ranges and the gait with the movement profile that the bot uses most, and then the times
    /// of each.
    fn tune(&self) -> Settings {
        let trials = &Trials::default();
        let main = self.walkers[self.main].as_ref();
        let found = main.and_then(|walker| {
            if self.in_turn {
                let first = self.best_in_turn(trials, walker)?;
                let judge = self.judges.get(self.main);
                Some(judge.map_or(first, |judge| self.judged_in_turn(trials, judge, first)))
            } else {
                let ranges = [&self.sides[..], &self.ends];
                self.best(
                    trials,
                    walker,
                    self.judges.get(self.main),
                    0..self.gaits.len(),
                    ranges,
                )
            }
        });
        let first = (0, [self.sides[0], self.ends[0]]);
        let (gait, ranges) = found.map_or(first, |it| (it.gait, it.ranges));
        let [side, end] = ranges.map(|range| [range]);
        let walkers: Vec<_> = self.walkers.iter().enumerate().collect();
        let times = in_parallel(&walkers, |(index, walker)| {
            let judge = self.judges.get(*index);
            let best = self.best(
                trials,
                walker.as_ref()?,
                judge,
                gait..gait + 1,
                [&side, &end],
            );
            best?.sideways
        });
        let mut sideways = [None; PROFILES.len()];
        for (new, times) in sideways.iter_mut().zip(times) {
            *new = times;
        }
        Settings {
            strength: self.gaits[gait].strength,
            speed: self.gaits[gait].speed,
            ranges,
            sideways,
        }
    }

    /// Compares all combinations of some gaits and ranges for a bot. Returns the best of them, or nothing if
    /// the bot does not move. A judge decides about the last ones if there is one.
    fn best(
        &self,
        trials: &Trials,
        walker: &Walker,
        judge: Option<&Judge>,
        gaits: ops::Range<usize>,
        ranges: [&[f64]; 2],
    ) -> Option<Choice> {
        let course = Course::new(walker, 0..self.runs)?;
        let mut ranked = self.ranked(
            &trials.gaps[0],
            walker,
            &course,
            choices(&course, gaits, ranges),
        );
        if ranked.len() > AIMBEAST.wall_search.finalists {
            ranked.truncate(AIMBEAST.wall_search.finalists);
            let longer = Course::new(walker, self.runs..self.runs * AIMBEAST.wall_search.longer)?;
            ranked = self.ranked(&trials.gaps[1], walker, &longer, ranked);
        }
        ranked.truncate(AIMBEAST.wall_search.judged);
        let judged = judge.and_then(|judge| self.judged(trials, judge, &ranked));
        judged.or(ranked.first().copied())
    }

    /// Returns the choice with which the bot looks to the player most like by itself. Nobody can tell a difference that is no larger than the one
    /// between two halves of its own runs. After a few runs, only the best two go on.
    fn judged(&self, trials: &Trials, judge: &Judge, choices: &[Choice]) -> Option<Choice> {
        let number = self.judges.iter().position(|other| ptr::eq(other, judge))?;
        let own = trials.own.get(number)?;
        let own = (*own.get_or_init(|| Own::new(&judge.own()?)))?;
        let sweep = self.keeping.as_ref().map(|keeping| (keeping.sweep)());
        let ops::Range { start, end } = SIMULATION.judge.runs;
        let middle = start + SIMULATION.judge.first_runs;
        let parts = [start..middle, middle..end];
        let play = |part: usize, choice: &Choice| {
            let play = || {
                let runs = parts[part].clone();
                let angles = self.play(judge, choice, sweep, (number, runs));
                angles.map(Angles::from)
            };
            trials.angles[part].get(number, choice, play)
        };
        let gap = |runs: &[Vec<f64>]| {
            Habit::new(runs).map_or(f64::INFINITY, |habit| habit.gap(&own.habit))
        };
        let first = in_parallel(choices, |choice| play(0, choice));
        let gaps = first
            .iter()
            .map(|runs| runs.as_ref().map_or(f64::INFINITY, |runs| gap(runs)));
        let gaps: Vec<_> = gaps.collect();
        let left = finalists(choices, &gaps, own.spread, self.touch);
        let [_, _] = left[..] else {
            return left.first().map(|place| choices[*place]);
        };
        let gaps = in_parallel(&left, |place| {
            let parts = [first[*place].clone(), play(1, &choices[*place])];
            let runs: Option<Vec<_>> = parts.into_iter().collect();
            runs.map_or(f64::INFINITY, |runs| gap(&runs.concat()))
        });
        let left: Vec<_> = left.iter().map(|place| choices[*place]).collect();
        nearest(&left, &gaps, own.chance, self.touch)
    }

    /// Returns the angles in which the player sees the new bot in some runs with a choice for the movement profile with a number. Without a trial by the rules of the
    /// game, it moves by simpler ones.
    fn play(
        &self,
        judge: &Judge,
        choice: &Choice,
        sweep: Option<Sweep>,
        (number, runs): (usize, ops::Range<u64>),
    ) -> Option<Vec<Vec<f64>>> {
        if let Some(trial) = &self.trial {
            return (trial.play)(Way {
                settings: self.settings(choice, number),
                sweep,
                number,
                runs,
            });
        }
        let chance = |sweep: Sweep| {
            if number == self.main {
                sweep.chance
            } else {
                0.0
            }
        };
        let sweep = sweep.map(|sweep| Sweep {
            chance: chance(sweep),
            ..sweep
        });
        let change = |bot: &mut Bot| {
            bot.character.movement = self.gaits[choice.gait].movement.clone();
            for pattern in &mut bot.patterns {
                let own = pattern.value.sideways;
                pattern.value.sideways = choice.sideways.or(own);
            }
        };
        judge.changed(change, || choice.ranges.map(Looking::new), sweep, runs)
    }

    /// Returns the settings of a choice for the movement profile with a number.
    fn settings(&self, choice: &Choice, number: usize) -> Settings {
        let mut sideways = [None; PROFILES.len()];
        sideways[number] = choice.sideways;
        let gait = &self.gaits[choice.gait];
        Settings {
            strength: gait.strength,
            speed: gait.speed,
            ranges: choice.ranges,
            sideways,
        }
    }

    /// Tries all gaits and ranges for a choice, one after the other. Each is only taken if the bot then looks to
    /// the player much more like by itself.
    fn judged_in_turn(&self, trials: &Trials, judge: &Judge, first: Choice) -> Choice {
        let better = |own: Choice, others: Vec<Choice>| {
            let choices: Vec<_> = iter::once(own).chain(others).collect();
            self.judged(trials, judge, &choices).unwrap_or(own)
        };
        let gaits = (0..self.gaits.len()).map(|gait| Choice { gait, ..first });
        let found = better(first, gaits.collect());
        let [_, end] = found.ranges;
        let with = |ranges| Choice { ranges, ..found };
        let sides = self.sides.iter().map(|side| with([*side, end]));
        let found = better(found, sides.collect());
        let [side, _] = found.ranges;
        let with = |ranges| Choice { ranges, ..found };
        let ends = self.ends.iter().map(|end| with([side, *end]));
        better(found, ends.collect())
    }

    /// Chooses the ranges at the sides, those ahead and back, and the gait one after the other, and both
    /// ranges once more with that gait. This is nearly as good as all combinations.
    fn best_in_turn(&self, trials: &Trials, walker: &Walker) -> Option<Choice> {
        let course = Course::new(walker, 0..self.runs)?;
        let first = |gaits: ops::Range<usize>, ranges: [&[f64]; 2]| {
            let choices = choices(&course, gaits, ranges);
            self.ranked(&trials.gaps[0], walker, &course, choices)
                .first()
                .copied()
        };
        let both = |gait: usize, end: f64| {
            let gaits = gait..gait + 1;
            let [side, _] = first(gaits.clone(), [&self.sides, &[end]])?.ranges;
            first(gaits, [&[side], &self.ends])
        };
        let [side, end] = both(0, self.ends[0])?.ranges;
        let gaits = 0..self.gaits.len() - AIMBEAST.wall_search.fastest;
        let found = first(gaits, [&[side], &[end]])?;
        both(found.gait, end)
    }

    /// Returns some choices for a bot, with the one first that is most like its own runs.
    fn ranked(
        &self,
        played: &Played<f64>,
        walker: &Walker,
        course: &Course,
        choices: Vec<Choice>,
    ) -> Vec<Choice> {
        let mut walkers = self.walkers.iter();
        let number =
            walkers.position(|other| other.as_ref().is_some_and(|other| ptr::eq(other, walker)));
        let gaps = in_parallel(&choices, |choice| {
            let times = choice.sideways.unwrap_or(*walker.sideways());
            let movement = &self.gaits[choice.gait].movement;
            let play = || course.gap(movement, &times, || choice.ranges.map(Looking::new));
            let gap = number.map_or_else(play, |number| played.get(number, choice, play));
            gap + choice.changes() * AIMBEAST.wall_search.clearly
        });
        let mut pairs: Vec<_> = choices.into_iter().zip(gaps).collect();
        pairs.sort_by(|(_, one), (_, other)| one.total_cmp(other));
        pairs.into_iter().map(|(choice, _)| choice).collect()
    }
}

/// Returns the choice with the smallest gap. Of all that are as good within a difference by chance, it is the one that is most like the rules of the
/// source: with the own times and the own gait of the bot, and with the range that is nearest to a touch. There is none if no choice can be played.
fn nearest(choices: &[Choice], gaps: &[f64], chance: f64, touch: f64) -> Option<Choice> {
    let good = good(gaps, chance);
    let nearest = good.min_by(|one, other| choices[*one].compare(&choices[*other], touch));
    nearest.map(|place| choices[place])
}

/// Returns the places of the best two choices after a few runs, or of one if all others are worse by more than chance: the one with the smallest gap, and the
/// one that wins if both turn out to be as good as each other.
fn finalists(choices: &[Choice], gaps: &[f64], spread: f64, touch: f64) -> Vec<usize> {
    let mut left: Vec<_> = good(gaps, spread).collect();
    left.sort_by(|one, other| gaps[*one].total_cmp(&gaps[*other]));
    let Some((best, others)) = left.split_first() else {
        return Vec::new();
    };
    let likes = |one: &&usize, other: &&usize| choices[**one].compare(&choices[**other], touch);
    let like = left.iter().min_by(likes).filter(|like| *like != best);
    let second = like.or(others.first());
    [Some(best), second]
        .into_iter()
        .flatten()
        .copied()
        .collect()
}

/// Returns the places of all gaps that are as small as the smallest one within some difference.
fn good(gaps: &[f64], chance: f64) -> impl Iterator<Item = usize> {
    let best = gaps.iter().copied().fold(f64::INFINITY, f64::min);
    let good = gaps.iter().enumerate();
    let good = good.filter(move |(_, gap)| gap.is_finite() && **gap <= best + chance);
    good.map(|(place, _)| place)
}

/// One way in which a new bot can move.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Choice {
    /// The number of its gait.
    gait: usize,
    /// How close a wall has to be until it turns away from it: at its sides, and ahead and back.
    ranges: [f64; 2],
    /// Its times, if they are not its own ones.
    sideways: Option<Swing>,
}

impl Choice {
    /// Returns how many things are not the own ones of the bot: its times and its gait.
    fn changes(&self) -> f64 {
        f64::from(self.sideways.is_some()) + f64::from(self.gait > 0)
    }

    /// Tells which of two choices is more like the rules of the source.
    fn compare(&self, other: &Self, touch: f64) -> Ordering {
        let first = self.changes().total_cmp(&other.changes());
        let far = |choice: &Self| (choice.ranges[0] - touch).abs();
        first.then_with(|| far(self).total_cmp(&far(other)))
    }
}

/// Returns all combinations of some gaits and ranges for a bot, each with its own times and with those that
/// it really has in some runs.
fn choices(course: &Course, gaits: ops::Range<usize>, [sides, ends]: [&[f64]; 2]) -> Vec<Choice> {
    let times = [None, Some(course.times())];
    let ranges = sides
        .iter()
        .flat_map(|side| ends.iter().map(|end| [*side, *end]));
    let ranges: Vec<_> = ranges.collect();
    let pairs = gaits.flat_map(|gait| ranges.iter().map(move |ranges| (gait, *ranges)));
    let all = pairs.flat_map(|(gait, ranges)| {
        times.map(|sideways| Choice {
            gait,
            ranges,
            sideways,
        })
    });
    all.collect()
}
