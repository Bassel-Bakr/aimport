//! Writes and reads how a bot turns around at walls.
//!
//! A bot of Aimbeast looks for walls in four directions. While one is close, the bot turns away from it
//! again and again, and does not turn to it by its own times. One of the source may wait until the wall
//! has made it slow, or turn around because it is slow without a wall. A range to look for walls and
//! other times between its turns let the new bot move about like that. Some of them are tried, and the
//! best ones are taken (docs/porting-followup.md, C-039).

use super::{NamedValue, PROFILES, number};
use crate::convert::Effort;
use crate::games::Search;
use crate::games::aimbeast::files::Profile;
use crate::games::aimbeast::format::Value;
use crate::heights::dice::Dice;
use crate::heights::memory::Memory;
use crate::model::map::{Map, Obstacles};
use crate::model::profiles::{Bot, Pattern, Range, Swing, WallTurn};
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

/// Another range that is tried, which is the one that a bot has by itself.
const FAR: f64 = USUAL_RANGE * USUAL_SHARE;

/// Time in seconds from the moment in which the bot sees a wall until it turns around, and from there
/// until it looks again.
const DELAY: f64 = 0.05;

/// Number of runs with which settings are compared, and with which a thorough search does it.
const RUNS: [u64; 2] = [8, 16];

/// How much smaller the gap has to be with other times than with the own ones of the bot, so that chance
/// does not decide about them.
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
    /// How far it may look for walls, with the usual range first.
    ranges: [f64; 3],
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
            let is_late = pattern.walls.is_some_and(|walls| walls.gap == 0.0);
            let walker = Walker::new(name, bot, pattern, map, obstacles);
            walker.filter(|_| is_late)
        };
        let radius = bot.character.hitbox.radius;
        let ranges = walls.map_or([0.0; 3], |_| [RANGE * radius, 0.0, FAR]);
        let runs = RUNS[usize::from(effort == Effort::Thorough)];
        let walkers: Vec<_> = patterns.iter().map(walker).collect();
        let target = walkers.iter().any(Option::is_some).then_some(Target {
            walkers,
            main,
            ranges,
            runs,
        });
        Self {
            walls,
            ranges,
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
    pub(super) fn settle(&self) -> Turns {
        let usual = Settings {
            range: self.ranges[0],
            sideways: [None; PROFILES.len()],
        };
        let settings = self.target.as_ref().map_or(usual, Target::find);
        Turns {
            walls: self.walls,
            settings,
        }
    }
}

/// How a bot turns around.
#[derive(Debug)]
pub(super) struct Turns {
    /// When the one of the source does that at walls.
    walls: Option<WallTurn>,
    /// The settings for one that does it at the wall.
    settings: Settings,
}

impl Turns {
    /// Returns the records of the bot. One that keeps a distance has to look for walls for that, but
    /// maybe finds none.
    pub fn records(&self, keeps_distance: bool) -> Vec<NamedValue> {
        let (range, ahead, share) = match self.walls {
            None => (0.0, 0.0, WHOLE),
            Some(WallTurn { gap, ahead, .. }) if gap > 0.0 => {
                let range = gap / USUAL_SHARE;
                (range, if ahead { range } else { 0.0 }, USUAL_SHARE)
            }
            Some(_) => (self.settings.range, 0.0, WHOLE),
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

    /// Returns the own movement of a movement profile to the sides.
    pub fn sideways(&self, index: usize, pattern: &Pattern) -> Option<Swing> {
        self.settings.sideways[index].or(pattern.sideways)
    }

    /// Returns what is different for a movement profile.
    pub fn losses(&self, index: usize, pattern: &Pattern) -> Vec<&'static str> {
        let looks = self
            .walls
            .is_some_and(|walls| walls.gap > 0.0 || self.settings.range > 0.0);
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
    /// How far it may look for walls.
    ranges: [f64; 3],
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

    /// Chooses the range with the movement profile that the bot uses most, and then the times of each.
    fn tune(&self) -> Settings {
        let main = self.walkers[self.main].as_ref();
        let found = main.and_then(|walker| self.best(walker, &self.ranges));
        let range = found.map_or(self.ranges[0], |(range, _)| range);
        let times = in_parallel(&self.walkers, |walker| {
            self.best(walker.as_ref()?, &[range])?.1
        });
        let mut sideways = [None; PROFILES.len()];
        for (new, times) in sideways.iter_mut().zip(times) {
            *new = times;
        }
        Settings { range, sideways }
    }

    /// Compares some ranges for a bot, each with its own times and with those that it really has. Returns
    /// the best range with the times if they are not its own ones, or nothing if the bot does not move.
    fn best(&self, walker: &Walker, ranges: &[f64]) -> Option<(f64, Option<Swing>)> {
        let course = Course::new(walker, 0..self.runs)?;
        let all = ranges.iter().flat_map(|range| {
            let times = [None, Some(course.times())];
            times.map(|sideways| (*range, sideways))
        });
        let gap = |(range, sideways): (f64, Option<Swing>)| {
            let times = sideways.unwrap_or(*walker.sideways());
            let gap = course.gap(&times, || Looking::new(range));
            gap + sideways.map_or(0.0, |_| CLEARLY)
        };
        let gaps = all.map(|settings| (settings, gap(settings)));
        let best = gaps.min_by(|(_, one), (_, other)| one.total_cmp(other));
        best.map(|(settings, _)| settings)
    }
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
    use super::{Looking, WHOLE};
    use crate::games::recorded::{Finding, Table};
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
