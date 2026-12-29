//! Which sequences the animations of KovaaKs play when, in `constants/kovaaks/poses.json` (docs/porting-followup.md, C-111). `S_MesoFPSChar_ABP` and
//! `S_AnimeFPSChar_ABP` have the same rules. The sequences themselves are in the files of the game.

use super::Bounds;
use constants::Numbers;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The rules.
pub(super) static POSES: Numbers<Rules> = Numbers::new("kovaaks/poses");

/// Reads the rules.
pub(crate) fn load() {
    POSES.load();
}

/// What both classes of animations do.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rules {
    /// What the names of the files of each class begin with. All other names here come after that.
    pub classes: BTreeMap<String, String>,
    /// The sequences for standing: upright and crouched.
    pub stands: [String; 2],
    /// The sequences for turning on the spot: to the right and to the left.
    pub turns: [String; 2],
    /// The sequence for the air, of which the game always shows a single moment.
    pub jump: String,
    /// The sequence that moves this a bit.
    pub floats: String,
    /// The blend spaces for running ahead and for running back, each time upright and crouched.
    pub walks: [[String; 2]; 2],
    /// The blend spaces for each kind of weapon in the hands.
    pub guns: Vec<String>,
    /// The number of the kind of each weapon, by the name of its model (`GetCurrentWeaponType` and `EnumToPoseIndex`).
    pub weapons: BTreeMap<String, usize>,
    /// The name of the model that shows nothing, which a character without a weapon has too.
    pub empty: String,
    /// The name of the model that all others have.
    pub other: String,
    /// The kind of weapon for which the left hand does not reach for the right one.
    pub apart: usize,
    /// The numbers that the rules of the states compare with.
    pub bounds: Bounds,
    /// How many seconds each change between two states takes, in the order of [`super::WAYS`].
    pub changes: [[f64; 3]; 4],
    /// How many changes can begin in a frame.
    pub most: usize,
    /// How many seconds a change of the kind of weapon takes.
    pub gun_change: f64,
    /// How many seconds a change of the side takes to which it turns.
    pub turn_change: f64,
    /// How many times as fast it runs, upright and crouched.
    pub paces: [f64; 2],
    /// What the blend spaces for running ahead take for the highest speed.
    pub stride: f64,
    /// After how many seconds the left hand finds a new weapon.
    pub late: f64,
    /// How it turns on the spot.
    pub turning: Turning,
}

/// How a character turns on the spot.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Turning {
    /// How fast it follows what its player does, as a share of the way in a second.
    pub pace: f64,
    /// The least and the highest pace of the sequence.
    pub ends: [f64; 2],
    /// How much of the pose there is at most.
    pub most: f64,
    /// How much less of it there is when it crouches.
    pub crouched: f64,
    /// The angle of its waist to both sides at which it goes on turning as fast as before.
    pub stops: f64,
}

impl Rules {
    /// Returns the name of the model of a weapon as the game understands it, and the number of its kind. The game does not care about capital
    /// letters. All that it does not know are pistols.
    pub fn weapon(&self, name: Option<&str>) -> (&str, usize) {
        let name = name.unwrap_or(&self.empty);
        let mut known = self.weapons.iter();
        let known = known.find(|(own, _)| own.eq_ignore_ascii_case(name));
        let known = known.or_else(|| self.weapons.get_key_value(&self.other));
        known.map_or((&self.other, 0), |(own, kind)| (own.as_str(), *kind))
    }
}
