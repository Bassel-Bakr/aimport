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
    /// How many frames the game has in each picture of 1/60 s, if not as many as usual.
    pub frames: Option<u32>,
    /// Whether nothing counts that only a computer with the installed game knows, such as its models. Every run on which a conversion depends is like that, so that it becomes the same
    /// everywhere.
    pub is_plain: bool,
    /// Whether its frames are as uneven as on a real computer, by the chance of the seed. That is for somebody who watches. Whoever measures or compares something needs even ones, or chance decides that too.
    pub is_uneven: bool,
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

/// The camera of a game after the first frame of a run.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Seat {
    /// Where it is, measured from the eyes.
    pub place: [f32; 3],
    /// How far it is turned to the right of the x axis, up, and to its right side, as angles.
    pub turns: [f32; 3],
    /// The radius of the player's body, which it sees if it is not in the eyes.
    pub radius: f32,
    /// How far the middle of that is below the eyes.
    pub depth: f32,
}

/// A scenario that has been played.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scene {
    /// What is solid or visible in the map.
    pub solids: Vec<Thing>,
    /// The zones of the map.
    pub zones: Vec<Thing>,
    /// The blocks of the map that change during a run.
    pub blocks: Vec<Block>,
    /// The eyes of the player.
    pub eyes: [f32; 3],
    /// Where the player looks first.
    pub ahead: [f32; 3],
    /// The kinds of bots.
    pub bots: Vec<Cast>,
    /// The weapon in the hand of the player, if it is known.
    pub arms: Option<Arms>,
    /// The other weapons that the rules of the game can give the player, from the number 1 on. A moment of a run says which one it is.
    pub others: Vec<Option<Arms>>,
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
    /// For each of these bots, how it is turned, five numbers for each moment: the quaternion of its turn with the part without an axis last, and how wide a box
    /// is from its left to its right side, as a multiple of its mean width. From its front to its back, it is as much narrower or wider. There are none for a
    /// bot that looks the same from all sides all the time.
    pub turns: Vec<Vec<f32>>,
    /// The eyes of the player, three numbers for each moment, if the scenario moves a player who touches no key.
    pub player: Vec<f32>,
    /// Whether the player always stays at the same place.
    pub is_fixed: bool,
    /// The narrowest and the widest view that the scenario allows, as degrees from left to right on a 16:9 screen, if it limits that.
    pub fields: Option<[f32; 2]>,
    /// How far behind the eyes the camera of the game can be, and how far above them the point is from which that counts, if somebody who plays may move it there.
    pub camera: Option<[f32; 2]>,
    /// Where the camera of the game is once a run has begun, and where it looks, if the game was asked. Otherwise, it is in the eyes and looks ahead.
    pub seat: Option<Seat>,
    /// Whether shots of somebody who plays meet the bots where the picture showed them, even between two moments. Otherwise, only the
    /// last moment counts.
    pub looks_back: bool,
    /// What the scenario has and nobody plays yet, for the player to read.
    pub unplayed: Vec<String>,
    /// Seconds of the game from one frame to the next.
    #[serde(skip)]
    pub frame: f64,
    /// For each of these bots, what it presses in each frame, if it is there and has keys. Only who saves movement needs
    /// that, so the page does not get it.
    #[serde(skip)]
    pub keys: Vec<Vec<Option<Press>>>,
}

/// A block of the map that changes during a run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Block {
    /// What it consists of where nothing has moved, turned or stretched it, and what it does.
    pub things: Vec<Thing>,
    /// How it is at first.
    pub state: BlockState,
    /// How it changes while somebody watches.
    pub changes: Vec<BlockChange>,
}

/// A change of a block of the map while somebody watches.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockChange {
    /// The number of the moment from which on it is so.
    pub moment: usize,
    /// How it is then.
    pub state: BlockState,
}

/// A block of the map that has changed during a run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockNews {
    /// Its number among the blocks that can.
    pub number: usize,
    /// How it is now.
    pub state: BlockState,
}

/// How a block of the map is that changes during a run.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct BlockState {
    /// Where its origin is.
    pub place: [f32; 3],
    /// Where its own axes lead, and how long a unit of each is.
    pub axes: [[f32; 3]; 3],
    /// Whether somebody sees it.
    pub is_seen: bool,
    /// Whether it stops shots and does something.
    pub is_solid: bool,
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
    /// What it does: `wall`, `glass`, `clip`, `shots`, `scenery`, `hurt`, `move`, `throw`, `pad` for something that throws and that nobody sees, or `unseen` for something that stops everything and that nobody sees.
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
    /// Whether it moves and the run ends when the player hits or touches it.
    pub is_deadly: bool,
}
