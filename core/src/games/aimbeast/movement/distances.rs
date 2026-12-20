//! Writes the distance that a bot keeps from the player.
//!
//! A bot of Aimbeast that has left its distance once crosses all of it before it turns around, whatever
//! its own times are. One of the source may rest at an end, or turn around before it. Other ends and
//! pauses let the new bot move about like that. No formula gives them, so they are searched for
//! (docs/porting-followup.md, C-038).

use super::{NamedValue, PAUSES, back_factor, number, speed_ahead};
use crate::convert::Effort;
use crate::distances::{Body, Course, Keeper, Rule, Tape, Way, draw, first_way, time_of};
use crate::games::Search;
use crate::games::aimbeast::format::Value;
use crate::heights::dice::Dice;
use crate::heights::memory::Memory;
use crate::heights::search::{Genes, Size, search};
use crate::model::profiles::{Movement, Pattern, Range, Swing};
use crate::parallel::in_parallel;
use crate::tables::{self, Table};

/// Time in seconds after which a bot that left its distance decides again.
const NOTICE: f64 = 0.1;

/// Number of frames from one look at the distance to the next.
const CHECK: usize = 3;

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
    Table::new(|| tables::read(include_str!("distances.json")));

/// What the searches have found so far.
static FOUND: Memory<Option<Settings>> = Memory::new();

/// The distance that a new bot keeps.
#[derive(Debug)]
pub(in crate::games::aimbeast) struct NewDistance {
    /// How it does that by the formula.
    formula: Settings,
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
        let formula = Settings {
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
    pub fn settle(&self, reasons: &mut Vec<&'static str>) -> Settings {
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

/// How a new bot keeps its distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::games::aimbeast) struct Settings {
    /// The ends of the distance.
    ends: Range,
    /// The chance of a pause before it turns around between ahead and back.
    chance: f64,
    /// The time of such a pause.
    pause: Range,
}

impl Settings {
    /// Returns the records of the bot.
    pub fn records(&self) -> [NamedValue; 3] {
        [
            ("KeepDistanceFromPlayer?", Value::Bool(true)),
            ("DistanceFromPlayerMin", number(self.ends.min)),
            ("DistanceFromPlayerMax", number(self.ends.max)),
        ]
    }

    /// Returns the records of its movement profile for the pauses, if it makes any.
    pub fn pauses(&self) -> Vec<NamedValue> {
        if self.chance * self.pause.max <= 0.0 {
            return Vec::new();
        }
        let values = [self.chance, self.pause.min, self.pause.max].map(number);
        PAUSES[1].into_iter().zip(values).collect()
    }
}

/// The rule of a bot in Aimbeast. Outside of its distance, it turns around to it. It remembers which end
/// it left last, and only turns around at the other one from then on.
#[derive(Debug)]
struct Crossing {
    /// The settings.
    settings: Settings,
    /// Its own movement ahead and back.
    swing: Swing,
    /// Where it has to move since it last was outside, if it ever was.
    returns: Option<Way>,
    /// Where it moves now.
    way: Way,
    /// Where it moves after its pause.
    next: Way,
    /// When the time for its way or its pause is over.
    until: f64,
    /// The chance for everything.
    dice: Dice,
}

impl Crossing {
    /// Begins a run.
    fn new(settings: Settings, swing: Swing, mut dice: Dice) -> Self {
        let way = first_way(&mut dice);
        Self {
            settings,
            swing,
            returns: None,
            way,
            next: way,
            until: draw(time_of(&swing, way), &mut dice),
            dice,
        }
    }

    /// Takes a way, and draws the time for it.
    fn go(&mut self, now: f64, way: Way) {
        self.way = way;
        self.until = now + draw(time_of(&self.swing, way), &mut self.dice);
    }

    /// Takes a way, maybe after a pause if it is another one. During a pause, it does nothing.
    fn turn(&mut self, now: f64, way: Way) {
        if self.way == Way::Level {
            return;
        }
        if way != self.way && self.dice.roll() < self.settings.chance {
            self.way = Way::Level;
            self.next = way;
            self.until = now + draw(self.settings.pause, &mut self.dice);
        } else {
            self.go(now, way);
        }
    }
}

impl Rule for Crossing {
    fn way(&mut self, frame: usize, now: f64, away: f64) -> Way {
        if now >= self.until {
            if self.way == Way::Level {
                self.go(now, self.next);
            } else {
                self.turn(now, self.returns.unwrap_or(self.way.opposite()));
            }
        }
        let Range { min, max } = self.settings.ends;
        if frame.is_multiple_of(CHECK) && (away < min || away > max) {
            let way = if away > max { Way::Ahead } else { Way::Back };
            self.returns = Some(way);
            if way != self.way {
                self.turn(now, way);
            }
        }
        self.way
    }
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
    formula: Settings,
    /// How to search.
    plan: Plan,
}

impl Target {
    /// Returns everything that the result depends on.
    fn key(&self) -> String {
        format!("{self:?}")
    }

    /// Returns the settings that let the bot move most like in the source, unless the formula does.
    fn find(&self) -> Option<Settings> {
        FOUND.get(self.key(), || self.tune())
    }

    /// Searches for these settings. The best ones are compared with those of the formula in runs that the
    /// search has not seen.
    fn tune(&self) -> Option<Settings> {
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
    fn express(&self, course: &Course, genes: &Genes<GENES>) -> Settings {
        let [near, far, chance, short, long] = *genes;
        let Swing { there, back, .. } = self.keeper.swing;
        let mean = f64::midpoint(there.mean(), back.mean());
        Settings {
            ends: Range::new(course.place(near), course.place(far)),
            chance,
            pause: Range::new(short * mean, long * mean),
        }
    }

    /// Returns how far the bot is from that in the source with some settings.
    fn gap(&self, course: &Course, settings: &Settings) -> f64 {
        self.race(course, settings, f64::INFINITY)[1]
    }

    /// Returns how far the bot is from that in the source with some settings, in the first group of the runs
    /// and in all of them. Settings that are hopeless after the first group do not play the others.
    fn race(&self, course: &Course, settings: &Settings, highest: f64) -> [f64; 2] {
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

#[cfg(test)]
mod tests {
    use super::{Crossing, LAST, LAST_RUNS, Plan, Settings, Target};
    use crate::convert::Effort;
    use crate::distances::{Body, Course, Keeper, Rule, Way};
    use crate::games::recorded::{Finding, Table};
    use crate::heights::dice::Dice;
    use crate::model::profiles::{Range, Swing};

    /// Seconds between two looks at the distance in the recorded table.
    const STEP: f64 = 0.01;

    /// How much later a change can be in the table, because nothing looks at the distance at once.
    const LATE: f64 = 0.065;

    /// Returns a time or a distance that is always the same.
    fn always(value: f64) -> Range {
        Range::new(value, value)
    }

    /// Returns the numbers and what belongs to them in a cell such as `0:750 6:760`.
    fn pairs(cell: &str) -> Vec<(f64, &str)> {
        let pairs = cell.split(' ').filter_map(|pair| pair.split_once(':'));
        let pairs = pairs.map(|(time, rest)| (time.parse().expect("it is a time"), rest));
        pairs.collect()
    }

    /// Returns the distance at a time, if it changes evenly between some others.
    fn distance_at(now: f64, path: &[(f64, f64)]) -> f64 {
        let part = path.windows(2).find(|pair| now <= pair[1].0);
        let [(start, from), (end, to)] = part.map_or([path[0]; 2], |pair| [pair[0], pair[1]]);
        from + (to - from) * ((now - start) / (end - start).max(STEP))
    }

    /// A bot in Aimbeast takes the same ways at the same times, also while its distance changes.
    #[test]
    fn bots_cross_their_distance_like_in_the_game() {
        Table::read("aimbeast/kept_distances").check(&[], 0, |row| {
            let path = pairs(row.text("distances"));
            let path = path
                .iter()
                .map(|(time, distance)| (*time, distance.parse().expect("it is a distance")));
            let path: Vec<_> = path.collect();
            let is_paused = row.text("time of each pause") != "-";
            let settings = Settings {
                ends: Range::new(
                    row.number("DistanceFromPlayerMin"),
                    row.number("DistanceFromPlayerMax"),
                ),
                chance: f64::from(u8::from(is_paused)),
                pause: always(if is_paused {
                    row.number("time of each pause")
                } else {
                    0.0
                }),
            };
            let swing = Swing {
                there: always(0.6),
                back: always(0.8),
                pause: always(0.0),
            };
            let mut recorded = pairs(row.text("changes of its way"));
            let mut bot = Crossing::new(settings, swing, Dice(1));
            (bot.way, bot.until) = (
                Way::Back,
                if recorded.get(1).is_some_and(|it| it.0 < 0.02) {
                    0.0
                } else {
                    0.8
                },
            );
            let mut found = vec![(0.0, "Back")];
            for step in 1..600 {
                let now = f64::from(step) * STEP;
                let name = match bot.way(0, now, distance_at(now, &path)) {
                    Way::Ahead => "Forward",
                    Way::Level => "None",
                    Way::Back => "Back",
                };
                if found.last().is_some_and(|(_, last)| *last != name) {
                    found.push((now, name));
                }
            }
            let is_same = found.len() == recorded.len();
            let pairs = found.iter().zip(recorded.drain(..));
            let mut pairs =
                pairs.map(|(one, other)| one.1 == other.1 && (one.0 - other.0).abs() < LATE);
            if is_same && pairs.all(|is_same| is_same) {
                Finding::Same
            } else {
                Finding::Different(format!("{found:?}"))
            }
        });
    }

    /// Returns a bot that moves ahead and back for some time, from farther away than its distance.
    fn target(time: f64, effort: Effort) -> Target {
        let time = Range::new(0.5 * time, 1.5 * time);
        let swing = Swing {
            there: time,
            back: time,
            pause: always(0.0),
        };
        let body = Body {
            acceleration: 8000.0,
            friction: 8.0,
            braking: 16.0,
            deceleration: 2048.0,
            speeds: [900.0; 3],
            parts: [1.0; 2],
        };
        Target {
            keeper: Keeper {
                body,
                distance: Range::new(1000.0, 1900.0),
                swing,
                sideways: Some(swing),
            },
            start: Some(always(2100.0)),
            speed: 900.0,
            formula: Settings {
                ends: Range::new(1000.0, 1900.0),
                chance: 0.0,
                pause: always(0.0),
            },
            plan: Plan::new(effort).expect("the effort allows a search"),
        }
    }

    /// Returns how far a bot is from that in the source with the settings that a search finds, and with
    /// those of the formula, in runs that the search has not seen.
    fn gaps(target: &Target) -> [f64; 2] {
        let found = target.tune().expect("the formula is not the best");
        let runs = LAST + LAST_RUNS..LAST + 2 * LAST_RUNS;
        let course = Course::new(&target.keeper, target.start, runs);
        let course = course.expect("the bot turns around");
        [found, target.formula].map(|settings| target.gap(&course, &settings))
    }

    /// Bots that often turn around before they reach an end of their distance, or rest there, move much
    /// more like in the source with the settings that are found.
    #[test]
    fn searches_find_better_distances() {
        for time in [0.4, 3.0] {
            let [found, formula] = gaps(&target(time, Effort::Usual));
            assert!(found < 0.6 * formula, "{time}: {found} {formula}");
        }
    }

    /// The result of a search is always the same, and a longer one is at least about as good.
    #[test]
    #[ignore = "takes long without optimizations"]
    fn longer_searches_are_as_good() {
        for time in [0.4, 1.0, 3.0] {
            let targets = [Effort::Usual, Effort::Thorough].map(|effort| target(time, effort));
            for target in &targets {
                assert_eq!(target.tune(), target.tune());
            }
            let [[usual, _], [thorough, _]] = targets.each_ref().map(gaps);
            assert!(thorough < 1.1 * usual, "{time}: {thorough} {usual}");
        }
    }

    /// A bot without pauses gets no records for them.
    #[test]
    fn pauses_are_only_written_if_there_are_some() {
        let mut settings = target(1.0, Effort::Usual).formula;
        assert!(settings.pauses().is_empty());
        settings.pause = Range::new(0.0, 0.5);
        assert!(settings.pauses().is_empty());
        settings.chance = 0.25;
        let names = settings.pauses().into_iter().map(|(name, _)| name);
        let expected = [
            "FB Swap Pause Chance",
            "FB Swap Pause Time",
            "FB Swap Pause Time Max",
        ];
        assert_eq!(names.collect::<Vec<_>>(), expected);
    }
}
