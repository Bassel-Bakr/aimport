//! Writes the distance that a bot keeps from the player.
//!
//! A bot of Aimbeast that has left its distance once crosses all of it before it turns around, whatever
//! its own times are. One of the source may rest at an end, or turn around before it. Other ends and
//! pauses let the new bot move about like that. No formula gives them, so they are searched for
//! (docs/porting-followup.md, C-038).

#[cfg(test)]
mod tests;

use crate::file::format::Value;
use crate::write::movement::NamedValue;
use crate::write::movement::PAUSES;
use crate::write::movement::back_factor;
use crate::write::movement::number;
use crate::write::movement::speed_ahead;
use contracts::Effort;
use contracts::model::profiles::Movement;
use contracts::model::profiles::Pattern;
use contracts::model::profiles::Range;
use contracts::model::profiles::Swing;
use contracts::trainer::Search;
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
use support::tables as tables;
use support::tables::Table;

/// Time in seconds after which a bot that left its distance decides again.
const NOTICE: f64 = 0.1;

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
const LAST_RUNS: u64 = 64;

/// The first run of that comparison, which the search has not seen.
const LAST: u64 = 1_000_000;

/// Reason for a bot that only leaves its distance for a moment.
const PUSHED: &str = "Aimbeast moves it back to its distance in short pushes, which takes longer";

/// Reason for a bot that turns around at other places.
const CROSSES: &str = "once it has left its distance, Aimbeast moves it from one end of its distance to the other, whatever its times are";

/// Reason for a bot with other settings.
const ADAPTED: &str = "Aimbeast moves it from one end of its distance to the other, so it has other ends and pauses, with which it moves about like before";

/// Numbers with which each search begins. Most bots need similar ones.
static TYPICAL: Table<Vec<Genes<GENES>>> =
    Table::new(|| tables::read(include_str!("../movement/distances.json")));

/// What the searches have found so far.
static FOUND: Memory<Option<Sweep>> = Memory::new();

/// The distance that a new bot keeps.
#[derive(Debug)]
pub(crate) struct NewDistance {
    /// How it does that by the formula.
    formula: Sweep,
    /// What is different then, if something is.
    reason: Option<&'static str>,
    /// The bot, if something better can be searched for.
    target: Option<Target>,
}

impl NewDistance {
    /// Returns the distance for one that a pattern keeps, if that is any. The bot only has its new
    /// speed, and starts in some distance from the player, if that is known.
    pub fn new(
        pattern: &Pattern,
        movement: &Movement,
        new_speed: f64,
        start: Option<Range>,
        effort: Effort,
    ) -> Option<Self> {
        let distance = pattern.distance?;
        let formula = Sweep {
            ends: reached(pattern, distance, movement, new_speed, start),
            chance: 0.0,
            pause: Range::default(),
        };
        let reason = if pattern.forward.is_some() {
            CROSSES
        } else {
            PUSHED
        };
        let keeper = Keeper::new(pattern, movement);
        let target = keeper.zip(Plan::new(effort)).map(|(keeper, plan)| Target {
            keeper,
            start,
            speed: new_speed,
            formula,
            plan,
        });
        Some(Self {
            formula,
            reason: (distance.min < distance.max).then_some(reason),
            target,
        })
    }

    /// Returns the search for something better, if there is one.
    pub fn search(self) -> Option<Search> {
        let target = self.target?;
        Some(Search {
            key: target.key(),
            run: Box::new(move || _ = target.find()),
        })
    }

    /// Returns how the bot keeps its distance, and adds what is different.
    pub fn settle(&self, reasons: &mut Vec<&'static str>) -> Sweep {
        let found = self.target.as_ref().and_then(Target::find);
        reasons.extend(found.map_or(self.reason, |_| Some(ADAPTED)));
        found.unwrap_or(self.formula)
    }
}

/// Returns the part of a distance that a bot reaches by its own times from the end where it starts, or
/// all of it if it starts inside. With its new speed, it must not cross that part before it decides
/// again (docs/porting-open-questions.md, question 6).
fn reached(
    pattern: &Pattern,
    distance: Range,
    movement: &Movement,
    new_speed: f64,
    start: Option<Range>,
) -> Range {
    let swing = pattern.forward.unwrap_or_default();
    let is_diagonal = pattern.sideways.is_some();
    let speed = movement.speed * pattern.mean_speed();
    let reach = |time: Range, factor: f64, part: f64| {
        let part = is_diagonal.then_some(part);
        let own = speed_ahead(speed * factor, part) * time.mean();
        own.max(speed_ahead(new_speed, part) * NOTICE)
    };
    let ahead = reach(swing.there, 1.0, movement.directions.ahead_part);
    let back = reach(
        swing.back,
        back_factor(movement, is_diagonal),
        movement.directions.back_part,
    );
    let Range { min, max } = distance;
    match start {
        Some(start) if start.min >= max => Range::new(min.max(max - ahead), max),
        Some(start) if start.max <= min => Range::new(min, max.min(min + back)),
        _ => distance,
    }
}

/// Returns the records of the bot.
pub fn records(sweep: &Sweep) -> [NamedValue; 3] {
    [
        ("KeepDistanceFromPlayer?", Value::Bool(true)),
        ("DistanceFromPlayerMin", number(sweep.ends.min)),
        ("DistanceFromPlayerMax", number(sweep.ends.max)),
    ]
}

/// Returns the records of its movement profile for the pauses, if it makes any.
pub fn pauses(sweep: &Sweep) -> Vec<NamedValue> {
    if sweep.chance * sweep.pause.max <= 0.0 {
        return Vec::new();
    }
    let values = [sweep.chance, sweep.pause.min, sweep.pause.max].map(number);
    PAUSES[1].into_iter().zip(values).collect()
}

/// How large a search is, with the number of runs for each settings.
#[derive(Debug, Clone, Copy)]
struct Plan {
    /// Number of settings and of generations.
    size: Size,
    /// Number of runs.
    runs: u64,
}

impl Plan {
    /// Returns the search for an effort, if it allows any.
    fn new(effort: Effort) -> Option<Self> {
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
struct Target {
    /// The bot in the source.
    keeper: Keeper,
    /// How far from the player it starts, if that is known.
    start: Option<Range>,
    /// Its speed in Aimbeast.
    speed: f64,
    /// The settings by the formula.
    formula: Sweep,
    /// How to search.
    plan: Plan,
}

impl Target {
    /// Returns everything that the result depends on.
    fn key(&self) -> String {
        format!("{self:?}")
    }

    /// Returns the settings that let the bot move most like in the source, unless the formula does.
    fn find(&self) -> Option<Sweep> {
        FOUND.get(self.key(), || self.tune())
    }

    /// Searches for these settings. The best ones are compared with those of the formula in runs that the
    /// search has not seen.
    fn tune(&self) -> Option<Sweep> {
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
    fn gap(&self, course: &Course, settings: &Sweep) -> f64 {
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
