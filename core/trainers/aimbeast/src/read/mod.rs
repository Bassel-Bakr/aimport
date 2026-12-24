//! Reads an Aimbeast scenario and the files that it names into the shared model,
//! and reports every record that the model has no place for.
//!
//! Score rules and end conditions follow docs/aimbeast-decompiled-gaps.md,
//! section 4. A record counts as a default if it has the value that a new
//! scenario gets or that does nothing.

pub(crate) mod bots;
pub(crate) mod movement;
pub(crate) mod player;

use crate::file::files::Files;
use crate::file::format;
use crate::file::format::Value;
use crate::map;
use crate::path::hops;
use crate::read::bots::Entry;
use crate::read::bots::ReadBots;
use crate::read::bots::Rules;
use crate::read::bots::read_all;
use crate::score;
use crate::score::health::apply;
use crate::score::read::kills_at_once;
use crate::score::read::multipliers;
use crate::score::read::multiply;
use crate::score::read::points;
use crate::session::read::field_of_view;
use crate::session::read::infinite_time;
use crate::session::read::kill_limit;
use crate::session::read::miss_limit;
use crate::session::read::player_lives;
use crate::session::read::time_limit;
use crate::spawn::blocked::Rule;
use crate::spawn::read::BLOCKED;
use crate::spawn::read::BLOCKING;
use crate::spawn::read::THRESHOLD;
use crate::spawn::read::block_caveats;
use crate::spawn::read::free_box;
use crate::spawn::read::free_radius;
use crate::spawn::read::spawn_delay;
use crate::spawn::read::spawns_at_once;
use crate::spawn::read::threshold;
use crate::weapon::read::Stances;
use crate::weapon::read::split_knockback;
use contracts::model::Bots;
use contracts::model::Order;
use contracts::model::Scenario;
use contracts::model::Sourced;
use contracts::model::profiles::Player;
use contracts::report::Report;
use contracts::trainer::FindFile;
use support::settings::Group;
use support::settings::MissingKey;
use support::settings::Numbers;
use support::settings::Settings;
use support::tables;
use support::tables::Table;

/// Records that must be numbers, with the lowest usable value of each.
const NUMBERS: [(&str, f64); 10] = [
    ("TimeLimit", 1.0),
    ("TimeScale", 0.0001),
    ("KillLimit", 0.0),
    ("EndGameOnMissCount", 0.0),
    ("ScorePerKill", 0.0),
    ("ScorePerBodyHit", 0.0),
    ("ScorePerHeadshot", 0.0),
    ("BotNumber", 1.0),
    ("HFOVRangeMin", 0.0),
    ("HFOVRangeMax", 0.0),
];

/// Records that decide when a bot appears if there is a delay.
const DELAY: [&str; 3] = [
    "CustomSpawnDelay",
    "CustomSpawnDelayMax",
    "SkipFirstSpawnDelay?",
];

/// Records that change how the player moves.
const PLAYER_MOVEMENT: [&str; 2] = ["GravityMultiplier", "DisablePlayerMovement?"];

/// Most entries in the list of bots that are read. The longest known one has
/// 188.
const MOST_BOTS: usize = 1000;

/// Every known record.
static GROUPS: Table<Vec<Group>> = Table::new(|| tables::read(include_str!("scenario.json")));

/// Reason for bots that come back together.
const ALL_AT_ONCE: &str = "Aimbeast waits until few bots are left and then brings back all of them at once, but \
                           here each one comes back by itself";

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

/// Reads a scenario and the files that it names into the model, and reports what
/// the model has no place for.
pub(crate) fn read(
    scenario: &format::SaveObject,
    file_name: &str,
    find_file: FindFile,
) -> Result<(Scenario, Report), MissingKey> {
    let records = scenario.records.iter();
    let texts = records.map(|record| (record.name.to_string(), text_of(&record.value)));
    let texts: Vec<_> = texts.collect();
    let pairs = texts.iter().map(|(key, value)| (&**key, &**value));
    let source = Source {
        scenario,
        settings: Settings::new(pairs.collect(), &GROUPS, &Numbers::new(NUMBERS)),
    };
    let mut report = Report::default();
    source.settings.account_for_all(&mut report);
    Ok((source.read(file_name, find_file, &mut report)?, report))
}

/// An Aimbeast scenario that is being read.
struct Source<'a> {
    /// The whole scenario.
    scenario: &'a format::SaveObject,
    /// Every record as text.
    settings: Settings<'a>,
}

impl Source<'_> {
    /// Reads the records that the model has, and the files that they name.
    fn read(
        &self,
        file_name: &str,
        find_file: FindFile,
        report: &mut Report,
    ) -> Result<Scenario, MissingKey> {
        for key in ["TimeLimit", "TimeScale"] {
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
            multipliers: multipliers(&self.settings, report),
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
            report,
        );
        self.read_files(&mut scenario, &mut Files::new(find_file, report));
        hops::read(&self.settings, &mut scenario, report);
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
        let rules = Rules {
            player: player.value.character.movement.clone(),
            gravity,
            only_headshots: scenario.points.only_headshots.value,
            delay: spawn_delay(&self.settings),
            free_radius: free_radius(&self.settings, size),
            free_box: free_box(&self.settings, size),
            knockback,
            slows,
            blocked: Rule::read(self.settings.text(BLOCKED)),
        };
        self.change_player(&mut player.value, gravity);
        scenario.player = Some(player.with(&self.settings.sourced((), &PLAYER_MOVEMENT)));
        let ReadBots {
            kinds,
            needs,
            factors,
            worths,
        } = read_all(&self.entries(), &rules, files);
        let mut bots = kinds.iter().filter_map(|kind| kind.profile.as_ref());
        let moves = bots.any(|bot| !bot.value.patterns.is_empty());
        scenario
            .bots
            .caveats
            .extend(block_caveats(&self.settings, moves));
        scenario.bots.value.kinds = kinds;
        multiply(&mut scenario.points, &factors);
        let kills = scenario.player.as_ref().is_some_and(|player| {
            let kinds = &scenario.bots.value.kinds;
            kills_at_once(&player.value, kinds)
        });
        apply(worths, kills, &mut scenario.points, files.report);
        let key = "RandomizeInitialPlayerSpawnPoint";
        let map = map::read::read(&scenario.map.value, files);
        let map = map.convert(&needs, self.settings.flag(key));
        scenario.geometry = Some(map.with(&self.settings.sourced((), &[key, BLOCKED])));
    }

    /// Returns what the player can do. Nobody can aim down sights with a fixed
    /// field of view, or crouch without being able to move.
    fn stances(&self) -> Stances {
        Stances {
            aims: !self.settings.flag("FixedHFOVRange?"),
            crouches: !self.settings.flag("DisablePlayerMovement?"),
        }
    }

    /// Applies the rules of the scenario to the player's movement.
    fn change_player(&self, player: &mut Player, gravity: f64) {
        let movement = &mut player.character.movement;
        movement.gravity *= gravity;
        if self.settings.flag("DisablePlayerMovement?") {
            movement.speed = 0.0;
            movement.crouch_speed = 0.0;
            movement.jump_speed = 0.0;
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

    /// Returns the names in the list of bots.
    fn bot_names(&self) -> Vec<String> {
        match self.value("Bots") {
            Some(Value::Strs(names)) => names.iter().map(format::FString::to_string).collect(),
            _ => Vec::new(),
        }
    }

    /// Reads what the scenario says about the bots, without the bots themselves.
    /// Aimbeast chooses one for every spawn.
    fn bots(&self) -> Result<Sourced<Bots>, MissingKey> {
        let names = self.bot_names();
        if names.iter().all(String::is_empty) {
            return Err(MissingKey("Bots"));
        }
        let count = self.settings.number("BotNumber");
        let count = count.ok_or(MissingKey("BotNumber"))?;
        let count = threshold(&self.settings).map_or(count, |most| count.min(most));
        let order = if in_turn(&self.settings) {
            Order::InTurn
        } else {
            Order::Random
        };
        let bots = Bots {
            count: count as i32,
            kinds: Vec::new(),
            order,
            ..Bots::default()
        };
        let is_delayed = self.settings.flag("CustomSpawnDelay?");
        let mut keys = vec![
            "Bots",
            "BotsWeight",
            "BotNumber",
            "BotsGroups",
            "SpawnInOrderBots?",
            "SpawningSystem",
            "CustomSpawnDelay?",
        ];
        keys.extend(BLOCKING);
        if is_delayed {
            keys.extend(DELAY);
        }
        if self.settings.flag(THRESHOLD[0]) {
            keys.extend(THRESHOLD);
        }
        let mut bots = self.settings.sourced(bots, &keys);
        if self.settings.flag(THRESHOLD[0]) && spawns_at_once(&self.settings) {
            bots = bots.caveat(ALL_AT_ONCE);
        }
        if names.len() > MOST_BOTS {
            bots = bots.caveat("AimPort reads at most 1000 bots");
        }
        if is_delayed && spawns_at_once(&self.settings) {
            bots = bots.caveat("Aimbeast ignores the spawn delay if bots spawn instantly");
        } else if is_delayed {
            if !self.settings.flag("SkipFirstSpawnDelay?") {
                bots = bots.caveat("bots also wait at the start of a run in Aimbeast");
            }
            if count > 1.0 {
                let caveat = "Aimbeast waits for the delay before every spawn, one bot after the \
                              other";
                bots = bots.caveat(caveat);
            }
        }
        Ok(bots)
    }

    /// Returns the bots in the list that appear, with their weights and the
    /// numbers of their spawn points. Without usable weights it is always the
    /// first one.
    fn entries(&self) -> Vec<Entry> {
        let in_turn = in_turn(&self.settings);
        let weights: &[f32] = match self.value("BotsWeight") {
            Some(Value::Floats(weights)) if weights.len() > 1 => weights,
            _ => &[],
        };
        let groups = match self.value("BotsGroups") {
            Some(Value::Ints(groups)) => groups.as_slice(),
            _ => &[],
        };
        let names = self.bot_names().into_iter().take(MOST_BOTS).enumerate();
        let entries = names.map(|(index, name)| Entry {
            name,
            weight: if in_turn {
                1.0
            } else {
                f64::from(weights.get(index).copied().unwrap_or_default())
            },
            group: groups.get(index).copied().unwrap_or(1),
        });
        let mut entries: Vec<_> = entries.filter(|entry| !entry.name.is_empty()).collect();
        let is_usable = |entry: &Entry| entry.weight > 0.0 && entry.weight.is_finite();
        if entries.iter().any(is_usable) {
            entries.retain(is_usable);
        } else {
            entries.truncate(1);
            entries.iter_mut().for_each(|entry| entry.weight = 1.0);
        }
        if in_turn {
            entries
        } else {
            without_repeats(entries)
        }
    }
}

/// Tells whether the bots appear in their order.
fn in_turn(settings: &Settings) -> bool {
    settings.flag("SpawnInOrderBots?")
}

/// Adds up the weights of entries for the same bot and spawn points.
fn without_repeats(entries: Vec<Entry>) -> Vec<Entry> {
    let mut merged: Vec<Entry> = Vec::new();
    for entry in entries {
        let is_same = |other: &&mut Entry| {
            other.group == entry.group && other.name.eq_ignore_ascii_case(&entry.name)
        };
        match merged.iter_mut().find(is_same) {
            Some(other) => other.weight += entry.weight,
            None => merged.push(entry),
        }
    }
    merged
}
