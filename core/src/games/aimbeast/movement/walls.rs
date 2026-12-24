//! Writes and reads how a bot turns around at walls.
//!
//! A bot of Aimbeast looks for walls in four directions. While one is close, the bot turns away from it
//! again and again, and does not turn to it by its own times. One of the source may wait until the wall
//! has made it slow, or turn around because it is slow without a wall. A range to look for walls and
//! other times between its turns let the new bot move about like that. Some of them are tried, and the
//! best ones are taken (docs/porting-followup.md, C-039).
//!
//! Walls of the source may also throw back a bot in the air. The new one has to gain its speed again
//! there, which a stronger control in the air makes faster (C-042). Other bots of the source may push it
//! away from a wall, so the new one turns around farther from that wall. Pushes also make it faster than it
//! gets by itself, which a higher speed can stand in for (C-045).

use std::{iter, ops, ptr};

use super::{NamedValue, NewDistance, PROFILES, number};
use crate::contracts::Effort;
use crate::contracts::trainer::Search;
use crate::distances::crossing::Sweep;
use crate::games::aimbeast::drag::{Steering, is_in_air};
use crate::games::aimbeast::files::Profile;
use crate::games::aimbeast::format::Value;
use crate::heights::dice::Dice;
use crate::heights::memory::Memory;
use crate::judge::Judge;
use crate::model::profiles::{Bot, First, Movement, Pattern, Range, Start, Swing, WallTurn};
use crate::parallel::in_parallel;
use crate::walls::{Course, Room, Rule, Side, View, Walker};

/// How far a bot looks to its left and its right.
pub(in crate::games::aimbeast) const SIDES: [&str; 2] =
    ["Left Wall Detection Range", "Right Wall Detection Range"];

/// How far it looks ahead and back.
pub(in crate::games::aimbeast) const ENDS: [&str; 2] =
    ["Forward Wall Detection Range", "Back Wall Detection Range"];

/// How far it looks up and down.
pub(in crate::games::aimbeast) const HEIGHTS: [&str; 2] =
    ["Up Wall Detection Range", "Down Wall Detection Range"];

/// The share of these ranges in which a wall turns the bot around even if its time is not over.
pub(in crate::games::aimbeast) const SHARE: &str = "Wall Detection Horizontal Force Swap Threshold";

/// The ranges of a bot that says nothing about them.
const USUAL_RANGE: f64 = 300.0;

/// Its share.
const USUAL_SHARE: f64 = 0.2;

/// A share with which the whole range turns the bot around after a delay. With 1, there is no delay.
const WHOLE: f64 = 2.0;

/// Range in which a bot looks for walls, as a share of its radius. A round body that moves ahead and to
/// the side at once is 0.41 of its radius from a wall when it touches the wall.
const RANGE: f64 = 0.5;

/// Other ranges that are tried, of which the last one is that of a bot by itself.
const OTHERS: [f64; 2] = [0.0, USUAL_RANGE * USUAL_SHARE];

/// More ranges for a bot that walls throw back in the source, and for a thorough search. They hardly help
/// any other bot and take three times as long.
const WIDE: [f64; 3] = [120.0, 200.0, 350.0];

/// The ranges to the sides, and those ahead and back, for a bot that others push away from walls.
const PUSHED: [f64; 8] = [0.0, 60.0, 120.0, 200.0, 350.0, 500.0, 750.0, 1000.0];

/// How many times stronger its control in the air can be.
const STRENGTHS: [f64; 4] = [1.0, 2.0, 4.0, 12.0];

/// How many times faster it can be if others push it.
const SPEEDS: [f64; 8] = [1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.5, 3.0];

/// How many of the last ones only the judge tries.
const FASTEST: usize = 2;

/// Time in seconds from the moment in which the bot sees a wall until it turns around, and from there
/// until it looks again.
const DELAY: f64 = 0.05;

/// Number of runs with which settings are compared, and with which a thorough search does it.
const RUNS: [u64; 2] = [8, 16];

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

/// Reason for a bot that looks for walls.
const CLOSE: &str = "it turns around when a wall is close to its side in Aimbeast, not when the wall has stopped it";

/// Reason for a bot that does not.
const BLIND: &str =
    "walls do not turn it around in Aimbeast, because it moves about more like before without that";

/// Reason for a movement profile with which a wall only stops the bot of the source.
const ALSO: &str =
    "it also turns around when a wall is close, like with the other movement profiles of the bot";

/// Reason for a bot with other times.
const REAL_TIMES: &str = "it turns around by itself while it is slow, or at walls, so its times to the left and right are those that it really has then";

/// Reason for a bot that walls throw back in the source.
const STOPPED: &str = "walls only stop it in the air, where they throw it back in the source, so it turns around there";

/// Reason for a bot that others push to the side in the source.
const NOT_PUSHED: &str = "no other bot pushes it to the side in Aimbeast, so how close it gets to walls is chosen so that it moves about like with the pushes";

/// Reason for a bot that gains its speed faster because of that.
const STRONGER: &str = "its control in the air is stronger, so that it leaves walls about as fast as if they threw it back";

/// Reason for a bot that is faster because of that.
const FASTER: &str = "it is faster, because those pushes often give it a higher speed than its own one in the source";

/// What has been found so far.
static FOUND: Memory<Settings> = Memory::new();

/// Returns how close a wall has to be until a bot turns away from it: at its sides, and ahead and back.
pub(super) fn ranges(bot: &Profile) -> [f64; 2] {
    let get = |key: &str, usual: f64| bot.value(key).map_or(usual, |_| bot.number(key));
    let share = if bot.flag("DisableWallDetection?") {
        0.0
    } else {
        get(SHARE, USUAL_SHARE).min(1.0)
    };
    [SIDES, ENDS].map(|keys| {
        let ranges = keys.map(|key| get(key, USUAL_RANGE));
        ranges[0].max(ranges[1]) * share
    })
}

/// Returns when a bot turns around at walls, if it does.
pub(super) fn read(bot: &Profile) -> Option<WallTurn> {
    let [sides, ends] = ranges(bot);
    (sides.max(ends) > 0.0).then(|| WallTurn {
        delay: Range::new(DELAY, DELAY),
        speed: None,
        gap: sides.max(ends),
        ahead: ends > 0.0,
    })
}

/// How a new bot turns around between left and right.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Settings {
    /// How many times stronger its control in the air is.
    strength: f64,
    /// How many times faster it is.
    speed: f64,
    /// How close a wall has to be until the bot turns away from it: at its sides, and ahead and back.
    ranges: [f64; 2],
    /// The times of its movement profiles, if they are not their own ones.
    sideways: [Option<Swing>; PROFILES.len()],
}

/// How a new bot turns around.
#[derive(Debug)]
pub(in crate::games::aimbeast) struct NewTurns {
    /// When the one of the source does that at walls.
    walls: Option<WallTurn>,
    /// Whether walls throw that one back.
    is_thrown: bool,
    /// Whether other bots push that one to the side.
    is_pushed: bool,
    /// How far it looks for walls if nothing better is found.
    range: f64,
    /// Whether that one soon is on the other side than its first direction says, for each movement profile.
    begins_opposite: Vec<bool>,
    /// The bot in its room, if something better than the formula can be found.
    target: Option<Target>,
}

impl NewTurns {
    /// Returns the turns for a bot with some movement profiles, one of which it uses most. Its room is
    /// only there if it is known.
    pub fn new(
        name: &str,
        bot: &Bot,
        patterns: &[&Pattern],
        main: usize,
        room: Option<&Room>,
        effort: Effort,
    ) -> Self {
        let room = room.filter(|_| effort != Effort::Quick);
        let walls = patterns.get(main).and_then(|pattern| pattern.walls);
        let walker = |pattern: &&Pattern| {
            let is_late = pattern.walls.is_none_or(|walls| walls.gap == 0.0);
            let walker = Walker::new(name, bot, pattern, room?);
            walker.filter(|_| is_late)
        };
        let radius = bot.character.hitbox.radius;
        let range = walls.map_or(0.0, |_| RANGE * radius);
        let is_thrown = is_thrown_back(bot);
        let strengths = if is_thrown {
            &STRENGTHS[..]
        } else {
            &STRENGTHS[..1]
        };
        let is_wide = is_thrown || effort == Effort::Thorough;
        let wider = if is_wide { &WIDE[..] } else { &[] };
        let is_pushed = room.is_some_and(|room| room.pushers.push_aside());
        let usual = [RANGE * radius];
        let usual = usual.iter().chain(&OTHERS).chain(wider);
        let sides = match walls {
            _ if is_pushed => PUSHED.to_vec(),
            None if !is_thrown => vec![0.0],
            _ => usual.copied().collect(),
        };
        let moves_ahead = patterns.get(main).is_some_and(|it| it.forward.is_some());
        let ends = if is_pushed && moves_ahead {
            &PUSHED[..]
        } else {
            &PUSHED[..1]
        };
        let speeds = if is_pushed { &SPEEDS[1..] } else { &[] };
        let strengths = strengths.iter().map(|strength| (*strength, 1.0));
        let gaits = strengths.chain(speeds.iter().map(|speed| (1.0, *speed)));
        let gaits = gaits.map(|(strength, speed)| Gait::new(bot, strength, speed));
        let runs = RUNS[usize::from(effort == Effort::Thorough)];
        let walkers: Vec<_> = patterns.iter().map(walker).collect();
        let pairs = patterns.iter().zip(&walkers);
        let begins = pairs.map(|(pattern, walker)| {
            let is_slow = pattern.walls.is_some_and(|walls| walls.speed.is_some());
            let start = pattern.first.sideways.filter(|_| is_slow);
            let found = walker.as_ref().zip(start);
            found.is_some_and(|(walker, start)| walker.begins_opposite(start))
        });
        let begins_opposite = begins.collect();
        let has_target = walkers.iter().any(Option::is_some);
        let judged = room.filter(|_| has_target);
        let target = has_target.then(|| Target {
            walkers,
            judges: judged.map_or(Vec::new(), |room| Judge::all(name, bot, patterns, room)),
            main,
            gaits: gaits.collect(),
            sides,
            ends: ends.to_vec(),
            distance: None,
            in_turn: is_pushed,
            runs,
        });
        Self {
            walls,
            is_thrown,
            is_pushed,
            range,
            begins_opposite,
            target,
        }
    }

    /// Lets the bot keep a distance to the player while it is judged.
    pub fn keep(&mut self, distance: Option<NewDistance>) {
        if let Some(target) = &mut self.target {
            target.distance = distance;
        }
    }

    /// Returns the search for something better, if there is one.
    pub fn search(self) -> Option<Search> {
        let target = self.target?;
        Some(Search {
            key: target.key(),
            run: Box::new(move || _ = target.find()),
        })
    }

    /// Returns how the bot turns around.
    pub fn settle(&self) -> Turns {
        let usual = Settings {
            strength: 1.0,
            speed: 1.0,
            ranges: [self.range, 0.0],
            sideways: [None; PROFILES.len()],
        };
        let settings = self.target.as_ref().map_or(usual, Target::find);
        Turns {
            walls: self.walls,
            is_thrown: self.is_thrown,
            is_pushed: self.is_pushed,
            begins_opposite: self.begins_opposite.clone(),
            settings,
        }
    }
}

/// How a bot turns around.
#[derive(Debug)]
pub(in crate::games::aimbeast) struct Turns {
    /// When the one of the source does that at walls.
    walls: Option<WallTurn>,
    /// Whether walls throw that one back.
    is_thrown: bool,
    /// Whether other bots push that one to the side.
    is_pushed: bool,
    /// Whether that one soon is on the other side than its first direction says, for each movement profile.
    begins_opposite: Vec<bool>,
    /// The settings for one that does it at the wall.
    settings: Settings,
}

impl Turns {
    /// Tells whether the bot looks for walls at its sides, ahead or back.
    pub fn looks(&self) -> bool {
        let gap = self.walls.map_or(0.0, |walls| walls.gap);
        let [range, ahead] = self.settings.ranges;
        gap.max(range).max(ahead) > 0.0
    }

    /// Returns the records of the bot. One that keeps a distance has to look for walls for that, but
    /// maybe finds none at its sides. One that flies up and down has to look for floors and ceilings,
    /// because nothing else stops it there (docs/porting-followup.md, C-076).
    pub fn records(&self, has_to_look: bool) -> Vec<NamedValue> {
        let ([range, ahead], share) = match self.walls {
            Some(WallTurn { gap, ahead, .. }) if gap > 0.0 => {
                let range = gap / USUAL_SHARE;
                ([range, if ahead { range } else { 0.0 }], USUAL_SHARE)
            }
            _ => (self.settings.ranges, WHOLE),
        };
        let looks = has_to_look || range.max(ahead) > 0.0;
        let mut records = vec![("DisableWallDetection?", Value::Bool(!looks))];
        if looks && (range, ahead) != (USUAL_RANGE, USUAL_RANGE) {
            records.extend(SIDES.map(|key| (key, number(range))));
            records.extend(ENDS.map(|key| (key, number(ahead))));
            records.push((SHARE, number(share)));
        }
        records
    }

    /// Returns what is different for the whole bot because walls do not throw it back, and others do not
    /// push it.
    pub fn losses_of_speed(&self) -> impl Iterator<Item = &'static str> {
        let is_stronger = self.settings.strength > 1.0;
        let found = [
            (self.is_thrown, STOPPED),
            (is_stronger, STRONGER),
            (self.is_pushed, NOT_PUSHED),
            (self.settings.speed > 1.0, FASTER),
        ];
        let found = found.into_iter();
        found.filter_map(|(is_lost, reason)| is_lost.then_some(reason))
    }

    /// Returns how many times stronger the control of the bot in the air is.
    pub fn strength(&self) -> f64 {
        self.settings.strength
    }

    /// Returns how many times faster the bot is.
    pub fn speed(&self) -> f64 {
        self.settings.speed
    }

    /// Returns the own movement of a movement profile to the sides.
    pub fn sideways(&self, index: usize, pattern: &Pattern) -> Option<Swing> {
        self.settings.sideways[index].or(pattern.sideways)
    }

    /// Returns the first directions of a movement profile that lead the bot to the same side.
    pub fn first(&self, index: usize, first: First) -> First {
        let is_opposite = self.begins_opposite[index];
        let turned = |start: Start| Start {
            half: start.half.opposite(),
            ..start
        };
        First {
            sideways: match first.sideways {
                Some(start) if is_opposite => Some(turned(start)),
                sideways => sideways,
            },
            ..first
        }
    }

    /// Returns what is different for a movement profile.
    pub fn losses(&self, index: usize, pattern: &Pattern) -> Vec<&'static str> {
        let is_early = self.walls.is_some_and(|walls| walls.gap > 0.0);
        let looks = is_early || self.settings.ranges[0] > 0.0;
        let at_walls = match pattern.walls {
            None => looks.then_some(ALSO),
            Some(walls) if walls.gap > 0.0 => None,
            Some(_) => Some(if looks { CLOSE } else { BLIND }),
        };
        let times = self.settings.sideways[index].map(|_| REAL_TIMES);
        at_walls.into_iter().chain(times).collect()
    }
}

/// One way in which a new bot may move about.
#[derive(Debug)]
struct Gait {
    /// How many times stronger its control in the air is.
    strength: f64,
    /// How many times faster it is.
    speed: f64,
    /// How it moves with both.
    movement: Movement,
}

impl Gait {
    /// Returns how a new bot for one of the source moves.
    fn new(bot: &Bot, strength: f64, speed: f64) -> Self {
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

/// A bot that turns around at walls, or because it is slow. This is all that its settings depend on.
#[derive(Debug)]
struct Target {
    /// The bot with each of its movement profiles, if it turns around with it.
    walkers: Vec<Option<Walker>>,
    /// The judges for each of them, if there are any.
    judges: Vec<Judge>,
    /// The one that it uses most.
    main: usize,
    /// How it may move. The first one is its own way.
    gaits: Vec<Gait>,
    /// How far it may look for walls at its sides.
    sides: Vec<f64>,
    /// How far it may look ahead and back.
    ends: Vec<f64>,
    /// The distance that the new bot keeps, if it keeps one.
    distance: Option<NewDistance>,
    /// Whether these are chosen one after the other, because there are too many combinations.
    in_turn: bool,
    /// Number of runs with which settings are compared.
    runs: u64,
}

impl Target {
    /// Returns everything that the result depends on.
    fn key(&self) -> String {
        format!("{self:?}")
    }

    /// Returns the settings that let the bot move most like in the source.
    fn find(&self) -> Settings {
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
        let sweep = self.distance.as_ref()?.settle(&mut Vec::new());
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
fn closest(gaps: &[f64]) -> usize {
    let places = 0..gaps.len();
    let best = places.min_by(|one, other| gaps[*one].total_cmp(&gaps[*other]));
    let better = best.filter(|best| gaps[0] - gaps[*best] >= OVERRULED);
    better.unwrap_or(0)
}

/// Tells whether walls throw a bot back because it is in the air while it moves.
fn is_thrown_back(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    movement.bounces && movement.speed > 0.0 && (movement.flight.is_some() || is_in_air(bot))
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

/// The rule of a bot in Aimbeast that turns around each time that a wall is close.
#[derive(Debug)]
pub(super) struct Looking {
    /// How close a wall has to be.
    range: f64,
    /// On which sides one is.
    is_close: [bool; 2],
    /// When the bot looks again on each side.
    gates: [f64; 2],
    /// When the bot turns away from each side, if it is about to do that.
    pending: [f64; 2],
}

impl Looking {
    /// Returns the rule for a range.
    pub fn new(range: f64) -> Self {
        Self {
            range,
            is_close: [false; 2],
            gates: [0.0; 2],
            pending: [f64::INFINITY; 2],
        }
    }

    /// Returns the side to which the bot turns now because of the walls that are close.
    fn look(&mut self, now: f64) -> Option<Side> {
        let mut turn = None;
        for (index, side) in Side::ALL.into_iter().enumerate() {
            if self.is_close[index] && now >= self.gates[index] {
                self.pending[index] = now + DELAY;
                self.gates[index] = now + 2.0 * DELAY;
            }
            if now >= self.pending[index] {
                self.pending[index] = f64::INFINITY;
                turn = Some(side.opposite());
            }
        }
        turn
    }
}

impl Rule for Looking {
    const IS_PUSHED: bool = false;

    const DURING_PAUSES: bool = false;

    fn reach(&self) -> f64 {
        self.range
    }

    fn turned(&mut self, _: f64) {}

    fn allows(&self, side: Side) -> bool {
        !self.is_close[side as usize]
    }

    fn turn(&mut self, view: &View, _: &mut Dice) -> Option<Side> {
        self.is_close = Side::ALL.map(|side| view.gap(side, self.range).is_some());
        self.look(view.now)
    }
}

#[cfg(test)]
mod tests {
    use super::{Looking, WHOLE, closest, is_thrown_back};
    use crate::distances::FRAME;
    use crate::heights::pushed::samples::sphere;
    use crate::model::profiles::{Bot, Pattern};
    use crate::model::solid::{Shape, Solid, Surface};
    use crate::model::space::{Point, Rotation};
    use crate::model::{BotKind, Sourced};
    use crate::obstacles::Obstacles;
    use crate::recorded::{Finding, Table};
    use crate::samples::{map, runner};
    use crate::walls::{Rule, Side};
    use crate::zones::actor::{Actor, Height, Manner, Role};

    /// Seconds between two looks in the recorded table.
    const STEP: f64 = 0.01;

    /// How much earlier or later a turn can be in the table. A bot looks again and again while a wall is
    /// close, and each time can be a step later.
    const LATE: f64 = 0.045;

    /// A bot turns around as far from a wall as it looks, also if that is far.
    #[test]
    fn bots_turn_around_at_their_range() {
        let mut room = map(&[]);
        room.solids.push(Solid {
            shape: Shape::Box,
            position: Point::new(2550.0, 0.0, 500.0),
            rotation: Rotation::default(),
            size: Point::new(100.0, 5000.0, 1000.0),
            surface: Surface::Wall,
        });
        let kind = BotKind {
            name: "Bot".to_owned(),
            weight: 1.0,
            profile: Some(Sourced::unsourced(runner())),
        };
        let obstacles = Obstacles::of(&room);
        let role = Role::new(&kind, &[], &room, &obstacles).expect("there is a place for it");
        for range in [200.0, 1000.0] {
            let manners = |_: &Bot, _: Option<&Pattern>| Manner {
                turns: [0.0, range].map(Looking::new),
                height: Height::Stopped,
                sweep: None,
                growth: None,
            };
            let mut actor = Actor::new(&role, 1, &manners, false);
            let places = (0..240).map(|frame| {
                actor.step(f64::from(frame) * FRAME);
                actor.middle().x
            });
            let nearest = 2500.0 - 50.0 - places.fold(0.0, f64::max);
            assert!((nearest - range).abs() < 90.0, "{range} {nearest}");
        }
    }

    /// The columns with the range and with the share of it.
    const SETTINGS: [&str; 2] = [
        "Wall Detection Range of each side",
        "Wall Detection Horizontal Force Swap Threshold",
    ];

    /// Returns the numbers and what belongs to them in a cell such as `0:30 6:30`.
    fn pairs(cell: &str) -> Vec<(f64, &str)> {
        let pairs = cell.split(' ').filter_map(|pair| pair.split_once(':'));
        let pairs = pairs.map(|(time, rest)| (time.parse().expect("it is a time"), rest));
        pairs.collect()
    }

    /// Returns the distance from the wall at a time, which changes evenly between some times.
    fn distance_at(now: f64, path: &[(f64, f64)]) -> f64 {
        let part = path.windows(2).find(|pair| now <= pair[1].0);
        let [(start, from), (end, to)] = part.map_or([path[0]; 2], |pair| [pair[0], pair[1]]);
        from + (to - from) * ((now - start) / (end - start).max(STEP))
    }

    /// Returns when a bot begins to move to which side, while its distance from a wall changes. It moves
    /// for 0.6 s to the left and for 0.8 s to the right.
    fn turns(range: f64, wall: Side, path: &[(f64, f64)]) -> Vec<(f64, Side)> {
        let mut rule = Looking::new(range);
        let time = |side| if side == Side::Left { 0.6 } else { 0.8 };
        let mut turns = vec![(0.0, Side::Left)];
        let (mut side, mut until) = (Side::Left, time(Side::Left));
        for step in 1..600 {
            let now = f64::from(step) * STEP;
            rule.is_close[wall as usize] = distance_at(now, path) < range;
            let is_over = now >= until;
            let own = [side, side.opposite()][usize::from(rule.allows(side.opposite()))];
            if let Some(next) = rule.look(now).or(is_over.then_some(own)) {
                (side, until) = (next, now + time(next));
            }
            if turns.last().is_some_and(|(_, last)| *last != side) {
                turns.push((now, side));
            }
        }
        turns
    }

    /// The first choice stays unless another one is much closer.
    #[test]
    fn clear_mistakes_are_overruled() {
        for (gaps, expected) in [
            (&[0.5, 0.4, 0.35][..], 0),
            (&[0.5, 0.25, 0.2], 2),
            (&[f64::INFINITY, 0.3], 1),
            (&[0.1], 0),
            (&[], 0),
        ] {
            assert_eq!(closest(gaps), expected, "{gaps:?}");
        }
    }

    /// Only bots in the air are thrown back by walls.
    #[test]
    fn only_bots_in_the_air_bounce() {
        let mut bot = sphere();
        let movement = &mut bot.character.movement;
        (movement.speed, movement.gravity, movement.flight) = (500.0, 1.0, None);
        bot.character.knockback = 0.0;
        for pattern in &mut bot.patterns {
            pattern.value.jumps = None;
        }
        assert!(!is_thrown_back(&bot));
        bot.character.movement.bounces = true;
        assert!(!is_thrown_back(&bot), "it walks");
        bot.character.movement.gravity = 0.0;
        assert!(is_thrown_back(&bot));
        bot.character.movement.speed = 0.0;
        assert!(!is_thrown_back(&bot), "it is still");
    }

    /// A bot in Aimbeast turns around at the same times near a wall.
    #[test]
    fn bots_turn_at_walls_like_in_the_game() {
        Table::read("aimbeast/walls").check(&[], 24, |row| {
            let [range, share] = SETTINGS.map(|column| row.number(column));
            if share != WHOLE {
                return Finding::NoRule;
            }
            let side = |name| match name {
                "Left" | "Back" => Side::Left,
                _ => Side::Right,
            };
            let path = pairs(row.text("distances"));
            let path = path.iter().map(|(time, distance)| {
                let distance = distance.parse().expect("it is a distance");
                (*time, distance)
            });
            let path: Vec<_> = path.collect();
            let found = turns(range, side(row.text("side")), &path);
            let recorded = pairs(row.text("changes of its way"));
            let is_same = found.len() == recorded.len();
            let mut pairs = found.iter().zip(&recorded);
            if is_same
                && pairs
                    .all(|(one, other)| one.1 == side(other.1) && (one.0 - other.0).abs() < LATE)
            {
                Finding::Same
            } else {
                Finding::Different(format!("{found:?}"))
            }
        });
    }
}
