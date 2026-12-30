//! The neutral scenario, independent of any game. It says what the source
//! scenario does, and each writer decides whether its game can do the same.
//!
//! It has the session, the score rules, what ends a run, the player, the bots
//! and the map. Every value carries the source settings that decided
//! it, so a writer can report what became of them.
//!
//! All times are in real seconds, whatever the time scale is, except for those
//! in [`profiles`].

pub mod aiming;
pub mod map;
pub mod profiles;

use map::Map;
use profiles::{Bot, Player, Range};

/// A value and where it came from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sourced<T> {
    /// The value itself.
    pub value: T,
    /// Settings in the source file that decided the value, as the report shows
    /// them. Settings at their defaults are left out.
    pub sources: Vec<String>,
    /// Ways in which the value may differ from what the source means.
    pub caveats: Vec<&'static str>,
}

impl<T> Sourced<T> {
    /// Builds a value that no setting of the source decided.
    pub fn unsourced(value: T) -> Self {
        Self {
            value,
            sources: Vec::new(),
            caveats: Vec::new(),
        }
    }

    /// Replaces the value by one that comes from it.
    pub fn map<U>(self, change: impl FnOnce(T) -> U) -> Sourced<U> {
        Sourced {
            value: change(self.value),
            sources: self.sources,
            caveats: self.caveats,
        }
    }

    /// Adds a caveat.
    pub fn caveat(mut self, caveat: &'static str) -> Self {
        self.caveats.push(caveat);
        self
    }

    /// Adds the sources and caveats of another value that also decides this
    /// one.
    pub fn with<U>(mut self, other: &Sourced<U>) -> Self {
        self.sources.extend_from_slice(&other.sources);
        self.caveats.extend_from_slice(&other.caveats);
        self
    }
}

/// A scenario. The default has no effect on the score or the end of a run, so a
/// reader only sets what its game has.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scenario {
    /// Name of the scenario.
    pub name: Sourced<String>,
    /// Length of a run in real seconds.
    pub time_limit: Sourced<f64>,
    /// Whether a run goes on after the time limit.
    pub infinite_time: Sourced<bool>,
    /// Real seconds that a kill adds to the time left.
    pub time_per_kill: Sourced<f64>,
    /// Speed of the game, where 1 is normal.
    pub time_scale: Sourced<f64>,
    /// Number of kills that ends a run. It may have a fraction, which only the
    /// next whole kill reaches.
    pub kill_limit: Sourced<Option<f64>>,
    /// Amount of damage that ends a run.
    pub damage_limit: Sourced<Option<f64>>,
    /// Number of misses that ends a run.
    pub miss_limit: Sourced<Option<f64>>,
    /// Number of lives of the player, if they are limited. The last death ends a
    /// run.
    pub player_lives: Sourced<Option<f64>>,
    /// Number of lives of the bot in each slot, where 0 is no limit. A run ends
    /// once no bot has a life left.
    pub bot_lives: Sourced<Vec<f64>>,
    /// What gives points.
    pub points: Points,
    /// What takes points away.
    pub losses: Losses,
    /// What the score is multiplied by.
    pub multipliers: Multipliers,
    /// Name of the player's character.
    pub character: Sourced<String>,
    /// The player, if the reader knows more than the name.
    pub player: Option<Sourced<Player>>,
    /// Smallest and largest horizontal field of view in degrees that the player
    /// can have, if the scenario limits it.
    pub field_of_view: Sourced<Option<Range>>,
    /// Name of the map.
    pub map: Sourced<String>,
    /// The map itself, if the reader knows more than the name.
    pub geometry: Option<Sourced<Map>>,
    /// The bots.
    pub bots: Sourced<Bots>,
}

impl Scenario {
    /// Returns after how many kills the run ends or nobody is left, if either ever happens.
    pub fn kills_to_end(&self) -> Option<f64> {
        self.kill_limit.value.or_else(|| self.total_bot_lives())
    }

    /// Tells whether a hit of the first weapon does as much damage as ends the run.
    pub fn ends_at_a_hit(&self) -> bool {
        let player = self.player.as_ref();
        let weapon = player.and_then(|player| player.value.weapons.first());
        let damage = weapon.map_or(0.0, |weapon| weapon.value.damage.body);
        let limit = self.damage_limit.value;
        limit.is_some_and(|limit| damage > 0.0 && damage >= limit)
    }

    /// Tells whether the bite of a bot takes the only life of the player.
    pub fn ends_at_a_bite(&self, bot: &Bot) -> bool {
        let is_last = self.player_lives.value.is_some_and(|lives| lives <= 1.0);
        let player = self.player.as_ref();
        let health = player.map_or(f64::INFINITY, |it| it.value.character.health);
        is_last && bot.bite >= health.max(f64::MIN_POSITIVE)
    }

    /// Tells whether a bot moves and ends the run as soon as the player hits it or it bites them.
    pub fn is_deadly(&self, bot: &Bot) -> bool {
        bot.moves() && (self.ends_at_a_hit() || self.ends_at_a_bite(bot))
    }

    /// Returns the lives of all bots together, if every slot has a limit.
    pub fn total_bot_lives(&self) -> Option<f64> {
        let lives = &self.bot_lives.value;
        let slots = usize::try_from(self.bots.value.count);
        let limited = slots == Ok(lives.len()) && lives.iter().all(|lives| *lives > 0.0);
        limited.then(|| lives.iter().sum())
    }
}

/// What gives points. No value is negative.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Points {
    /// Points for a kill.
    pub per_kill: Sourced<f64>,
    /// Whether the points for a kill are divided by the seconds that the bot
    /// was alive.
    pub by_lifetime: Sourced<bool>,
    /// Points for a hit on the body.
    pub per_body_hit: Sourced<f64>,
    /// Points for a hit on the head.
    pub per_headshot: Sourced<f64>,
    /// Whether hits on the body do nothing.
    pub only_headshots: Sourced<bool>,
    /// Points for each point of damage.
    pub per_damage: Sourced<f64>,
    /// Whether damage beyond the health that a bot has left gives no points. Each bullet of a shot counts alone, and for
    /// projectiles the health after their damage counts (docs/porting-followup.md, C-069).
    pub capped_damage: Sourced<bool>,
    /// Damage of the player's hits, if it is always the same.
    pub hit_damage: Option<HitDamage>,
    /// Points for a direct hit on a bot in the air.
    pub per_midair_direct: Sourced<f64>,
    /// Points for any direct hit.
    pub per_any_direct: Sourced<f64>,
    /// Points for each real second left at the end of a run.
    pub per_second_left: Sourced<f64>,
    /// Points for each centimetre that the player moves on the level.
    pub per_distance: Sourced<f64>,
    /// Most points for the distance, if there is a limit.
    pub most_for_distance: Sourced<Option<f64>>,
    /// Points for the strafes of the player, if it gets some.
    pub strafes: Option<Sourced<Strafes>>,
    /// Whether anything that the neutral scenario does not have gives points too.
    pub others: bool,
}

/// Points for each strafe of the player: a time in which it holds a key to one side, until it holds
/// the one to the other side. A strafe gives its time, but at most the last end, times the factor of
/// the first end that it does not reach, or of the last one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strafes {
    /// Ends of the times, in order, each with its factor.
    pub tiers: [Tier; 3],
    /// Whether the keys ahead and back count instead of those to the sides.
    pub ahead: bool,
    /// Whether the time of a strafe only grows while a bot is alive.
    pub needs_bot: bool,
    /// Most points for all strafes, if there is a limit.
    pub most: Option<f64>,
}

/// The end of a range of times of a strafe, with the factor for that range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tier {
    /// Time in seconds at which the range ends.
    pub end: f64,
    /// Points for each second of a strafe that ends in the range.
    pub factor: f64,
}

/// Damage of every hit of the player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitDamage {
    /// Damage of a hit on the body.
    pub body: f64,
    /// Damage of a hit on the head.
    pub head: f64,
}

/// What takes points away. No value is negative.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Losses {
    /// Points that a miss takes away.
    pub per_miss: Sourced<f64>,
    /// Points that each point of damage to the player takes away.
    pub per_damage_taken: Sourced<f64>,
    /// Points that a death of the player takes away.
    pub per_death: Sourced<f64>,
    /// Points that any direct hit on the player takes away.
    pub per_any_direct_taken: Sourced<f64>,
    /// Points that reloading takes away.
    pub per_reload: Sourced<f64>,
    /// Whether the score never falls below zero.
    pub stops_at_zero: bool,
}

/// What the score is multiplied by. Each value is a power: 0 if the score is
/// not multiplied, 0.5 for the square root, and 2 if it is multiplied twice.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Multipliers {
    /// Share of the shots that hit.
    pub accuracy: Sourced<f64>,
    /// Share of the possible damage that was done.
    pub damage_efficiency: Sourced<f64>,
    /// Share of the possible kills that were made.
    pub kill_efficiency: Sourced<f64>,
    /// Share of the hits that were on the head.
    pub critical_rate: Sourced<f64>,
    /// Damage that was done.
    pub damage_done: Sourced<f64>,
    /// Kills for each death.
    pub kills_per_death: Sourced<f64>,
    /// Real seconds left at the end of a run.
    pub time_left: Sourced<f64>,
}

/// The bots of a scenario.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bots {
    /// How many bots there are at the same time, at least 1.
    pub count: i32,
    /// The different bots, at least one. If they appear in turn or in rounds, the same one may
    /// be there several times.
    pub kinds: Vec<BotKind>,
    /// How many of its turns make up the list of each place, before it begins anew. Empty if the places have no lists of their own.
    pub turns: Vec<usize>,
    /// Which bot appears next.
    pub order: Order,
    /// Whether they all appear at once, and again at once as soon as all of them are dead.
    pub together: bool,
}

/// What decides which bot appears at the next spawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Order {
    /// The same bot comes back each time, so there is always the same number of
    /// each one.
    #[default]
    Fixed,
    /// Every spawn picks a bot at random by its weight.
    Random,
    /// The bots follow each other in their order.
    InTurn,
    /// Each bot appears once in a round before any of them comes back. A bot with a greater weight tends to
    /// come earlier in it. The places have rounds of their own if the bots have weights for each place.
    Rounds,
}

impl Bots {
    /// Adds a bot that can be at one of the places, or raises its weight there if it is in the list already.
    /// Names that only differ in case are the same bot.
    pub fn add(&mut self, name: &str, weight: f64, place: usize) {
        let is_same = |kind: &BotKind| kind.name.eq_ignore_ascii_case(name);
        let index = self.kinds.iter().position(is_same);
        let index = index.unwrap_or_else(|| {
            self.kinds.push(BotKind {
                name: name.to_owned(),
                weight: 0.0,
                places: Vec::new(),
                profile: None,
            });
            self.kinds.len() - 1
        });
        let kind = &mut self.kinds[index];
        kind.weight += weight;
        if kind.places.len() <= place {
            kind.places.resize(place + 1, 0.0);
        }
        kind.places[place] += weight;
    }
}

/// A bot, and how often it is in the scenario.
#[derive(Debug, Clone, PartialEq)]
pub struct BotKind {
    /// Name of the bot.
    pub name: String,
    /// How often it appears compared to the others, more than 0.
    pub weight: f64,
    /// How often it appears at each of the places compared to the others there. It never does at those that are
    /// missing. This is empty if all places are alike. If the bots appear in turn and each place has a list of its own, these lists are one here: the first bot of each
    /// place, then the second of each, and so on.
    pub places: Vec<f64>,
    /// The bot itself, if the reader knows more than the name.
    pub profile: Option<Sourced<Bot>>,
}

impl BotKind {
    /// Returns how often it appears at one of the places compared to the others there.
    pub fn weight_at(&self, place: usize) -> f64 {
        if self.places.is_empty() {
            self.weight
        } else {
            self.places.get(place).copied().unwrap_or_default()
        }
    }
}
