//! Searches for the ranges, the times and the speed with which a bot moves about between walls like in the source.

#[cfg(test)]
mod tests;

use crate::common::profiles::PROFILES;
use crate::common::steering::Steering;
use crate::wall::looking::Looking;
use contracts::model::profiles::Bot;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Swing;
use physics::distances::crossing::Sweep;
use physics::heights::memory::Memory;
use physics::walls::Course;
use physics::walls::Walker;
use simulation::judge::Judge;
use std::fmt;
use std::iter;
use std::ops;
use std::ptr;
use support::parallel::in_parallel;

/// How many of the last gaits, which are the fastest, only the judge tries.
const FASTEST: usize = 2;

/// How many choices are compared again if there are more of them, so that chance does not decide.
const FINALISTS: usize = 10;

/// How many of the best choices are judged at the end as the player sees them.
const JUDGED: usize = 4;

/// How much smaller the gap to the original has to be for the judge with other times or with a stronger control
/// in the air, each.
const CLEARLY_SEEN: f64 = 0.1;

/// How much closer to the original another choice has to look than the first one, so that it is taken instead.
const OVERRULED: f64 = 0.2;

/// How many times more runs there are up to the end of the second comparison.
const LONGER: u64 = 5;

/// How much smaller the gap has to be with other times, a stronger control in the air or a higher speed than
/// with the own ones of the bot, so that chance does not decide about them.
const CLEARLY: f64 = 0.02;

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

/// A bot that turns around at walls, or because it is slow. This is all that its settings depend on.
#[derive(Debug)]
pub(crate) struct Target {
    /// The bot with each of its movement profiles, if it turns around with it.
    pub walkers: Vec<Option<Walker>>,
    /// The judges for each of them, if there are any.
    pub judges: Vec<Judge>,
    /// The one that it uses most.
    pub main: usize,
    /// How it may move. The first one is its own way.
    pub gaits: Vec<Gait>,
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
        let main = self.walkers[self.main].as_ref();
        let found = main.and_then(|walker| {
            if self.in_turn {
                let first = self.best_in_turn(walker)?;
                let judge = self.judges.get(self.main);
                Some(judge.map_or(first, |judge| self.judged_in_turn(judge, first)))
            } else {
                let ranges = [&self.sides[..], &self.ends];
                self.best(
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
            let best = self.best(walker.as_ref()?, judge, gait..gait + 1, [&side, &end]);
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
        walker: &Walker,
        judge: Option<&Judge>,
        gaits: ops::Range<usize>,
        ranges: [&[f64]; 2],
    ) -> Option<Choice> {
        let course = Course::new(walker, 0..self.runs)?;
        let mut ranked = self.ranked(walker, &course, choices(&course, gaits, ranges));
        if ranked.len() > FINALISTS {
            ranked.truncate(FINALISTS);
            let longer = Course::new(walker, self.runs..self.runs * LONGER)?;
            ranked = self.ranked(walker, &longer, ranked);
        }
        ranked.truncate(JUDGED);
        let judged = judge.and_then(|judge| self.judged(judge, &ranked));
        judged.or(ranked.first().copied())
    }

    /// Returns the first one of some choices, or the one with which the bot looks to the player much more like by
    /// itself, if that can be seen.
    fn judged(&self, judge: &Judge, choices: &[Choice]) -> Option<Choice> {
        let own = judge.own()?;
        let sweep = self.sweep(judge);
        let gaps = in_parallel(choices, |choice| {
            let change = |bot: &mut Bot| self.apply(choice, bot);
            let habit = judge.changed(change, || choice.ranges.map(Looking::new), sweep);
            habit.map_or(f64::INFINITY, |habit| {
                habit.gap(&own) + choice.changes() * CLEARLY_SEEN
            })
        });
        choices.get(closest(&gaps)).copied()
    }

    /// Returns how the new bot keeps its distance for a judge. Only its main movement profile makes pauses.
    fn sweep(&self, judge: &Judge) -> Option<Sweep> {
        let sweep = (self.keeping.as_ref()?.sweep)();
        let is_main = ptr::eq(&self.judges[self.main], judge);
        let chance = if is_main { sweep.chance } else { 0.0 };
        Some(Sweep { chance, ..sweep })
    }

    /// Tries all gaits and ranges for a choice, one after the other. Each is only taken if the bot then looks to
    /// the player much more like by itself.
    fn judged_in_turn(&self, judge: &Judge, first: Choice) -> Choice {
        let better = |own: Choice, others: Vec<Choice>| {
            let choices: Vec<_> = iter::once(own).chain(others).collect();
            self.judged(judge, &choices).unwrap_or(own)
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

    /// Lets a bot with one pattern move like in a choice.
    fn apply(&self, choice: &Choice, bot: &mut Bot) {
        bot.character.movement = self.gaits[choice.gait].movement.clone();
        for pattern in &mut bot.patterns {
            let own = pattern.value.sideways;
            pattern.value.sideways = choice.sideways.or(own);
        }
    }

    /// Chooses the ranges at the sides, those ahead and back, and the gait one after the other, and both
    /// ranges once more with that gait. This is nearly as good as all combinations.
    fn best_in_turn(&self, walker: &Walker) -> Option<Choice> {
        let course = Course::new(walker, 0..self.runs)?;
        let first = |gaits: ops::Range<usize>, ranges: [&[f64]; 2]| {
            let choices = choices(&course, gaits, ranges);
            self.ranked(walker, &course, choices).first().copied()
        };
        let both = |gait: usize, end: f64| {
            let gaits = gait..gait + 1;
            let [side, _] = first(gaits.clone(), [&self.sides, &[end]])?.ranges;
            first(gaits, [&[side], &self.ends])
        };
        let [side, end] = both(0, self.ends[0])?.ranges;
        let gaits = 0..self.gaits.len() - FASTEST;
        let found = first(gaits, [&[side], &[end]])?;
        both(found.gait, end)
    }

    /// Returns some choices for a bot, with the one first that is most like its own runs.
    fn ranked(&self, walker: &Walker, course: &Course, choices: Vec<Choice>) -> Vec<Choice> {
        let gaps = in_parallel(&choices, |choice| {
            let times = choice.sideways.unwrap_or(*walker.sideways());
            let movement = &self.gaits[choice.gait].movement;
            let gap = course.gap(movement, &times, || choice.ranges.map(Looking::new));
            gap + choice.changes() * CLEARLY
        });
        let mut pairs: Vec<_> = choices.into_iter().zip(gaps).collect();
        pairs.sort_by(|(_, one), (_, other)| one.total_cmp(other));
        pairs.into_iter().map(|(choice, _)| choice).collect()
    }
}

/// Returns the place of the smallest gap, or 0 if the first one is not much larger.
pub(crate) fn closest(gaps: &[f64]) -> usize {
    let places = 0..gaps.len();
    let best = places.min_by(|one, other| gaps[*one].total_cmp(&gaps[*other]));
    let better = best.filter(|best| gaps[0] - gaps[*best] >= OVERRULED);
    better.unwrap_or(0)
}

/// One way in which a new bot can move.
#[derive(Debug, Clone, Copy)]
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
