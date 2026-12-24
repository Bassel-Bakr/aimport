//! Reads the list of the bots of a scenario, without the bots themselves.

use crate::file::format;
use crate::file::format::Value;
use crate::read::Source;
use crate::read::bots::Entry;
use crate::spawn::read::BLOCKING;
use crate::spawn::read::THRESHOLD;
use crate::spawn::read::spawns_at_once;
use crate::spawn::read::threshold;
use contracts::model::Bots;
use contracts::model::Order;
use contracts::model::Sourced;
use support::settings::MissingKey;
use support::settings::Settings;

/// Records that decide when a bot appears if there is a delay.
const DELAY: [&str; 3] = [
    "CustomSpawnDelay",
    "CustomSpawnDelayMax",
    "SkipFirstSpawnDelay?",
];

/// Most entries in the list of bots that are read. The longest known one has
/// 188.
const MOST_BOTS: usize = 1000;

/// Reason for bots that come back together.
const ALL_AT_ONCE: &str = "Aimbeast waits until few bots are left and then brings back all of them at once, but \
                           here each one comes back by itself";

impl Source<'_> {
    /// Returns the names in the list of bots.
    fn bot_names(&self) -> Vec<String> {
        match self.value("Bots") {
            Some(Value::Strs(names)) => names.iter().map(format::FString::to_string).collect(),
            _ => Vec::new(),
        }
    }

    /// Reads what the scenario says about the bots, without the bots themselves.
    /// Aimbeast chooses one for every spawn.
    pub(crate) fn bots(&self) -> Result<Sourced<Bots>, MissingKey> {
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
    pub(crate) fn entries(&self) -> Vec<Entry> {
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
