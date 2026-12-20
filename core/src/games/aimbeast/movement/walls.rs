//! Writes and reads how a bot turns around at walls.
//!
//! A bot of Aimbeast looks for walls in four directions. While one is close, the bot turns away from it
//! again and again, and does not turn to it by its own times. One of the source may wait until the wall
//! has made it slow, or turn around because it is slow without a wall. A range to look for walls and
//! other times between its turns let the new bot move about like that. Some of them are tried, and the
//! best ones are taken (docs/porting-followup.md, C-039).
//!
//! Walls of the source may also throw back a bot in the air. The new one has to gain its speed again
//! there, which a stronger control in the air makes faster (C-042).

use super::{NamedValue, PROFILES, number};
use crate::convert::Effort;
use crate::games::Search;
use crate::games::aimbeast::drag::{Steering, is_in_air};
use crate::games::aimbeast::files::Profile;
use crate::games::aimbeast::format::Value;
use crate::heights::dice::Dice;
use crate::heights::memory::Memory;
use crate::model::map::{Map, Obstacles};
use crate::model::profiles::{Bot, Movement, Pattern, Range, Swing, WallTurn};
use crate::parallel::in_parallel;
use crate::walls::{Course, Rule, Side, View, Walker};

/// How far a bot looks to its left and its right.
const SIDES: [&str; 2] = ["Left Wall Detection Range", "Right Wall Detection Range"];

/// How far it looks ahead and back.
const ENDS: [&str; 2] = ["Forward Wall Detection Range", "Back Wall Detection Range"];

/// The share of these ranges in which a wall turns the bot around even if its time is not over.
const SHARE: &str = "Wall Detection Horizontal Force Swap Threshold";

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

/// How many times stronger its control in the air can be.
const STRENGTHS: [f64; 4] = [1.0, 2.0, 4.0, 12.0];

/// Time in seconds from the moment in which the bot sees a wall until it turns around, and from there
/// until it looks again.
const DELAY: f64 = 0.05;

/// Number of runs with which settings are compared, and with which a thorough search does it.
const RUNS: [u64; 2] = [8, 16];

/// How many choices are compared again if there are more of them, so that chance does not decide.
const FINALISTS: usize = 10;

/// How many times more runs there are up to the end of the second comparison.
const LONGER: u64 = 5;

/// How much smaller the gap has to be with other times or a stronger control in the air than with the own
/// ones of the bot, so that chance does not decide about them.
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

/// Reason for a bot that gains its speed faster because of that.
const STRONGER: &str = "its control in the air is stronger, so that it leaves walls about as fast as if they threw it back";

/// What has been found so far.
static FOUND: Memory<Settings> = Memory::new();

/// Returns when a bot turns around at walls, if it does.
pub(super) fn read(bot: &Profile) -> Option<WallTurn> {
    let get = |key: &str, usual: f64| bot.value(key).map_or(usual, |_| bot.number(key));
    let [sides, ends] = [SIDES, ENDS].map(|keys| {
        let ranges = keys.map(|key| get(key, USUAL_RANGE));
        ranges[0].max(ranges[1])
    });
    let looks = !bot.flag("DisableWallDetection?") && sides.max(ends) > 0.0;
    looks.then(|| WallTurn {
        delay: Range::new(DELAY, DELAY),
        speed: None,
        gap: sides.max(ends) * get(SHARE, USUAL_SHARE).min(1.0),
        ahead: ends > 0.0,
    })
}

/// How a new bot turns around between left and right.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Settings {
    /// How many times stronger its control in the air is.
    strength: f64,
    /// How close a wall has to be until the bot turns away from it.
    range: f64,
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
    /// How far it looks for walls if nothing better is found.
    range: f64,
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
        room: Option<(&Map, &Obstacles)>,
        effort: Effort,
    ) -> Self {
        let walls = patterns.get(main).and_then(|pattern| pattern.walls);
        let walker = |pattern: &&Pattern| {
            let (map, obstacles) = room.filter(|_| effort != Effort::Quick)?;
            let is_late = pattern.walls.is_none_or(|walls| walls.gap == 0.0);
            let walker = Walker::new(name, bot, pattern, map, obstacles);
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
        let ranges = match walls {
            None if !is_thrown => vec![0.0],
            _ => [RANGE * radius]
                .iter()
                .chain(&OTHERS)
                .chain(wider)
                .copied()
                .collect(),
        };
        let movements = strengths.iter().map(|strength| {
            let movement = &bot.character.movement;
            (
                *strength,
                Steering::of_bot(bot, *strength).applied(movement),
            )
        });
        let runs = RUNS[usize::from(effort == Effort::Thorough)];
        let walkers: Vec<_> = patterns.iter().map(walker).collect();
        let target = walkers.iter().any(Option::is_some).then_some(Target {
            walkers,
            main,
            movements: movements.collect(),
            ranges,
            runs,
        });
        Self {
            walls,
            is_thrown,
            range,
            target,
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
            range: self.range,
            sideways: [None; PROFILES.len()],
        };
        let settings = self.target.as_ref().map_or(usual, Target::find);
        Turns {
            walls: self.walls,
            is_thrown: self.is_thrown,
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
    /// The settings for one that does it at the wall.
    settings: Settings,
}

impl Turns {
    /// Returns the records of the bot. One that keeps a distance has to look for walls for that, but
    /// maybe finds none.
    pub fn records(&self, keeps_distance: bool) -> Vec<NamedValue> {
        let (range, ahead, share) = match self.walls {
            Some(WallTurn { gap, ahead, .. }) if gap > 0.0 => {
                let range = gap / USUAL_SHARE;
                (range, if ahead { range } else { 0.0 }, USUAL_SHARE)
            }
            _ => (self.settings.range, 0.0, WHOLE),
        };
        let looks = keeps_distance || range > 0.0;
        let mut records = vec![("DisableWallDetection?", Value::Bool(!looks))];
        if looks && (range, ahead) != (USUAL_RANGE, USUAL_RANGE) {
            records.extend(SIDES.map(|key| (key, number(range))));
            records.extend(ENDS.map(|key| (key, number(ahead))));
            records.push((SHARE, number(share)));
        }
        records
    }

    /// Returns what is different for the whole bot because walls do not throw it back.
    pub fn losses_in_air(&self) -> impl Iterator<Item = &'static str> {
        let is_stronger = self.settings.strength > 1.0;
        let found = [(self.is_thrown, STOPPED), (is_stronger, STRONGER)];
        let found = found.into_iter();
        found.filter_map(|(is_lost, reason)| is_lost.then_some(reason))
    }

    /// Returns how many times stronger the control of the bot in the air is.
    pub fn strength(&self) -> f64 {
        self.settings.strength
    }

    /// Returns the own movement of a movement profile to the sides.
    pub fn sideways(&self, index: usize, pattern: &Pattern) -> Option<Swing> {
        self.settings.sideways[index].or(pattern.sideways)
    }

    /// Returns what is different for a movement profile.
    pub fn losses(&self, index: usize, pattern: &Pattern) -> Vec<&'static str> {
        let is_early = self.walls.is_some_and(|walls| walls.gap > 0.0);
        let looks = is_early || self.settings.range > 0.0;
        let at_walls = match pattern.walls {
            None => looks.then_some(ALSO),
            Some(walls) if walls.gap > 0.0 => None,
            Some(_) => Some(if looks { CLOSE } else { BLIND }),
        };
        let times = self.settings.sideways[index].map(|_| REAL_TIMES);
        at_walls.into_iter().chain(times).collect()
    }
}

/// A bot that turns around at walls, or because it is slow. This is all that its settings depend on.
#[derive(Debug)]
struct Target {
    /// The bot with each of its movement profiles, if it turns around with it.
    walkers: Vec<Option<Walker>>,
    /// The one that it uses most.
    main: usize,
    /// How it moves with each strength that it can have in the air.
    movements: Vec<(f64, Movement)>,
    /// How far it may look for walls.
    ranges: Vec<f64>,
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

    /// Chooses the range and the strength with the movement profile that the bot uses most, and then the
    /// times of each.
    fn tune(&self) -> Settings {
        let main = self.walkers[self.main].as_ref();
        let found = main.and_then(|walker| self.best(walker, &self.movements, &self.ranges));
        let (index, range) = found.map_or((0, self.ranges[0]), |it| (it.movement, it.range));
        let movement = &self.movements[index..=index];
        let times = in_parallel(&self.walkers, |walker| {
            self.best(walker.as_ref()?, movement, &[range])?.sideways
        });
        let mut sideways = [None; PROFILES.len()];
        for (new, times) in sideways.iter_mut().zip(times) {
            *new = times;
        }
        Settings {
            strength: movement[0].0,
            range,
            sideways,
        }
    }

    /// Compares some ways to move and ranges for a bot, each with its own times and with those that it
    /// really has. Returns the best of them, or nothing if the bot does not move.
    fn best(
        &self,
        walker: &Walker,
        movements: &[(f64, Movement)],
        ranges: &[f64],
    ) -> Option<Choice> {
        let course = Course::new(walker, 0..self.runs)?;
        let all = (0..movements.len()).flat_map(|movement| {
            let times = [None, Some(course.times())];
            let choice = move |(range, sideways): (&f64, _)| Choice {
                movement,
                range: *range,
                sideways,
            };
            let pairs = ranges
                .iter()
                .flat_map(move |range| times.map(|it| (range, it)));
            pairs.map(choice)
        });
        let mut ranked = ranked(&course, walker, movements, all.collect());
        if ranked.len() > FINALISTS {
            ranked.truncate(FINALISTS);
            let longer = Course::new(walker, self.runs..self.runs * LONGER)?;
            ranked = self::ranked(&longer, walker, movements, ranked);
        }
        ranked.first().copied()
    }
}

/// Tells whether walls throw a bot back because it is in the air while it moves.
fn is_thrown_back(bot: &Bot) -> bool {
    let movement = &bot.character.movement;
    movement.bounces && movement.speed > 0.0 && (movement.flight.is_some() || is_in_air(bot))
}

/// One way in which a new bot can move.
#[derive(Debug, Clone, Copy)]
struct Choice {
    /// The number of its movement.
    movement: usize,
    /// How close a wall has to be until it turns away from it.
    range: f64,
    /// Its times, if they are not its own ones.
    sideways: Option<Swing>,
}

/// Returns some choices for a bot, with the one first that is most like its own runs.
fn ranked(
    course: &Course,
    walker: &Walker,
    movements: &[(f64, Movement)],
    choices: Vec<Choice>,
) -> Vec<Choice> {
    let gaps = in_parallel(&choices, |choice| {
        let times = choice.sideways.unwrap_or(*walker.sideways());
        let movement = &movements[choice.movement].1;
        let gap = course.gap(movement, &times, || Looking::new(choice.range));
        let changes = [choice.sideways.is_some(), choice.movement > 0];
        gap + changes
            .map(|is_changed| f64::from(is_changed) * CLEARLY)
            .iter()
            .sum::<f64>()
    });
    let mut pairs: Vec<_> = choices.into_iter().zip(gaps).collect();
    pairs.sort_by(|(_, one), (_, other)| one.total_cmp(other));
    pairs.into_iter().map(|(choice, _)| choice).collect()
}

/// The rule of a bot in Aimbeast that turns around each time that a wall is close.
#[derive(Debug)]
struct Looking {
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
    fn new(range: f64) -> Self {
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
    use super::{Looking, WHOLE, is_thrown_back};
    use crate::games::recorded::{Finding, Table};
    use crate::heights::pushed::samples::sphere;
    use crate::walls::{Rule, Side};

    /// Seconds between two looks in the recorded table.
    const STEP: f64 = 0.01;

    /// How much earlier or later a turn can be in the table. A bot looks again and again while a wall is
    /// close, and each time can be a step later.
    const LATE: f64 = 0.045;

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
