//! What a player and a run of a scenario tell each other (docs/app.md).

use std::pin::Pin;

use serde::{Deserialize, Serialize};

/// Something that may have to wait for the player.
pub type Later<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// Takes what happened, and returns what the player does next, or nothing at the end.
pub type Talk<'a> = dyn FnMut(Vec<Moment>) -> Later<'static, Option<Turn>> + 'a;

/// What a player does.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Turn {
    /// Until when.
    pub until: f64,
    /// Where the player looks, as an angle to the right of the x axis.
    pub yaw: f64,
    /// How much the keys lead ahead and to the right, from -1 to 1.
    pub keys: [f64; 2],
    /// Whether the jump key is held.
    pub jumps: bool,
    /// What the shots hit since the last turn.
    pub hits: Vec<Hit>,
}

/// A hit on a bot.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Hit {
    /// The place of the bot in the list.
    pub slot: usize,
    /// The number of the bot.
    pub number: u64,
    /// The health that it takes away.
    pub damage: f64,
    /// When it happened.
    pub time: f64,
}

/// Where everything is at one moment.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Moment {
    /// When that is.
    pub time: f64,
    /// The eyes of the player, unless nobody can appear.
    pub eyes: Option<[f32; 3]>,
    /// How often the player has died.
    pub deaths: u32,
    /// The part of the player's health that is left.
    pub health: f32,
    /// What the bots have shot since the moment before.
    pub shots: Vec<Shot>,
    /// The bots at each place of the list.
    pub bots: Vec<Option<Seen>>,
}

/// A bot at one moment.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Seen {
    /// Its number among all that have appeared.
    pub number: u64,
    /// The number of its kind.
    pub kind: usize,
    /// The middle of its body.
    pub place: [f32; 3],
    /// How wide and how high it is, as multiples of what its kind is.
    pub size: [f32; 2],
    /// The health that it has left.
    pub health: f32,
}

/// The begin of a run.
#[derive(Debug, Serialize)]
pub struct Start {
    /// Its number.
    pub number: u64,
    /// Where everything is at first.
    pub moments: Vec<Moment>,
}

/// A shot of a bot, as a line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Shot {
    /// Where it began.
    pub from: [f32; 3],
    /// Where it led.
    pub to: [f32; 3],
}
