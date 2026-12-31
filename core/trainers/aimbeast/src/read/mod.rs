//! Reads an Aimbeast scenario and the files that it names into the neutral scenario,
//! and reports every record that the neutral scenario has no place for.
//!
//! Score rules and end conditions follow docs/aimbeast-decompiled-gaps.md,
//! section 4. A record counts as a default if it has the value that a new
//! scenario gets or that does nothing.

pub(crate) mod bots;
pub(crate) mod list;
pub(crate) mod map;
pub(crate) mod movement;
pub(crate) mod player;
mod slots;

use crate::AIMBEAST;
use crate::crouch::player::play;
use crate::file::files::{Files, Purpose};
use crate::file::format;
use crate::file::format::Value;
use crate::flight::times;
use crate::reaction::hits::Hits;
use crate::read::bots::{Entry, ReadBots, Rules, read_all};
use crate::read::list::EVENTS;
use crate::score::health::apply;
use crate::score::read::{kills_at_once, multipliers, multiply, points};
use crate::session::read::{
    field_of_view, infinite_time, kill_limit, miss_limit, player_lives, time_limit,
};
use crate::spawn::blocked::Rule;
use crate::spawn::read::{BLOCKED, Room, block_caveats, closed_for, spawn_delay};
use crate::weapon::read::{Stances, split_knockback};
use crate::{path, score};
use contracts::report::Report;
use contracts::scenario::profiles::{Bot, Player, Range};
use contracts::scenario::{Bots, Order, Scenario, Sourced};
use contracts::trainer::FindFile;
use support::settings::{Group, MissingKey, Numbers, Settings};

/// Records that must be numbers, with the lowest usable value of each.
const NUMBERS: [(&str, f64); 10] = [
    ("TimeLimit", 1.0),
    ("TimeScale", 0.0001),
    ("KillLimit", 0.0),
    ("EndGameOnMissCount", 0.0),
    ("ScorePerKill", 0.0),
    ("ScorePerBodyHit", 0.0),
    ("ScorePerHeadshot", 0.0),
    ("BotNumber", 0.0),
    ("HFOVRangeMin", 0.0),
    ("HFOVRangeMax", 0.0),
];

/// Those of them that need such a value also in a run. The game limits how fast its time goes, and nobody knows between which numbers.
const RUN_NUMBERS: [&str; 1] = ["TimeScale"];

/// Records that change how the player moves.
const PLAYER_MOVEMENT: [&str; 2] = ["GravityMultiplier", "DisablePlayerMovement?"];

/// Every known record.
static GROUPS: constants::Numbers<Vec<Group>> = constants::Numbers::new("aimbeast/scenario");

/// The first values of the class of a scenario, which the game takes for each record that a file lacks. All others are 0, false or empty.
static FIRSTS: constants::Numbers<Vec<(&'static str, &'static str)>> =
    constants::Numbers::new("aimbeast/firsts/scenario");

/// Reads the tables of the records.
pub(crate) fn load() {
    GROUPS.load();
    FIRSTS.load();
}

/// Returns the settings of a scenario from its records as text, for some purpose. A record that is missing has the first value of its class. In a run, all numbers stay as they are.
fn settings<'a>(pairs: Vec<(&'a str, &'a str)>, purpose: Purpose) -> Settings<'a> {
    if purpose != Purpose::Play {
        return Settings::new(pairs, &GROUPS, &Numbers::new(NUMBERS)).with_firsts(&FIRSTS);
    }
    let numbers = NUMBERS.map(|(key, lowest)| {
        let is_limited = RUN_NUMBERS.contains(&key);
        (
            key,
            if is_limited {
                lowest
            } else {
                f64::NEG_INFINITY
            },
        )
    });
    let settings = Settings::new(pairs, &GROUPS, &Numbers::new(numbers));
    settings.with_firsts(&FIRSTS).exactly()
}

/// Joins the items of a list like a report shows them.
fn join<T: ToString>(items: &[T]) -> String {
    let items: Vec<_> = items.iter().map(T::to_string).collect();
    items.join(";")
}

/// Returns a value as text.
fn text_of(value: &Value) -> String {
    match value {
        Value::Bool(value) => value.to_string(),
        Value::Int(value) => value.to_string(),
        Value::Float(value) => value.to_string(),
        Value::Str(value) => value.to_string(),
        Value::Vector(axes) => join(axes),
        Value::Ints(values) => join(values),
        Value::Floats(values) => join(values),
        Value::Strs(values) => join(values),
        Value::Structs(array) => format!("{} entries", array.elements.len()),
        Value::Raw(bytes) => format!("{} unknown bytes", bytes.len()),
    }
}

/// Returns for how many seconds of a flight each bot of a scenario lives at most, if the player hits with each shot of the
/// first weapon.
fn lives(scenario: &Scenario) -> Vec<f64> {
    let most = AIMBEAST.flight_times.seconds;
    let player = scenario.player.as_ref();
    let weapon = player.and_then(|player| player.value.weapons.first());
    let kinds = scenario.bots.value.kinds.iter();
    let life = |bot: &Sourced<Bot>| {
        weapon.map(|weapon| Hits::new(&weapon.value, scenario).life(&bot.value, most, 1.0))
    };
    let lives = kinds.map(|kind| kind.profile.as_ref().and_then(life).unwrap_or(most));
    lives.collect()
}

/// Gives each place the bot that it always has.
fn settle(bots: &mut Sourced<Bots>, slots: &[Entry]) {
    let count: f64 = slots.iter().map(|slot| slot.weight).sum();
    (bots.value.count, bots.value.order) = (count as i32, Order::Fixed);
    bots.caveats.retain(|caveat| *caveat != EVENTS);
}

/// Reads a scenario and the files that it names into the neutral scenario, and reports what
/// the neutral scenario has no place for.
pub(crate) fn read(
    scenario: &format::SaveObject,
    file_name: &str,
    find_file: FindFile,
    purpose: Purpose,
) -> Result<(Scenario, Report), MissingKey> {
    let records = scenario.records.iter();
    let texts = records.map(|record| (record.name.to_string(), text_of(&record.value)));
    let texts: Vec<_> = texts.collect();
    let pairs = texts.iter().map(|(key, value)| (&**key, &**value));
    let source = Source {
        scenario,
        settings: settings(pairs.collect(), purpose),
    };
    let mut report = Report::default();
    source.settings.account_for_all(&mut report);
    let files = Files::new(find_file, &mut report).with(purpose);
    Ok((source.read(file_name, files)?, report))
}

/// Reads something from the settings of a scenario alone, for some purpose.
pub(crate) fn settled<T>(
    scenario: &format::SaveObject,
    purpose: Purpose,
    read: impl FnOnce(&Settings) -> T,
) -> T {
    let records = scenario.records.iter();
    let texts = records.map(|record| (record.name.to_string(), text_of(&record.value)));
    let texts: Vec<_> = texts.collect();
    let pairs = texts.iter().map(|(key, value)| (&**key, &**value));
    read(&settings(pairs.collect(), purpose))
}

/// An Aimbeast scenario that is being read.
pub(crate) struct Source<'a> {
    /// The whole scenario.
    scenario: &'a format::SaveObject,
    /// Every record as text.
    settings: Settings<'a>,
}

impl Source<'_> {
    /// Reads the records that the neutral scenario has, and the files that they name.
    fn read(&self, file_name: &str, mut files: Files) -> Result<Scenario, MissingKey> {
        let first = usize::from(files.purpose == Purpose::Play);
        for key in &["TimeLimit", "TimeScale"][first..] {
            self.value(key).ok_or(MissingKey(key))?;
        }
        let mut scenario = Scenario {
            name: Sourced::unsourced(file_name.to_owned()),
            time_limit: time_limit(&self.settings),
            infinite_time: infinite_time(&self.settings),
            time_scale: self.settings.sourced_number("TimeScale"),
            kill_limit: kill_limit(&self.settings),
            miss_limit: miss_limit(&self.settings),
            player_lives: player_lives(&self.settings),
            points: points(&self.settings),
            losses: score::read::losses(&self.settings),
            multipliers: multipliers(&self.settings, files.report),
            character: self.name("CharacterProfile")?,
            field_of_view: field_of_view(&self.settings),
            map: self.name("Map")?,
            bots: self.bots()?,
            ..Scenario::default()
        };
        score::read::read_events(
            &self.settings,
            self.value("Events"),
            &mut scenario.points,
            &mut scenario.losses,
            files.report,
        );
        self.read_files(&mut scenario, &mut files);
        if !files.purpose.runs() {
            path::read::read(&self.settings, &mut scenario, files.report);
        }
        Ok(scenario)
    }

    /// Reads the files of the player, the bots and the map.
    fn read_files(&self, scenario: &mut Scenario, files: &mut Files) {
        let mut player = player::read(&scenario.character.value, self.stances(), files);
        let gravity = self.settings.signed("GravityMultiplier");
        let knockback = split_knockback(&mut player.value);
        let mut weapons = player.value.weapons.iter();
        let slows = weapons.any(|weapon| weapon.value.slowdown.is_some());
        let size = self.value("SpawnOverlapProtectionBoxScale");
        let room = Room::read(&self.settings, size);
        let is_kept = !files.purpose.runs()
            && player.value.possession.is_none()
            && self.keeps_places(&player.value);
        let mut early = is_kept.then(|| map::read(&scenario.map.value, files));
        let entries = self.entries(files.purpose);
        let count = scenario.bots.value.count;
        let slots = early
            .as_ref()
            .and_then(|map| self.slots(&entries, map, count));
        let mut delay = spawn_delay(&self.settings);
        if let (Some(slots), Some(map)) = (&slots, &mut early) {
            map.lead(slots);
            settle(&mut scenario.bots, slots);
            let time = closed_for(&self.settings).unwrap_or_default();
            delay = Range::new(delay.min + time, delay.max + time);
        }
        let rules = Rules {
            player: player.value.character.movement.clone(),
            gravity,
            only_headshots: scenario.points.only_headshots.value,
            delay,
            room,
            player_radius: room.player(player.value.character.hitbox.radius),
            knockback,
            slows,
            blocked: Rule::read(self.settings.text(BLOCKED)),
        };
        self.change_player(&mut player.value, gravity, files.purpose);
        scenario.player = Some(player.with(&self.settings.sourced((), &PLAYER_MOVEMENT)));
        let ReadBots {
            kinds,
            needs,
            factors,
            worths,
        } = read_all(&slots.unwrap_or(entries), &rules, files);
        let mut bots = kinds.iter().filter_map(|kind| kind.profile.as_ref());
        let moves = bots.any(|bot| !bot.value.patterns.is_empty());
        let meet = scenario.bots.value.count > 1;
        scenario
            .bots
            .caveats
            .extend(block_caveats(&self.settings, moves, meet));
        scenario.bots.value.kinds = kinds;
        multiply(&mut scenario.points, &factors);
        let kills = scenario.player.as_ref().is_some_and(|player| {
            let kinds = &scenario.bots.value.kinds;
            kills_at_once(&player.value, kinds)
        });
        apply(worths, kills, &mut scenario.points, files.report);
        let key = "RandomizeInitialPlayerSpawnPoint";
        let map = early.unwrap_or_else(|| map::read(&scenario.map.value, files));
        let uses_all = files.purpose.runs() || self.settings.flag(key);
        let map = map.convert(&needs, uses_all);
        scenario.geometry = Some(map.with(&self.settings.sourced((), &[key, BLOCKED])));
        if !files.purpose.runs() {
            let lives = lives(scenario);
            times::settle(scenario, &lives, files);
        }
    }

    /// Returns what the player can do. Nobody can aim down sights with a fixed
    /// field of view, or crouch without being able to move.
    fn stances(&self) -> Stances {
        Stances {
            aims: !self.settings.flag("FixedHFOVRange?"),
            crouches: !self.settings.flag("DisablePlayerMovement?"),
        }
    }

    /// Applies the rules of the scenario to the player's movement. A recording moves the player even if the player's own
    /// keys do nothing, and those do nothing while it plays (docs/porting-followup.md, C-094). In a scenario that is played, all numbers stay as they are, because
    /// the game only leaves out the keys (`AB_C_Trainer` 16289 to 16672, 28882 to 29595 and 52533).
    fn change_player(&self, player: &mut Player, gravity: f64, purpose: Purpose) {
        let movement = &mut player.character.movement;
        movement.gravity *= gravity;
        let is_possessed = player.possession.is_some();
        let is_stopped = self.settings.flag("DisablePlayerMovement?");
        if purpose.runs() {
            play(movement, !is_stopped && !is_possessed);
            return;
        }
        if is_stopped && !is_possessed {
            movement.speed = 0.0;
        }
        if is_stopped || is_possessed {
            movement.crouch_speed = 0.0;
            movement.jump_speed = Range::default();
        }
    }

    /// Returns the value of a record. The last one of repeated records counts.
    fn value(&self, name: &str) -> Option<&Value> {
        let mut records = self.scenario.records.iter().rev();
        records
            .find(|record| record.name.to_string().eq_ignore_ascii_case(name))
            .map(|record| &record.value)
    }

    /// Reads a name, which must not be empty.
    fn name(&self, key: &'static str) -> Result<Sourced<String>, MissingKey> {
        match self.settings.text(key) {
            "" => Err(MissingKey(key)),
            name => Ok(self.settings.sourced(name.to_owned(), &[key])),
        }
    }
}
