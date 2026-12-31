//! What a player and a run of a scenario tell each other (docs/app.md).

use std::pin::Pin;

use super::scene::BlockNews;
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
    /// How far up the player looks, as an angle.
    #[serde(default)]
    pub pitch: f64,
    /// How much the keys lead ahead and to the right, from -1 to 1.
    pub keys: [f64; 2],
    /// Whether the keys are held that lead ahead, back, to the left and to the right. Without this, `keys` say it, which hide opposite
    /// ones that are held together.
    #[serde(default)]
    pub held: Option<[bool; 4]>,
    /// Whether the jump key is held.
    pub jumps: bool,
    /// Whether the crouch key is held.
    #[serde(default)]
    pub crouches: bool,
    /// Whether the key for a blink is held.
    #[serde(default)]
    pub blinks: bool,
    /// Whether the player aims down the sights.
    #[serde(default)]
    pub aims: bool,
    /// Hits that do not come from the weapon of the player. The page has none, because the game decides what its shots hit.
    #[serde(default)]
    pub hits: Vec<Hit>,
    /// The keys that the player has pressed or let go of since his last turn, in that order. Without them, those that have changed did so all
    /// at once.
    #[serde(default)]
    pub strokes: Vec<Stroke>,
    /// Whether the key for shooting is held.
    #[serde(default)]
    pub fires: bool,
    /// Whether the key for reloading is held.
    #[serde(default)]
    pub reloads: bool,
    /// The place of the weapon whose key was pressed last, while it is held.
    #[serde(default)]
    pub weapon: Option<usize>,
    /// Whether the key that lets the weapon help to aim is held.
    #[serde(default)]
    pub helps: bool,
    /// The keys of the abilities, with a bit for each that is held. The lowest one is that of the first ability.
    #[serde(default)]
    pub skills: u32,
    /// When the picture was that the player saw at this moment, if somebody shows one between two moments.
    #[serde(default)]
    pub seen: Option<f64>,
    /// How wide the player sees without sights on a 16:9 screen, from left to right in degrees.
    #[serde(default)]
    pub field: Option<f64>,
    /// How many times as wide as high the picture is that the player sees. Without this, it is that of a 16:9 screen.
    #[serde(default)]
    pub wide: Option<f64>,
    /// How many steps the mouse has gone to the right since the run began, however far each of them turns the view.
    #[serde(default)]
    pub steps: f64,
    /// Whether the mouse goes evenly from the last turn to where this one says, as on a page that draws fewer pictures than the game plays
    /// frames. Otherwise it is there from the first frame on, unless a stroke says where it was.
    #[serde(default)]
    pub glides: bool,
    /// Whether the player begins the run again instead of doing anything in it. If its game keeps something of it for the next one, the answer is the begin of that,
    /// whose times count from there. Otherwise the run is over, and the next one has to begin like the first. Only the app says this, never the page.
    #[serde(skip)]
    pub restarts: bool,
}

/// A key that the player presses or lets go of.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Stroke {
    /// What the key is for.
    pub key: Key,
    /// Which weapon or ability it is for, from 0 on.
    #[serde(default)]
    pub index: usize,
    /// Whether the player presses it. Otherwise he lets go of it.
    pub is_down: bool,
    /// When that was, and where the mouse was then. Without this, it was right after what is before it, and `Turn` alone says how long the
    /// key is held.
    #[serde(default)]
    pub at: Option<Glance>,
}

/// Where the mouse was when the player pressed a key or let go of it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Glance {
    /// When that was, by the clock of `Turn::until`.
    pub time: f64,
    /// Where the player looked, as an angle to the right of the x axis.
    pub yaw: f64,
    /// How far up the player looked, as an angle.
    pub pitch: f64,
    /// How many steps the mouse had gone to the right since the run began.
    #[serde(default)]
    pub steps: f64,
}

/// What a key is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    /// Jumping.
    Jump,
    /// Crouching.
    Crouch,
    /// The sights.
    Sights,
    /// Shooting.
    Fire,
    /// Reloading.
    Reload,
    /// The help of a weapon.
    Help,
    /// One of the weapons.
    Weapon,
    /// One of the abilities.
    Skill,
    /// Walking ahead, back, to the left and to the right, in the order of `Turn::held`.
    Way,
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
    /// The blocks of the map that have changed since the moment before.
    pub blocks: Vec<BlockNews>,
    /// The eyes of the player, unless nobody can appear.
    pub eyes: Option<[f32; 3]>,
    /// When the run ends, if the rules of the game decide that while it goes on.
    pub ends: Option<f64>,
    /// Where the player looked as this life began, if the game decides that.
    pub ahead: Option<[f32; 3]>,
    /// How often the player has died.
    pub deaths: u32,
    /// The part of the player's health that is left.
    pub health: f32,
    /// The number of the weapon that the player has: 0 for the own one, and otherwise its place among the others of the scene.
    pub arm: usize,
    /// The score so far, if something counts it.
    pub score: Option<f64>,
    /// What the bots have shot since the moment before.
    pub shots: Vec<Shot>,
    /// The bots at each place of the list.
    pub bots: Vec<Option<Seen>>,
    /// What the player sees, if the game decides more of that than his mouse does.
    pub view: Option<View>,
    /// The rays that the player has shot since the moment before.
    pub volleys: Vec<Shot>,
    /// What the shots of the player have hit since the moment before.
    pub strikes: Vec<Strike>,
    /// How many shots of the player the game has counted since the begin for the accuracy that it shows, and how many of them as hits.
    pub counted: [u32; 2],
    /// What the shots of all weapons of the player have done since the begin, if the game shows that.
    pub sums: Option<Sums>,
    /// The bullets that are left in the magazine, and how many it holds, if it ever gets empty.
    pub ammo: Option<[i32; 2]>,
    /// Where the things are that the player has shot and that still fly, and their radius.
    pub balls: Vec<[f32; 4]>,
}

/// What the shots of all weapons of a player have done, as far as they count.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Sums {
    /// How many there were.
    pub shots: u32,
    /// How many of them were hits.
    pub hits: u32,
    /// Their damage.
    pub damage: f64,
    /// The damage that they could have done.
    pub possible: f64,
}

/// Something of the player that has hit a bot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Strike {
    /// The place of the bot in the list.
    pub slot: usize,
    /// The number of the bot.
    pub number: u64,
    /// The health that it takes away.
    pub damage: f32,
    /// Whether it hit the head.
    pub is_head: bool,
    /// Whether the bot died of it.
    pub is_kill: bool,
}

/// What the camera of a player shows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct View {
    /// Where the camera is.
    pub place: [f32; 3],
    /// How far it is turned to the right of the x axis, up, and to its right side, as angles.
    pub turns: [f32; 3],
    /// How large it shows things because of the sights, as a part of what it shows without them: the tangent of half of its angle over the
    /// tangent without sights.
    pub zoom: f32,
    /// How far the mouse turns it because of the sights, as a part of what it does without them.
    pub pace: f32,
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
    /// How it is turned, as in `Scene::turns`, if somebody can see that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<[f32; 5]>,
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

/// A shot, as a line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Shot {
    /// Where it began.
    pub from: [f32; 3],
    /// Where it led.
    pub to: [f32; 3],
}
