//! Shared scenario model, independent of either game. Every value records the
//! source keys it came from, so a writer can report what became of them.
//!
//! It only has the settings that are converted so far: the session, the score
//! and the kill limit, and the names of the map, character and bots.

/// A value and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Sourced<T> {
    /// The value itself.
    pub value: T,
    /// Keys in the source file that decided the value.
    pub keys: Vec<&'static str>,
    /// Ways in which the value may differ from what the source means.
    pub caveats: Vec<&'static str>,
}

impl<T> Sourced<T> {
    /// Builds a value that means the same as its source.
    pub fn new(value: T, keys: &[&'static str]) -> Self {
        Self {
            value,
            keys: keys.to_vec(),
            caveats: Vec::new(),
        }
    }

    /// Adds a caveat, unless it is there already, and the key that causes it.
    pub fn add_caveat(&mut self, key: &'static str, caveat: &'static str) {
        if !self.caveats.contains(&caveat) {
            self.keys.push(key);
            self.caveats.push(caveat);
        }
    }
}

/// A scenario.
#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    /// Length of a run in seconds.
    pub time_limit: Sourced<f64>,
    /// Whether a run goes on after the time limit.
    pub infinite_time: Sourced<bool>,
    /// Speed of the game, where 1 is normal.
    pub time_scale: Sourced<f64>,
    /// Number of kills that ends a run. It may have a fraction, which only the
    /// next whole kill reaches.
    pub kill_limit: Sourced<Option<f64>>,
    /// What gives and takes points.
    pub points: Points,
    /// How the accuracy changes the score.
    pub accuracy: Sourced<Accuracy>,
    /// Name of the player's character.
    pub character: Sourced<String>,
    /// Name of the map.
    pub map: Sourced<String>,
    /// Bots by the number of slots they fill. There is at least one.
    pub bots: Sourced<Vec<BotSlots>>,
}

/// What gives and takes points. No value is negative.
#[derive(Debug, Clone, PartialEq)]
pub struct Points {
    /// Points for a kill.
    pub per_kill: Sourced<f64>,
    /// Points for a hit on the body.
    pub per_body_hit: Sourced<f64>,
    /// Points for a hit on the head.
    pub per_headshot: Sourced<f64>,
    /// Points that a miss takes away.
    pub lost_per_miss: Sourced<f64>,
    /// Points for each second left at the end of a run. Nothing else gives
    /// points if this does.
    pub per_second_left: Sourced<f64>,
}

/// How the accuracy changes the score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accuracy {
    /// It does not.
    Ignored,
    /// The score is multiplied by the accuracy.
    Multiplies,
    /// The score is multiplied by the square root of the accuracy.
    MultipliesByRoot,
}

/// A bot and how often it is in the scenario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotSlots {
    /// Name of the bot.
    pub name: String,
    /// How many bots of this name there are at the same time.
    pub slots: i32,
}
