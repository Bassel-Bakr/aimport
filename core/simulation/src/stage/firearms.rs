//! What a weapon of the player does when its key is held (`AB_C_Trainer`, docs/app.md).

use super::Stage;
use super::containers::Ease;
use super::customs::Toss;
use physics::walls::Rule;

/// A weapon in the hands of the player.
#[derive(Debug, Clone, PartialEq)]
pub struct Firearm {
    /// What a click does, if it does anything.
    pub mode: Option<Mode>,
    /// What a shot does that is under way already, for example by the timer of the last weapon. The game takes the name of the category in any case there (22029 to 22137), but not for a click (32604 to
    /// 32982).
    pub pulls: Option<Mode>,
    /// Whether it shoots rays or something that flies.
    pub shoots: bool,
    /// How many bullets one that shoots once has. All weapons have these numbers, because the player can get another one in the middle of a shot.
    pub bullets: i32,
    /// The bullets of a burst, and the seconds between them.
    pub burst: (u32, f64),
    /// Seconds from one shot to the next.
    pub interval: f64,
    /// Bullets until it reloads.
    pub ammo: i32,
    /// Whether it never does.
    pub is_endless: bool,
    /// The shortest and the longest time for that.
    pub reload: [f64; 2],
    /// What a hit and what a kill put back.
    pub refills: [Refill; 2],
    /// Half of the angle of the cone of its bullets in degrees, first for a player who stands still, and then for one at the highest speed.
    pub spread: [f64; 2],
    /// By what this is multiplied: first upright and then crouched, each time from the hip and with the sights.
    pub spread_factors: [[f64; 2]; 2],
    /// The highest speed of the player, in the same order.
    pub speeds: [[f64; 2]; 2],
    /// How it turns the view.
    pub recoil: Recoil,
    /// How its bullets fly, if they do not hit at once.
    pub toss: Option<Toss>,
}

impl<'a, R: Rule> Stage<'a, R> {
    /// Returns what the weapon that the player has now does, if the rules say that.
    pub(crate) fn firearm(&self) -> Option<&'a Firearm> {
        self.armed()?.firearm.as_ref()
    }
}

/// What a click does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    /// It shoots one bullet, and goes on as long as the key is held.
    Auto,
    /// It shoots all its bullets at once.
    Single,
    /// It shoots some bullets one after the other.
    Burst,
}

/// What something puts back into a magazine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refill {
    /// All of it.
    All,
    /// So many bullets.
    Some(i32),
}

/// How a weapon turns the view.
#[derive(Debug, Clone, PartialEq)]
pub struct Recoil {
    /// Whether it does that at all (`EnableRecoil?`).
    pub is_on: bool,
    /// Whether each shot shoots at all places of its pattern (`PREDICTIVE (Multishot)`).
    pub is_split: bool,
    /// How far each of these is to the right of the first one and above it, as parts of the way ahead.
    pub places: Vec<[f64; 2]>,
    /// Where to, after each shot.
    pub kick: Kick,
    /// By what that is multiplied: first upright and then crouched, each time from the hip and with the sights.
    pub scales: [[f64; 2]; 2],
    /// How much of a turn passes in a second, below 0 for one that is over at once.
    pub rate: f64,
    /// How evenly it goes.
    pub ease: Ease,
    /// How the view goes back, if it does.
    pub back: Option<Back>,
}

/// Where a weapon turns the view.
#[derive(Debug, Clone, PartialEq)]
pub enum Kick {
    /// Chance decides that within two ranges of degrees, first to the right and then up.
    Random([[f64; 2]; 2]),
    /// It goes from point to point.
    Path(Path),
}

/// The points to which a weapon turns the view one after the other.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// How far each of them is to the right and up, in degrees.
    pub points: Vec<[f64; 2]>,
    /// The first of the points that come again and again after the last one, and the one before which they end.
    pub ring: [i32; 2],
    /// Whether the bullets also fly as far off the middle of the view as it has turned.
    pub leads: bool,
}

/// How the view goes back after a turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Back {
    /// How long after the end of a turn it begins.
    pub pause: f64,
    /// How much of that passes in a second.
    pub rate: f64,
    /// How evenly it goes.
    pub ease: Ease,
}

impl Recoil {
    /// Tells whether a shot shoots at all places of the pattern now.
    pub(crate) fn splits(&self) -> bool {
        self.is_on && self.is_split
    }

    /// Tells whether bullets fly as far off the middle of the view as it has turned.
    pub(crate) fn leads(&self) -> bool {
        matches!(&self.kick, Kick::Path(path) if path.leads)
    }

    /// Tells whether the view goes back after shots.
    pub(crate) fn goes_back(&self) -> bool {
        self.is_on && self.back.is_some()
    }
}
