//! Searches for the ends and the times with which a bot moves through its distance like one that goes from end to end.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use contracts::Effort;
use contracts::scenario::profiles::{Range, Swing};
use physics::distances::crossing::{Crossing, Sweep};
use physics::distances::{Body, Course, Keeper, Returning, Rise, Tape};
use physics::heights::memory::Memory;
use physics::heights::search::{Genes, Size, search};
use simulation::judge::Judge;
use support::parallel::in_parallel;

/// Number of numbers that are searched: both ends of the distance as shares of its size, the ends of the time ahead as
/// shares of the time that the way between the ends takes, and how many times longer the time back is.
const GENES: usize = 5;

/// Numbers with which each search begins.
const STARTS: [Genes<GENES>; 4] = [
    [0.0, 1.0, 1.0, 1.0, 1.0],
    [0.0, 1.0, 1.3, 1.3, 1.0],
    [0.0, 1.0, 1.2, 2.0, 1.0],
    [0.1, 0.9, 1.6, 1.6, 1.0],
];

/// What the searches have found so far.
static FOUND: Memory<Option<Times>> = Memory::new();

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
        let [usual, thorough] = KOVAAKS.distance_search.sizes;
        let [people, generations, runs] = match effort {
            Effort::Quick => return None,
            Effort::Usual => usual,
            Effort::Thorough => thorough,
        };
        let size = Size {
            people,
            generations,
            patience: 0.0,
            reachable: 0.0,
        };
        Some(Self {
            size,
            runs: runs as u64,
        })
    }
}

/// How a bot keeps its distance by its times.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Times {
    /// The ends of the distance.
    pub ends: Range,
    /// Its movement ahead and back.
    pub swing: Swing,
}

/// A bot that needs other settings to keep its distance. This is all that a search depends on.
#[derive(Debug)]
pub(crate) struct Target {
    /// The bot, with the way between the ends of its distance as its own movement.
    pub keeper: Keeper,
    /// The body that is written for it, which moves as far ahead as back for each part sideways.
    pub written: Body,
    /// How it keeps its distance in the source.
    pub sweep: Sweep,
    /// Its movement ahead and back in the source until it has left its distance once.
    pub own: Swing,
    /// The settings by the formula.
    pub formula: Times,
    /// Plays it in its room in the source, if it jumps.
    pub judge: Option<Judge>,
    /// How to search.
    pub plan: Plan,
}

impl Target {
    /// Returns everything that the result depends on.
    pub(crate) fn key(&self) -> String {
        format!("{self:?}")
    }

    /// Returns the settings that let the bot move most like in the source, unless the formula does.
    pub(crate) fn find(&self) -> Option<Times> {
        FOUND.get(self.key(), || self.tune())
    }

    /// Searches for the best settings, and compares them with those of the formula in runs that the search has not seen.
    fn tune(&self) -> Option<Times> {
        let Plan { size, runs } = self.plan;
        let jumps = self.judge.as_ref().and_then(|judge| judge.rises(0..runs));
        let jumps = jumps.unwrap_or_default();
        let course = self.course(0..runs, &jumps)?;
        let found = search(
            &STARTS,
            &KOVAAKS.distance_search.limits,
            size,
            |genes, highest| self.race(&course, &self.express(&course, genes), highest),
        );
        let last = self.course(
            KOVAAKS.distance_search.last
                ..KOVAAKS.distance_search.last + KOVAAKS.distance_search.last_runs,
            &jumps,
        )?;
        let best = found.iter().take(KOVAAKS.distance_search.finalists);
        let best = best.map(|genes| self.express(&course, genes));
        let finalists: Vec<_> = [self.formula].into_iter().chain(best).collect();
        let gaps = in_parallel(&finalists, |times| self.gap(&last, times));
        let pairs = finalists.into_iter().zip(gaps);
        let (best, _) = pairs.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
        (best != self.formula).then_some(best)
    }

    /// Plays some runs like in the source, with the jumps of some others if the bot jumps.
    fn course(&self, runs: std::ops::Range<u64>, jumps: &[Vec<Rise>]) -> Option<Course> {
        let rule = |dice| Crossing::new(self.sweep, self.own, dice);
        Course::with(&self.keeper, None, runs, jumps, rule)
    }

    /// Returns the settings for some genes.
    fn express(&self, course: &Course, genes: &Genes<GENES>) -> Times {
        let [near, far, short, long, longer] = *genes;
        let Swing { there, back, .. } = self.formula.swing;
        let mean = f64::midpoint(there.mean(), back.mean());
        let there = Range::new(short * mean, long * mean);
        Times {
            ends: Range::new(course.place(near), course.place(far)),
            swing: Swing {
                there,
                back: there.times(longer),
                first: Some(there),
                ..Swing::default()
            },
        }
    }

    /// Returns how far the bot is from that in the source with some settings.
    fn gap(&self, course: &Course, times: &Times) -> f64 {
        self.race(course, times, f64::INFINITY)[1]
    }

    /// Returns how far the bot is from that in the source with some settings, in the first group of the runs and in all
    /// of them. Settings that are hopeless after the first group do not play the others.
    fn race(&self, course: &Course, times: &Times, highest: f64) -> [f64; 2] {
        let mut tape = Tape::default();
        let rule = |dice| Returning::new(times.ends, times.swing, dice);
        course.play(&mut tape, &self.written, 0..1, rule);
        let first = course.gap(&tape);
        if first > highest * KOVAAKS.distance_search.hopeless {
            return [first, f64::INFINITY];
        }
        course.play(&mut tape, &self.written, 1..course.groups(), rule);
        [first, course.gap(&tape)]
    }
}
