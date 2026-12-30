//! Reads the list of the bots of a scenario, without the bots themselves.

use crate::AIMBEAST;
use crate::file::files::Purpose;
use crate::file::format;
use crate::file::format::Value;
use crate::play::events::events;
use crate::read::Source;
use crate::read::bots::Entry;
use crate::spawn::read::{BLOCKING, THRESHOLD, spawns_at_once, threshold};
use contracts::scenario::{Bots, Order, Sourced};
use physics::heights::lots::Lots;
use simulation::stage::events::Feat;
use support::settings::{MissingKey, Settings};

/// Records that decide when a bot appears if there is a delay.
const DELAY: [&str; 3] = [
    "CustomSpawnDelay",
    "CustomSpawnDelayMax",
    "SkipFirstSpawnDelay?",
];

/// Records that let each bot appear once before one comes back, and what happens after such a round.
const ROUNDS: [&str; 2] = ["CycleBotProfiles?", "OnBotCycleFinished"];

/// Reason for a run that ends with the first round.
const ENDS: &str =
    "the run ends in Aimbeast once each bot has appeared, but here a new round begins";

/// Record that leaves the choice of the next bot to events.
pub(super) const BY_EVENTS: &str = "Cycle Bot Profiles Only with Events?";

/// Reason for bots that only an event changes.
pub(super) const EVENTS: &str =
    "only events choose the next bot in Aimbeast, but here each bot that appears is the next one";

/// Reason for bots that come back together before all of them are dead.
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

    /// Returns how many bots events let in at most, if a run begins without any.
    fn let_in(&self) -> f64 {
        let events = events(self.scenario, &self.settings);
        let feats = events.all.iter().flat_map(|event| &event.feats);
        let counts = feats.map(|feat| match feat {
            Feat::Count(count) => *count as f64,
            _ => 0.0,
        });
        counts.fold(0.0, f64::max)
    }

    /// Returns how many bots a run begins with, or how many events let in. Without any, there is nothing to convert, but the game plays such a scenario all the same (`Spawn AI` 4929).
    fn count(&self, names: &[String]) -> Result<f64, MissingKey> {
        let count = self.settings.number("BotNumber");
        if self.settings.is_exact() {
            return Ok(count.unwrap_or_default().max(0.0));
        }
        if names.iter().all(String::is_empty) {
            return Err(MissingKey("Bots"));
        }
        let count = count.map(|count| if count > 0.0 { count } else { self.let_in() });
        count
            .filter(|count| *count > 0.0)
            .ok_or(MissingKey("BotNumber"))
    }

    /// Reads what the scenario says about the bots, without the bots themselves.
    /// Aimbeast chooses one for every spawn.
    pub(crate) fn bots(&self) -> Result<Sourced<Bots>, MissingKey> {
        let names = self.bot_names();
        let count = self.count(&names)?;
        let left = threshold(&self.settings).filter(|_| count > 1.0);
        let order = order(&self.settings);
        let bots = Bots {
            count: count as i32,
            kinds: Vec::new(),
            order,
            together: left.is_some_and(|left| left < 1.0),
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
        if order == Order::Rounds {
            keys.extend(ROUNDS);
        }
        let by_events = order != Order::Rounds
            && [BY_EVENTS, "Enable Events?"]
                .iter()
                .all(|key| self.settings.flag(key));
        if by_events {
            keys.push(BY_EVENTS);
        }
        let mut bots = self.settings.sourced(bots, &keys);
        if left.is_some_and(|left| left >= 1.0) {
            bots = bots.caveat(ALL_AT_ONCE);
        }
        if order == Order::Rounds
            && self
                .settings
                .text(ROUNDS[1])
                .eq_ignore_ascii_case("END SESSION")
        {
            bots = bots.caveat(ENDS);
        }
        if by_events && names.len() > 1 {
            bots = bots.caveat(EVENTS);
        }
        if names.len() > AIMBEAST.read_list.most_bots {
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
    /// first one. The game ignores the weights in turns and in rounds. To play them, all bots of the list stay in
    /// their places, because events choose them by their numbers. A list of groups that is too short or missing gives
    /// the group 0 (`AI_Spawner_Manager` 3296, and the class `Scenario` has no list by default).
    pub(crate) fn entries(&self, purpose: Purpose) -> Vec<Entry> {
        let is_listed = order(&self.settings) != Order::Random;
        let weights: &[f32] = match self.value("BotsWeight") {
            Some(Value::Floats(weights)) if weights.len() > 1 => weights,
            _ => &[],
        };
        let shares = purpose
            .runs()
            .then(|| Lots::new(weights).shares(weights.len()));
        let weight = |index: usize| match &shares {
            Some(shares) => shares.get(index).copied(),
            None => weights.get(index).copied().map(f64::from),
        };
        let groups = match self.value("BotsGroups") {
            Some(Value::Ints(groups)) => groups.as_slice(),
            _ => &[],
        };
        let names = self
            .bot_names()
            .into_iter()
            .take(AIMBEAST.read_list.most_bots)
            .enumerate();
        let entries = names.map(|(index, name)| Entry {
            name,
            weight: if is_listed {
                1.0
            } else {
                weight(index).unwrap_or_default()
            },
            group: groups.get(index).copied().unwrap_or_default(),
        });
        let is_usable = |entry: &Entry| entry.weight > 0.0 && entry.weight.is_finite();
        if purpose.runs() {
            return with_chance(entries.collect(), is_usable);
        }
        let mut entries: Vec<_> = entries.filter(|entry| !entry.name.is_empty()).collect();
        if entries.iter().any(is_usable) {
            entries.retain(is_usable);
        } else {
            entries.truncate(1);
            entries.iter_mut().for_each(|entry| entry.weight = 1.0);
        }
        if is_listed {
            entries
        } else {
            without_repeats(entries)
        }
    }
}

/// Returns all bots of a list. Those without a usable weight never appear by chance, unless that is all of them. Then it is
/// always the first one.
fn with_chance(mut entries: Vec<Entry>, is_usable: impl Fn(&Entry) -> bool) -> Vec<Entry> {
    let has_none = !entries.iter().any(&is_usable);
    for (index, entry) in entries.iter_mut().enumerate() {
        if has_none {
            entry.weight = f64::from(u8::from(index == 0));
        } else if !is_usable(entry) {
            entry.weight = 0.0;
        }
    }
    entries
}

/// Returns what decides which bot appears next. Rounds come before turns, as in the game
/// (docs/porting-followup.md, C-080).
pub(super) fn order(settings: &Settings) -> Order {
    if settings.flag(ROUNDS[0]) {
        Order::Rounds
    } else if settings.flag("SpawnInOrderBots?") {
        Order::InTurn
    } else {
        Order::Random
    }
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
