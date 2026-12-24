//! Searches for the ends and the pauses with which a bot moves about in its distance like in the source.

#[cfg(test)]
mod tests;

use contracts::Effort;
use contracts::model::profiles::Range;
use contracts::model::profiles::Swing;
use physics::distances::Body;
use physics::distances::Course;
use physics::distances::Keeper;
use physics::distances::Tape;
use physics::distances::crossing::Crossing;
use physics::distances::crossing::Sweep;
use physics::heights::memory::Memory;
use physics::heights::search::Genes;
use physics::heights::search::Size;
use physics::heights::search::search;
use support::parallel::in_parallel;
use support::tables;
use support::tables::Table;

/// Number of numbers that are searched: both ends of the distance as shares of its size, the chance of a
/// pause, and the ends of its time as shares of the mean time of a way.
const GENES: usize = 5;

/// Limits of these numbers.
const LIMITS: [[f64; 2]; GENES] = [[-0.3, 1.3], [-0.3, 1.3], [0.0, 1.0], [0.0, 1.5], [0.0, 1.5]];

/// How much worse than its parent a child may be in the first part of the test.
const HOPELESS: f64 = 1.5;

/// Number of the best settings that are compared again.
const FINALISTS: usize = 4;

/// Number of runs of that comparison.
pub(crate) const LAST_RUNS: u64 = 64;

/// The first run of that comparison, which the search has not seen.
pub(crate) const LAST: u64 = 1_000_000;

/// Numbers with which each search begins. Most bots need similar ones.
static TYPICAL: Table<Vec<Genes<GENES>>> =
    Table::new(|| tables::read(include_str!("distances.json")));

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
        let ([people, generations], patience, runs) = match effort {
            Effort::Quick => return None,
            Effort::Usual => ([25, 8], 0.0, 8),
            Effort::Thorough => ([32, 12], 0.0, 16),
        };
        let size = Size {
            people,
            generations,
            patience,
            reachable: 0.0,
        };
        Some(Self { size, runs })
    }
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

    /// Searches for these settings. The best ones are compared with those of the formula in runs that the
    /// search has not seen.
    pub(crate) fn tune(&self) -> Option<Sweep> {
        let Plan { size, runs } = self.plan;
        let course = Course::new(&self.keeper, self.start, 0..runs)?;
        let Range { min, max } = self.formula.ends;
        let [min, max] = [min, max].map(|end| course.share(end).clamp(LIMITS[0][0], LIMITS[0][1]));
        let first = [min, max, 0.0, 0.0, 0.0];
        let starts = [&[first], TYPICAL.as_slice()].concat();
        let found = search(&starts, &LIMITS, size, |genes, highest| {
            self.race(&course, &self.express(&course, genes), highest)
        });
        let last = Course::new(&self.keeper, self.start, LAST..LAST + LAST_RUNS)?;
        let best = found.iter().take(FINALISTS);
        let best = best.map(|genes| self.express(&course, genes));
        let finalists: Vec<_> = [self.formula].into_iter().chain(best).collect();
        let gaps = in_parallel(&finalists, |settings| self.gap(&last, settings));
        let results = finalists.into_iter().zip(gaps);
        let (best, _) = results.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
        (best != self.formula).then_some(best)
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
        if first > highest * HOPELESS {
            return [first, f64::INFINITY];
        }
        course.play(&mut tape, &body, 1..course.groups(), rule);
        [first, course.gap(&tape)]
    }
}
