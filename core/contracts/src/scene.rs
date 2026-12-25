//! What somebody sees of a scenario (docs/app.md).

use super::run::Talk;
use super::scenario::profiles::Half;
use super::score::Score;
use serde::Serialize;

/// What somebody wants to see of a scenario, in real seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wish {
    /// For how many seconds it is played.
    pub time: f64,
    /// Seconds after which each bot dies that is still alive, if somebody kills them.
    pub life: Option<f64>,
    /// The number from which all chance comes.
    pub seed: u64,
}

/// What somebody does with a scenario.
pub enum Show<'a> {
    /// Watches it for a while.
    Watch(Wish),
    /// Plays it.
    Play {
        /// The number from which all chance comes.
        seed: u64,
        /// Takes what happened, and gives what the player does next.
        talk: &'a mut Talk<'a>,
    },
}

/// A scenario that has been played.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scene {
    /// What is solid or visible in the map.
    pub solids: Vec<Thing>,
    /// The zones of the map.
    pub zones: Vec<Thing>,
    /// The eyes of the player.
    pub eyes: [f32; 3],
    /// Where the player looks first.
    pub ahead: [f32; 3],
    /// The kinds of bots.
    pub bots: Vec<Cast>,
    /// The weapon in the hand of the player, if it is known.
    pub arms: Option<Arms>,
    /// What the points of a run come to, if that is known.
    pub score: Option<Score>,
    /// Real seconds until the run ends, if it does.
    pub time_limit: Option<f64>,
    /// Kills that end the run, if any number does.
    pub kill_limit: Option<f64>,
    /// How many moments of each real second are written down.
    pub rate: f64,
    /// For each bot that can be there at the same time, what it is and where, six numbers for each moment: the
    /// number of its kind, or -1 while there is none, its middle, and how wide and how high it is, as multiples
    /// of what its kind is.
    pub tracks: Vec<Vec<f32>>,
    /// The eyes of the player, three numbers for each moment, if the scenario moves a player who touches no key.
    pub player: Vec<f32>,
    /// Whether the player always stays at the same place.
    pub is_fixed: bool,
    /// Seconds of the game from one frame to the next.
    #[serde(skip)]
    pub frame: f64,
    /// For each of these bots, what it presses in each frame, if it is there and has keys. Only who saves movement needs
    /// that, so the page does not get it.
    #[serde(skip)]
    pub keys: Vec<Vec<Option<Press>>>,
}

/// What a scenario looks like to the player, for comparing it with others (docs/app.md, "Similar"). All angles are in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Traits {
    /// The angle that a target covers from side to side.
    pub size: f64,
    /// How many targets are there at the same time.
    pub count: f64,
    /// The angle around the middle of all targets that most of them stay within.
    pub area: f64,
    /// The angle by which targets move in a real second.
    pub speed: f64,
    /// How often a target turns around in a real second.
    pub turns: f64,
    /// Metres from the player to the targets.
    pub distance: f64,
    /// Real seconds of hits until a target dies, if they die and that is known.
    pub kill_time: Option<f64>,
    /// The share of the points that is left with 80% accuracy, if that is known.
    pub kept: Option<f64>,
}

/// What a bot presses in a frame, as if it was a player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Press {
    /// Where it goes to the sides, if it does. The first half is to the left.
    pub sideways: Option<Half>,
    /// Where it goes ahead or back, if it does. The first half is ahead.
    pub forward: Option<Half>,
    /// Whether it holds the key for jumping, or for flying up.
    pub jumps: bool,
    /// Whether it holds the key for crouching, or for flying down.
    pub crouches: bool,
}

/// Something in the map.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Thing {
    /// What it does: `wall`, `glass`, `clip`, `shots`, `scenery`, `hurt`, `move` or `throw`.
    pub kind: &'static str,
    /// Its flat sides, each with its corners in their order.
    pub sides: Vec<Vec<[f32; 3]>>,
    /// Its red, green and blue from 0 to 255, if they are known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<[u8; 3]>,
}

/// A weapon as far as somebody can play with it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Arms {
    /// Its name.
    pub name: String,
    /// The damage of each bullet to the body and to the head.
    pub damage: [f64; 2],
    /// The bullets of a shot.
    pub bullets: f64,
    /// Real seconds from one shot to the next.
    pub interval: f64,
    /// Whether it goes on shooting while the button is held.
    pub is_automatic: bool,
    /// Largest angle in degrees between the crosshair and a bullet.
    pub spread: f64,
    /// How far bullets reach, if that is limited.
    pub reach: Option<f64>,
    /// What it shoots, if a shot does not hit at once.
    pub projectile: Option<Bullet>,
}

/// What flies out of a weapon, with real seconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Bullet {
    /// Its speed.
    pub speed: f64,
    /// The speed down that it gains in a second.
    pub gravity: f64,
    /// Its radius.
    pub radius: f64,
    /// The radius of its explosion when it hits a bot, or 0.
    pub blast: f64,
}

/// A kind of bot.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cast {
    /// Its name.
    pub name: String,
    /// Its shape: `sphere`, `cylinder` or `box`.
    pub shape: &'static str,
    /// Its radius, or half its width.
    pub radius: f32,
    /// Its height.
    pub height: f32,
    /// The radius of its head and how high the middle of that is above the middle of the body, if it has one.
    pub head: Option<[f32; 2]>,
    /// Whether it is no target and only helps the others.
    pub is_helper: bool,
    /// Its health.
    pub health: f64,
    /// Whether nothing takes health away.
    pub is_invincible: bool,
    /// Whether hits on the body do nothing.
    pub only_headshots: bool,
    /// Whether it does not move before the first hit.
    pub waits: bool,
}
