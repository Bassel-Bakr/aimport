//! Lets bots of a copy follow a path (docs/builder.md).

#[cfg(test)]
mod tests;

use crate::AIMBEAST;
use std::sync::{Mutex, PoisonError};

use crate::common::bodies::player_eyes;
use crate::common::pads::TrackPad;
use crate::common::rides::Ride;
use crate::editing::items::{Items, Laid};
use crate::editing::lists::BOTS;
use crate::editing::marks::Marks;
use crate::editing::{Stored, is_used_map};
use crate::file::files::Purpose;
use crate::file::format::{Container, Record, Value};
use crate::file::parts::number;
use crate::file::schema::BOT;
use crate::path::gates::turn;
use crate::path::{rides, write as tracks};
use crate::read::read;
use crate::spawn::waves;
use crate::write::bots::life;
use contracts::report::Report;
use contracts::scenario::map::Path;
use contracts::scenario::{Scenario, Sourced};
use contracts::trainer::{FileName, FindFile};
use geometry::space::{Point, bounds, off_line};

/// A scenario with a path, and what a track of launch pads makes of it, if it can have one.
type Known = (Scenario, Option<(Scenario, Vec<TrackPad>)>);

/// The last tracks. A copy is built again for each change, and the search for a track takes seconds.
static LAST: Mutex<Vec<Known>> = Mutex::new(Vec::new());

/// The list with the group of spawn points of each bot.
const GROUPS: &str = "BotsGroups";

/// The switch for spawn points that are used in their order.
const ORDERED: &str = "SpawnInOrderID?";

/// What each event of a bot does, with the setting that says how often.
const EVENTS: [[&str; 2]; 5] = [
    ["EventTriggered_1", "EventChance_1"],
    ["EventTriggered_2", "EventChance_2"],
    ["EventTriggered_3", "EventChance_3"],
    ["EventTriggered_4", "EventChance_4"],
    ["EventTriggered_5", "EventChance_5"],
];

/// What an event can do without moving its bot.
const HARMLESS: [&str; 5] = [
    "POINTS BONUS",
    "POINTS PENALTY",
    "TIME BONUS",
    "TIME PENALTY",
    "END MATCH",
];

/// Reason for a path that leads nowhere.
const SHORT: &str = "a path needs three points and a speed";

/// Reason for a bot that the scenario does not have.
const NO_BOT: &str = "the scenario has no such bot, or its file or the map is missing";

/// Reason for several bots that share spawn points in an order.
const IN_ORDER: &str =
    "the bots use the spawn points in their order, so only a bot that is alone can get a path";

/// Reason for a path of several bots that does not work.
const NO_WAY: &str = "with several bots, a path only works in Aimbeast if the player and the other bots stand still and this \
     bot can take every corner. A slower speed, a larger shape or less detail can help. A bot that is alone can follow any \
     path, so keep only one in the list and set \"Bots at once\" to 1";

/// A path that a bot should follow.
#[derive(Debug, Clone, Copy)]
pub(super) struct Course<'a> {
    /// The name of its file.
    pub(super) bot: &'a str,
    /// Where the middle of its body turns.
    pub(super) points: &'a [[f64; 3]],
    /// Its speed.
    pub(super) speed: f64,
}

/// The settings of a file before and after a change.
#[derive(Debug)]
struct Turned {
    /// The position of the file.
    file: usize,
    /// All settings before it.
    before: Vec<Record>,
    /// All settings after it.
    after: Vec<Record>,
}

/// What a path has put into a copy, so that the next one of the same bot can take its place, and so that it can be taken
/// back.
#[derive(Debug)]
pub(super) struct Trail {
    /// The position of the change that has added it.
    change: usize,
    /// The name of the file of its bot.
    bot: String,
    /// The group of its spawn points.
    group: i32,
    /// Its launch pads, or the blocks on which its bot stands.
    laid: Vec<Laid>,
    /// Those of the path that it has replaced.
    replaced: Vec<Laid>,
    /// The groups that its bots had before.
    groups: Vec<i32>,
    /// What it has changed in the files of the scenario and of its bot.
    turned: [Turned; 2],
}

impl Course<'_> {
    /// Lets all bots with the file follow the path: along launch pads, or on an invisible block that goes round. Returns what is new.
    pub(super) fn apply(
        self,
        files: &mut [Stored],
        (trails, marks): (&[Trail], &mut Marks),
        name: &str,
        find_file: FindFile,
    ) -> Result<Trail, String> {
        if self.points.len() < AIMBEAST.editing_path.fewest || self.speed <= 0.0 {
            return Err(SHORT.to_owned());
        }
        let bot = files.iter().position(|file| file.is(&BOT, self.bot));
        let map = files.iter().position(|file| is_used_map(files, file));
        let (bot, map) = bot.zip(map).ok_or(NO_BOT)?;
        let turned = [0, bot].map(|file| (file, files[file].object.records.clone()));
        let mut replaced = Vec::new();
        for trail in trails.iter().filter(|trail| trail.bot == self.bot) {
            let mut items = Items(&mut files[map].object.records, marks);
            items.clear(Some(trail.group));
            replaced.extend(items.unlay(&trail.laid));
        }
        let is_alone = names(&files[0]).iter().all(|name| self.is_own(name));
        if is_alone {
            let alone = [
                (ORDERED, Value::Bool(false)),
                ("DisableSpawnOverlapProtection?", Value::Bool(true)),
            ];
            files[0].put_all(alone);
        } else if files[0].is_on(ORDERED) {
            return Err(IN_ORDER.to_owned());
        }
        still(&mut files[bot]);
        let (group, groups) = self.regroup(files, map, marks);
        let start = Point::from(self.points[0]);
        Items(&mut files[map].object.records, marks).host(start.axes(), group)?;
        let (scenario, index) = self.read_back(files, name, find_file).ok_or(NO_BOT)?;
        let rise = *places(&scenario, index).first().ok_or(NO_BOT)? - start;
        let (led, pads, rides) = lead(&scenario, index).ok_or(NO_WAY)?;
        if !rides.is_empty() {
            files[bot].put_all([("GravityScale", number(1.0))]);
            files[0].put_all(waves::records(false));
            files[0].put_all([("BotNumber", Value::Int(1))]);
        }
        let mut items = Items(&mut files[map].object.records, marks);
        items.clear(Some(group));
        for place in places(&led, index) {
            items.host((place - rise).axes(), group)?;
        }
        let laid = items.lay(&pads, rides);
        Ok(Trail {
            change: marks.now,
            bot: self.bot.to_owned(),
            group,
            laid,
            replaced,
            groups,
            turned: turned.map(|(file, before)| Turned {
                file,
                before,
                after: files[file].object.records.clone(),
            }),
        })
    }

    /// Tells whether a name is that of the file of the bot.
    fn is_own(self, name: &str) -> bool {
        name.eq_ignore_ascii_case(self.bot)
    }

    /// Gives the bot a group of spawn points that nobody else has. Returns its number, and the groups that it had.
    fn regroup(self, files: &mut [Stored], map: usize, marks: &mut Marks) -> (i32, Vec<i32>) {
        let names = names(&files[0]);
        let mut groups = match files[0].value(GROUPS) {
            Some(Value::Ints(groups)) => groups.clone(),
            _ => Vec::new(),
        };
        groups.resize(names.len(), 1);
        let used = Items(&mut files[map].object.records, marks).numbers();
        let last = groups.iter().chain(&used).copied().max();
        let free = last.unwrap_or_default().max(1).saturating_add(1);
        let own = groups.iter_mut().zip(&names);
        let own = own.filter(|(_, name)| self.is_own(name));
        let old = own.map(|(group, _)| std::mem::replace(group, free));
        let old = old.collect();
        files[0].put_all([(GROUPS, Value::Ints(groups))]);
        (free, old)
    }

    /// Reads the copy as it is now, and gives the bot the path there. Returns the number of its spawn group too.
    fn read_back(
        self,
        files: &[Stored],
        name: &str,
        find_file: FindFile,
    ) -> Option<(Scenario, usize)> {
        let find = |wanted: &FileName| content(files, wanted).or_else(|| find_file(wanted));
        let (mut scenario, _) = read(&files[0].object, name, &find, Purpose::Conversion).ok()?;
        let groups = &mut scenario.geometry.as_mut()?.value.spawn_groups;
        let is_own = |name: &String| self.is_own(name);
        let index = groups.iter().position(|it| it.bots.iter().any(is_own))?;
        groups[index].path = Some(Sourced::unsourced(Path {
            points: self.points.iter().copied().map(Point::from).collect(),
            speed: self.speed,
            trip: None,
        }));
        Some((scenario, index))
    }
}

impl Turned {
    /// Gives the settings their old values again, except those that another change has touched since.
    fn restore(&self, files: &mut [Stored]) {
        let records = &mut files[self.file].object.records;
        for new in self.after.iter().filter(|it| !self.before.contains(it)) {
            let Some(index) = records.iter().position(|record| record == new) else {
                continue;
            };
            match self.before.iter().find(|old| old.name == new.name) {
                Some(old) => records[index] = old.clone(),
                None => drop(records.remove(index)),
            }
        }
    }
}

impl Trail {
    /// Gives the bots of this path their old groups again.
    fn regroup(&self, scenario: &mut Stored) {
        let names = names(scenario);
        let Some(Value::Ints(mut groups)) = scenario.value(GROUPS).cloned() else {
            return;
        };
        let mut old = self.groups.iter().copied();
        let own = groups.iter_mut().zip(&names);
        for (group, name) in own {
            if *group == self.group && name.eq_ignore_ascii_case(&self.bot) {
                *group = old.next().or(self.groups.last().copied()).unwrap_or(1);
            }
        }
        scenario.put_all([(GROUPS, Value::Ints(groups))]);
    }
}

/// Takes away what a change has put into the map, and brings back what it has replaced, if it added spawn points or a
/// path. The bots of a path move as they did before.
pub(super) fn take_back(
    files: &mut [Stored],
    trails: &mut Vec<Trail>,
    marks: &mut Marks,
    change: usize,
) {
    let trail = trails.iter().position(|trail| trail.change == change);
    let trail = trail.map(|index| trails.remove(index));
    if let Some(trail) = &trail {
        trail.turned.iter().for_each(|turned| turned.restore(files));
        trail.regroup(&mut files[0]);
    }
    let Some(map) = files.iter().position(|file| is_used_map(files, file)) else {
        return;
    };
    let mut items = Items(&mut files[map].object.records, marks);
    items.take_back(change);
    if let Some(trail) = trail {
        items.unlay(&trail.laid);
        items.relay(trail.replaced);
    }
}

/// Returns the scenario whose bots follow a track instead of the path of their spawn group, and the launch pads, if there
/// is a way.
fn track(scenario: &Scenario, index: usize) -> Option<(Scenario, Vec<TrackPad>)> {
    let last = || LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let known = last().iter().find(|(other, _)| other == scenario).cloned();
    if let Some((_, found)) = known {
        return found;
    }
    let found = tracks::lay(scenario, &mut Report::default());
    let found = found.filter(|(_, pads)| is_traced(scenario, index, pads).unwrap_or(false));
    let mut last = last();
    last.insert(0, (scenario.clone(), found.clone()));
    last.truncate(AIMBEAST.editing_path.most_known);
    found
}

/// Tells whether a track gets to each corner of the path of a spawn group, as the player sees it.
fn is_traced(scenario: &Scenario, index: usize, pads: &[TrackPad]) -> Option<bool> {
    let eyes = player_eyes(scenario)?;
    let group = &scenario.geometry.as_ref()?.value.spawn_groups[index];
    let path = &group.path.as_ref()?.value;
    let radius = tracks::body(scenario, index, path)?;
    let turns: Vec<_> = pads.iter().map(|pad| turn(pad, radius) - eyes).collect();
    let (low, high) = bounds(&path.points);
    let most = AIMBEAST.editing_path.most_missed * (high - low).length();
    let mut corners = path.points.iter();
    Some(corners.all(|corner| beside(*corner - eyes, &turns) <= most))
}

/// Returns how far a corner is beside a closed line through some turns, all of them seen from the eyes. Parts of the
/// line that are nearer or farther away count as if they were as far away as the corner.
fn beside(corner: Point, turns: &[Point]) -> f64 {
    let ahead = corner.unit();
    let seen = |turn: &Point| *turn * (corner.length() / turn.dot(ahead).max(1.0));
    let ends = turns.iter().cycle().skip(1);
    let ways = turns.iter().zip(ends);
    ways.map(|(start, end)| off_line(corner, seen(start), seen(end)))
        .fold(f64::INFINITY, f64::min)
}

/// Returns the scenario whose bot is led along its path, with the launch pads or the blocks for that. A bot that can die gets launch pads if it can, because it begins its path anew with them. Another one
/// gets a block if it can, because that keeps the time at every frame rate.
fn lead(scenario: &Scenario, index: usize) -> Option<(Scenario, Vec<TrackPad>, Vec<Ride>)> {
    let group = &scenario.geometry.as_ref()?.value.spawn_groups[index];
    let mut kinds = scenario.bots.value.kinds.iter();
    let kind = kinds.find(|kind| group.bots.contains(&kind.name))?;
    let can_die = life(scenario, &kind.profile.as_ref()?.value).can_end;
    let along = || track(scenario, index).map(|(led, pads)| (led, pads, Vec::new()));
    let around = || {
        let led = rides::go_round(scenario, |_| can_die, &mut Report::default());
        led.map(|(led, rides)| (led, Vec::new(), rides))
    };
    if can_die {
        along().or_else(around)
    } else {
        around().or_else(along)
    }
}

/// Returns the names of the files of all bots in the list.
fn names(scenario: &Stored) -> Vec<String> {
    match scenario.value(BOTS) {
        Some(Value::Strs(names)) => names.iter().map(ToString::to_string).collect(),
        _ => Vec::new(),
    }
}

/// Lets a bot float where its spawn point is, without any movement of its own. It does not die by itself, because each
/// life starts at the beginning of the path.
fn still(bot: &mut Stored) {
    bot.put_all([
        ("EnableBotMovement?", Value::Bool(false)),
        ("MovementAcceleration", number(0.0)),
        ("EnableBlink?", Value::Bool(false)),
        ("LifeTime?", Value::Bool(false)),
        ("GravityScale", number(0.0)),
        ("SpawnInAir?", Value::Bool(true)),
        ("KeepSpawnHeightFromGround?", Value::Bool(false)),
        ("RandomHeightFromGround?", Value::Bool(false)),
        ("HeightFromGroundMin", number(0.0)),
        ("HeightFromGroundMax", number(0.0)),
    ]);
    for [what, chance] in EVENTS {
        let is_harmless = match bot.value(what) {
            Some(Value::Str(what)) => HARMLESS.contains(&what.to_string().as_str()),
            _ => true,
        };
        if !is_harmless {
            bot.put_all([(chance, number(0.0))]);
        }
    }
}

/// Returns where the bots of a spawn group appear.
fn places(scenario: &Scenario, index: usize) -> Vec<Point> {
    let map = scenario.geometry.as_ref().map(|map| &map.value);
    let group = map.and_then(|map| map.spawn_groups.get(index));
    let areas = group.map_or(&[][..], |group| &group.areas);
    areas.iter().map(|area| area.position).collect()
}

/// Returns what is in a file of the copy, if it has this one.
fn content(files: &[Stored], wanted: &FileName) -> Option<Vec<u8>> {
    let mut files = files.iter();
    let file = files.find(|file| {
        let name = FileName::new(&file.name, file.class.extension);
        name.is_some_and(|it| it.to_string().eq_ignore_ascii_case(&wanted.to_string()))
    })?;
    Container::from(file.object.encode().ok()?).write().ok()
}
