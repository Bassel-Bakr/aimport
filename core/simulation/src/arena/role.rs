//! What a scenario says about its characters (docs/porting-followup.md, C-107).

use super::adapting::Adapting;
use super::aim::Sight;
use super::arms::Arm;
use super::bodies::Build;
use super::health::Vigor;
use super::jolts::Sway;
use super::lives::Terms;
use super::score::Worth;
use super::skins::Model;
use super::turns::Cast;
use crate::zones::figure::Kind;
use crate::zones::pilot::Nature;
use geometry::space::Point;
use std::sync::Arc;

/// How much room a character needs where it appears.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Room {
    /// The radius of its body.
    pub width: f64,
    /// How far all others have to be away.
    pub apart: f64,
    /// The least and the most that it is away from its place.
    pub offset: [Point; 2],
    /// How far it is above that.
    pub lift: f64,
    /// Whether it moves through others, so that nobody is in its way.
    pub is_loose: bool,
}

/// The view of a player in which no bots appear.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Gaze {
    /// How wide it is.
    pub angle: f64,
    /// How far it reaches.
    pub distance: f64,
    /// Whether bots appear in it instead.
    pub is_inverted: bool,
}

/// What else a character is like.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Traits {
    /// For how long nothing hurts it after it has appeared.
    pub protection: f64,
    /// How far hits push it compared to others.
    pub lightness: f64,
    /// How much of the damage that it does it gets as health, in percent.
    pub theft: f64,
    /// How much health it gets for a kill.
    pub bounty: f64,
    /// How long no key for an ability works after another one.
    pub patience: f64,
    /// Whether it has a jetpack.
    pub jets: bool,
    /// Whether it gets up by its jump key, by a jetpack or by a way of flying that does not follow its view.
    pub climbs_by_key: bool,
    /// Whether nobody gets a kill for it (offset 472 of `GotKillCredit` of the Blueprint `FPSCharacter`).
    pub is_uncounted: bool,
    /// How its view goes down and up when it lands, if it is a player.
    pub sway: Sway,
    /// How far behind its eyes, to its right and above them its camera is, if that is not in them (`ThirdPersonCamera`, `TPSArmLength` and
    /// `TPSOffset` of KovaaKs, 0x141071380). What hangs on its eyes stays level then.
    pub behind: Option<[f64; 3]>,
}

/// What the controller of a bot gets from its profile.
#[derive(Debug, Clone)]
pub struct Brain {
    /// How it moves.
    pub nature: Arc<Nature>,
    /// How it aims.
    pub sight: Arc<Sight>,
    /// Whether it does not aim.
    pub is_aimless: bool,
    /// Whether it finds its targets through walls.
    pub sees_through: bool,
    /// Whether no bot takes it as a target.
    pub is_untargetable: bool,
}

/// The weapons of a character. All lists have the same order.
#[derive(Debug, Clone, Default)]
pub struct Arsenal {
    /// The weapons. A place is empty if the scenario does not have what it names.
    pub arms: Vec<Option<Arc<Arm>>>,
    /// How likely a bot takes each of them. A place without a name has no weight, but one whose weapon is not there has.
    pub weights: Vec<Option<f64>>,
    /// The weapons that only its abilities shoot, in the order of their numbers.
    pub guns: Vec<Option<Arc<Arm>>>,
    /// How a bot aims with each of them.
    pub sights: Vec<Arc<Sight>>,
    /// How it aims if it takes none, if it is a bot.
    pub usual: Option<Arc<Sight>>,
    /// How long a bot keeps one of them.
    pub pause: f64,
    /// Whether a bot uses them.
    pub uses_weapons: bool,
    /// How much ammunition those get who kill it.
    pub gift: f64,
}

/// What a character leaves behind as it dies (0x14106b440).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Corpse {
    /// Nothing, because its model forbids that (`Set_AllowGibbing`).
    Nothing,
    /// A body with nothing on it that the physics could move.
    Stiff,
    /// A body that falls, as that of a character without any model does (`S_Endo`).
    #[default]
    Loose,
}

/// A bot of a rotation, or the player.
pub struct Member<'a> {
    /// The name of its character, by which places know it.
    pub name: String,
    /// The number of the bot in its rotation whose character it has. That is its own one, unless it keeps that of the last one.
    pub whose: usize,
    /// Whether the scenario has no profile of its character, so that a bot of a rotation keeps that of the last one (0x14106f7a0).
    pub keeps: bool,
    /// The number of its kind among the bots of the scenario, by which the app knows it.
    pub role: Option<usize>,
    /// How it moves.
    pub kind: Kind<'a>,
    /// What its body is made of.
    pub build: Build,
    /// The model that shots hit instead, if its profile wants that (`MeshHitDetection`).
    pub model: Option<Model>,
    /// The model that it only shows, while shots hit its shapes. It counts for a bot whose rotation has one that is hit at its model, because the bones
    /// go on meanwhile, or stay for a bot whose own model is made of shapes. A character without a profile has its first mesh here, which shots hit on top
    /// of its shapes.
    pub shown: Option<Model>,
    /// What it leaves behind as it dies, if its model decides that. Else that stays as it was.
    pub corpse: Option<Corpse>,
    /// The names of the models of its weapons, by their places. An empty place has none.
    pub looks: Vec<Option<String>>,
    /// How far the model that somebody sees is above the middle of its body, if it shows one. For one that is made of shapes, that of the last model
    /// with bones counts.
    pub lift: Option<f64>,
    /// How much it can take.
    pub vigor: Vigor,
    /// How it comes back.
    pub terms: Terms,
    /// How much room it needs.
    pub room: Room,
    /// The view in which no bots appear, if it is a player with one.
    pub gaze: Option<Gaze>,
    /// What else it is like.
    pub traits: Traits,
    /// Its weapons.
    pub arsenal: Arsenal,
    /// Whether only hits of its head hurt it.
    pub needs_head: bool,
    /// Its controller, if it is a bot.
    pub brain: Option<Brain>,
    /// Whether the scenario lacks something of it, so that its slot is empty from its turn on (0x141034ee0).
    pub is_missing: bool,
}

/// A place in the list of the characters of a scenario.
pub struct Slot<'a> {
    /// The bots that take it one after the other.
    pub members: Vec<Member<'a>>,
    /// Those of them again that keep the character of the last one, each with that of every one of them. All others have none, and the list is empty if
    /// nobody does that.
    pub heirs: Vec<Vec<Member<'a>>>,
    /// How they follow each other, if there are several.
    pub cast: Option<Cast>,
    /// How many names of dodge profiles they have together.
    pub names: usize,
    /// The number of their team, or 0 if they have none.
    pub team: i32,
    /// How many lives they have together, or 0 if there is no end of them.
    pub lives: i64,
    /// Whether the scenario has a bot or a whole rotation for it. If not, its controller only gets its step with its first place (0x141034ee0 and
    /// 0x14102f7a0), and it begins with the last one of its members.
    pub has_file: bool,
    /// Whether the game puts on its model anew and sets its sizes once more as a run begins, as it does with the player if the scenario has
    /// `DisableCharacterSkinOverrides` (0x1411df0b0).
    pub is_refitted: bool,
}

impl Slot<'_> {
    /// Returns the team as places know it, which is the lowest byte of its number. Each bit of that stands for a team of the places, so
    /// that team 3 uses those of the teams 1 and 2 (0x141110c60 and 0x14111ab10).
    pub fn mask(&self) -> u8 {
        let [mask, ..] = self.team.to_le_bytes();
        mask
    }
}

/// What the game makes of a scenario as it loads it for free play, before the run begins (0x14109f560 and 0x1411df3c0).
#[derive(Clone, Copy)]
pub enum Prelude<'a> {
    /// Its map and all of its bots, because it is a challenge (`IsChallenge`).
    Whole,
    /// No map, and only the first one of `BotCharacters`, if the scenario has a profile for that.
    Lone(Option<&'a Slot<'a>>),
}

/// What ends a run, how fast it goes, and what counts in it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Limits {
    /// The damage that somebody took. 0 does not end it.
    pub damage: f64,
    /// How often the player killed. 0 does not end it.
    pub kills: u32,
    /// How many seconds of the player are left at its start (0x1411e9170).
    pub time: f64,
    /// How many of these he gets for a kill.
    pub refill: f64,
    /// For how many seconds the shots of an automatic weapon do not count after a kill.
    pub spare: f64,
    /// How many seconds of the game are in one of these.
    pub speed: f64,
    /// How the scenario changes its bots.
    pub adapting: Adapting,
    /// What gives and takes points.
    pub worth: Worth,
}
