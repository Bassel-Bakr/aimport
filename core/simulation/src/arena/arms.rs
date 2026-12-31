//! The weapons of a character (0x141097c80, 0x141085900, 0x141087370, 0x141091260, 0x14108eb30, 0x141085c50 and 0x141080570 in KovaaKs,
//! docs/porting-followup.md, C-109).
//!
//! When a weapon shoots, reloads and charges, and how far its shots spread, is decided in `constants/kovaaks/arms.json`. When a bot takes
//! another one is decided in `constants/kovaaks/change.json`. The code keeps one memory for each weapon.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::aim::Trigger;
use super::health::single;
use super::help::Assist;
use crate::clocks::Clock;
use crate::zones::pilot::places;
use geometry::maths::Maths;
use geometry::space::Point;
use logic::{Ledger, Memory, Program, Rule, When};
use physics::heights::dice::Dice;
use serde::Deserialize;
use std::sync::Arc;

/// The names of what a weapon knows about its character, in the order in which [`Arms::feel`] sets them.
const SENSES: [&str; 12] = [
    "frame",
    "is_alive",
    "uses_weapons",
    "is_stunned",
    "is_blocked",
    "speed",
    "speed.most",
    "is_held",
    "is_player",
    "stands",
    "stoops",
    "world",
];

/// The names of what all weapons of a character know together, in the order of [`Arms::shared`].
const SHARED: [&str; 6] = [
    "sights.wanted",
    "sights.active",
    "sights.moves",
    "sights.share",
    "pace",
    "sights.close",
];

/// The names of the numbers of its spread, first for a character that stands still and then for one that runs.
const SPREADS: [&str; 8] = [
    "still.increase",
    "still.decrease",
    "still.least",
    "still.most",
    "run.increase",
    "run.decrease",
    "run.least",
    "run.most",
];

/// The names of what the rules tell, in the order of [`Told`].
const TELLS: [&str; 9] = [
    "shoot", "again", "burst", "pace", "punch", "swap", "zoom", "shift", "steer",
];

/// The rules for the weapons of a game, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Arming {
    /// All rules.
    program: Program,
    /// What fills a weapon.
    fill: Rule,
    /// What happens to the weapon in the hands of a character that becomes another one, and then to each one that this one has.
    renews: [Rule; 2],
    /// What happens to a weapon that another one takes the place of in the hands.
    hand_over: Rule,
    /// Where it says how often it began to reload.
    reloaded: usize,
    /// What pulls the trigger, and what lets go of it.
    triggers: [Rule; 2],
    /// What happens in each frame, what shoots again in the same one, and what moves its sights before that.
    frames: [Rule; 3],
    /// What begins reloading.
    reload: Rule,
    /// What ends it.
    cancel: Rule,
    /// What a stun of its character does.
    stun: Rule,
    /// What a kill does.
    kill: Rule,
    /// What a frame, putting a weapon away and the keys of the player do to its sights, in the order of [`Look`].
    looks: [Rule; 5],
    /// Where all weapons of a character know the same about it.
    shared: [usize; SHARED.len()],
    /// What happens when a weapon takes the profile of its sights, or its own one again.
    swap: Rule,
    /// Where it says whether it shoots by the profile of its sights, and whether its recoil and its spread are those of its sights (+0x1a98 and
    /// +0x381 of the weapon).
    aims: [usize; 2],
    /// Where it says how many others shoot with it, and whether projectiles explode instead of its next shot when it has loaded the last one of
    /// these.
    others: [usize; 2],
    /// Where it says whether the shot that it has loaded is one from before its character became another one, whether it is one by its
    /// sights, and whether that is its own and not the last one that shoots with it.
    loads: [usize; 3],
    /// What an ability does to the weapon in the hands, in the order of [`Rest`], and how it shoots one of its own.
    grips: [Rule; 5],
    /// Where the time and the ammunition of that are.
    grip: [usize; 2],
    /// Where the things are that a weapon knows about its character.
    senses: [usize; SENSES.len()],
    /// Where the numbers of its spread are.
    spreads: [usize; SPREADS.len()],
    /// Where it says whether projectiles of it are in its list.
    waiting: usize,
    /// Where it says how much ammunition somebody gives who dies.
    gift: usize,
    /// Where it says for how long its shots do not count after a kill, and whether they do not now (+0x29c).
    spare: [usize; 2],
    /// Where the spread and the charge of the last shot are.
    shot: [usize; 2],
    /// Where the spread is now, how long it still needs, whether it reloads, its ammunition and the most of that.
    shown: [usize; 5],
    /// The numbers of what the rules tell.
    tells: [usize; TELLS.len()],
    /// What happens when all shots of a weapon have been sent off, and whether a hit turns the view of a player.
    jolts: [Rule; 2],
    /// Where it says how far it turns the view of its player up and to the right.
    turns: [usize; 2],
    /// Where the number of the next entry in the list of its recoil is, and where that entry comes to.
    kick: [usize; 3],
    /// Where it says how far the entries of that list have turned it up and to the right, and which part of that its player sees.
    lean: [usize; 3],
    /// Where it says how far the player has turned up by himself.
    own: usize,
    /// Where it says which part of the zoom of its sights its player sees, which part of their way the camera has moved, and how far a weapon
    /// without sights lets his mouse turn him.
    scope: [usize; 3],
    /// Where its kind is, whether it charges by itself, how long it still needs and whether its trigger is pulled.
    grasp: [usize; 4],
    /// Where it says whether it is charged now, since when, and how long that takes.
    charges: [usize; 3],
    /// What happens when the help of a player lets go of its trigger.
    loose: Rule,
}

impl TryFrom<Program> for Arming {
    type Error = String;

    /// Finds the names that the simulation uses.
    fn try_from(program: Program) -> Result<Self, String> {
        let rule = |name: &str| program.rule(name);
        let mut tells = [0; TELLS.len()];
        for (tell, name) in tells.iter_mut().zip(TELLS) {
            *tell = program.tell(name)?;
        }
        Ok(Self {
            fill: rule("fill")?,
            triggers: [rule("press")?, rule("release")?],
            frames: [rule("frame")?, rule("pull")?, rule("sights_go_on")?],
            reload: rule("reload")?,
            cancel: rule("cancel")?,
            stun: rule("stun")?,
            kill: rule("kill")?,
            looks: [
                rule("sights")?,
                rule("put_away")?,
                rule("want_sights")?,
                rule("leave_sights")?,
                rule("lower")?,
            ],
            shared: places(&program, SHARED)?,
            swap: rule("swap")?,
            aims: places(&program, ["sights.on", "sights.count"])?,
            others: places(&program, ["shots.more", "bursts.last"])?,
            loads: places(&program, ["load.is_past", "load.sights", "load.is_own"])?,
            renews: [rule("put_down")?, rule("renew")?],
            hand_over: rule("hand_over")?,
            reloaded: program.place("reloads.count")?,
            grips: [
                rule("rest_least")?,
                rule("rest_anew")?,
                rule("rest_only")?,
                rule("ability")?,
                rule("ability_release")?,
            ],
            grip: places(&program, ["grip.time", "grip.rounds"])?,
            senses: places(&program, SENSES)?,
            spreads: places(&program, SPREADS)?,
            waiting: program.place("has_flying")?,
            gift: program.place("ammo.gift")?,
            spare: places(&program, ["spare.time", "is_spared"])?,
            shot: places(&program, ["spread.shot", "part"])?,
            shown: places(&program, ["spread", "rest", "reloads", "ammo", "ammo.most"])?,
            tells,
            jolts: [rule("load_rest")?, rule("punch")?],
            turns: places(&program, ["turn.up", "turn.right"])?,
            kick: places(&program, ["kick.index", "kick.next.up", "kick.next.right"])?,
            lean: places(&program, ["kick.up", "kick.right", "kick.tracking"])?,
            own: program.place("own.up")?,
            scope: places(&program, ["sights.zoom", "sights.shift", "steer"])?,
            grasp: places(&program, ["kind", "is_passive", "rest", "trigger"])?,
            charges: places(&program, ["charges", "since", "charge.full"])?,
            loose: rule("loose")?,
            program,
        })
    }
}

impl Arming {
    /// Returns where a setting is in the rules.
    pub fn place(&self, name: &str) -> Result<usize, String> {
        self.program.place(name)
    }

    /// Lets a weapon know the entry of its recoil that comes next, before it does something that begins with no turn of the view.
    fn prepare(&self, arm: Option<&Arm>, memory: &mut Memory) {
        for place in self.turns {
            memory.set(place, 0.0);
        }
        let [index, next @ ..] = self.kick;
        let kicks = arm.map_or(&[][..], |arm| &arm.kicks);
        let Some(last) = kicks.len().checked_sub(1) else {
            return;
        };
        let kick = kicks[(memory.get(index) as usize).min(last)];
        for (place, value) in next.into_iter().zip(kick) {
            memory.set(place, value);
        }
    }
}

/// How an ability lets the weapon in the hands of its character wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    /// It needs at least some time until its next shot, and its burst begins anew.
    Least,
    /// It needs exactly that time, and its burst begins anew.
    Anew,
    /// It only needs exactly that time.
    Only,
}

/// What happens to the sights of the weapon in the hands of a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    /// A frame passes, in which it raises or lowers them as it wants (0x14107eb30).
    Frame,
    /// It wants another weapon (0x14107e1c0).
    Away,
    /// Its player presses the key for them (0x1410809a0).
    Press,
    /// Its player lets go of that key (0x141080a30).
    Release,
    /// It lowers them (0x141089810).
    Lower,
}

/// The rules by which bots of a game change their weapons.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Changing {
    /// All rules.
    program: Program,
    /// What a new bot does.
    load: Rule,
    /// Where the settings are: whether it does not aim, and after which time it changes its weapon.
    settings: [usize; 2],
    /// Where it knows whether it uses its weapons, and whether the one in its hands reloads.
    senses: [usize; 2],
    /// The numbers of what the rules tell, in the order of [`Change`].
    tells: [usize; 3],
}

/// What a bot does with its weapons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// It takes the first one that it has.
    First,
    /// It draws the next one.
    Draw,
    /// It only aims by its first profile.
    Plain,
}

impl TryFrom<Program> for Changing {
    type Error = String;

    /// Finds the names that the simulation uses.
    fn try_from(program: Program) -> Result<Self, String> {
        Ok(Self {
            load: program.rule("load")?,
            settings: places(&program, ["is_aimless", "pause"])?,
            senses: places(&program, ["uses_weapons", "reloads"])?,
            tells: [
                program.tell("first")?,
                program.tell("draw")?,
                program.tell("plain")?,
            ],
            program,
        })
    }
}

/// The damage of a shot.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Harm {
    /// Its damage from near.
    pub damage: f64,
    /// Up to which distance that counts, from where on the other one does, and that one.
    pub fades: [f64; 3],
    /// The damage without any charge, if it can be charged.
    pub start: Option<f64>,
    /// The factor for hits in the head.
    pub head: f64,
    /// Whether these count as such.
    pub finds_head: bool,
    /// Which part of the damage pushes those that stand, and those in the air.
    pub push: [f64; 2],
    /// The least and the most level push that does not depend on the damage, and the same for the push up.
    pub flat: [[f64; 2]; 2],
    /// For how long it stuns.
    pub stun: f64,
    /// For how long it makes slower, the factor for that, and the lowest one that several hits together have.
    pub slow: [f64; 3],
}

impl Harm {
    /// Returns the damage at a distance with a charge (0x14108cc30).
    pub fn at(&self, distance: f64, charge: f64, is_head: bool) -> f64 {
        let [from, to, far] = self.fades;
        let part = if (from - to).abs() > crate::SIMULATION.arena_arms.least {
            ((distance - from) / (to - from)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let damage = self.damage + (far - self.damage) * part;
        let damage = self
            .start
            .map_or(damage, |start| start + (damage - start) * charge);
        if is_head { damage * self.head } else { damage }
    }
}

/// An explosion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blast {
    /// How far it reaches.
    pub radius: f64,
    /// The damage in its middle, and at its end.
    pub damage: [f64; 2],
    /// The factor for the damage that the one gets who shot.
    pub own: f64,
    /// Whether walls keep it away.
    pub is_stopped: bool,
    /// Whether nobody else gets a kill for whom it kills if that is the one who shot.
    pub forgets: bool,
}

/// How a projectile flies.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Dart {
    /// The least and the most speed ahead, to the right and up.
    pub speed: [Point; 2],
    /// The speed without any charge.
    pub start: Point,
    /// Which part of the speed of the one who shoots it has as well.
    pub own: f64,
    /// The factor for its gravity.
    pub gravity: f64,
    /// After which time it is gone, or 0 if it never is.
    pub time: f64,
    /// Which part of its speed it keeps when it bounces.
    pub bounce: f64,
    /// How often it bounces. Below 0, there is no end of that.
    pub bounces: i64,
    /// By which part of its speed it gets faster in a second, and whether that counts up and down too.
    pub gain: (f64, bool),
    /// Up to which speed it gets no slower or faster.
    pub least: f64,
    /// After which time it explodes, or 0 if it does not wait for one.
    pub fuse: f64,
    /// Whether it is gone at once when it hits somebody, without an explosion.
    pub ends: bool,
    /// After which time it ends when it has hit somebody, and when it has hit a wall.
    pub rests: [f64; 2],
    /// The radius of the ball that everybody sees, which hits nobody.
    pub look: f64,
}

/// How a shot gets to where it leads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Path {
    /// At once.
    Ray {
        /// How far it reaches.
        reach: f64,
        /// Its radius.
        radius: f64,
        /// Whether it goes on through characters.
        pierces: bool,
    },
    /// As something that flies.
    Dart(Dart),
    /// Not at all, because it is of another type. It is loaded all the same (0x141091260).
    Nowhere,
}

/// What a weapon does when it shoots.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    /// How it gets to where it leads.
    pub path: Path,
    /// How many of them there are at once.
    pub count: usize,
    /// Where it begins: ahead, to the right and up from the eyes.
    pub from: Point,
    /// Its damage.
    pub harm: Harm,
    /// Its explosion, if it has one.
    pub blast: Option<Blast>,
    /// Whether the projectiles of its weapon explode instead of the next shot as long as this one is loaded.
    pub waits: bool,
}

impl Shot {
    /// Returns the damage that one of them could do: that in the head or that of its explosion, whichever is more (0x14108ef50 and
    /// 0x141093290).
    pub fn possible(&self) -> f64 {
        let Harm {
            damage,
            head,
            finds_head,
            ..
        } = self.harm;
        let direct = if finds_head { damage * head } else { damage };
        let blast = self.blast.as_ref().map_or(0.0, |blast| blast.damage[0]);
        direct.abs().max(blast.abs())
    }
}

/// What a weapon is like.
#[derive(Debug, Clone, PartialEq)]
pub struct Arm {
    /// Its settings with their places in the rules.
    pub settings: Vec<(usize, f64)>,
    /// The numbers of its spread from the hip and by its sights: each time for a character that stands upright and one that crouches, and
    /// for each of these for one that stands still and one that runs.
    pub spreads: [[[[f64; 4]; 2]; 2]; 2],
    /// Whether all its shots spread over a circle and not over a square.
    pub is_round: bool,
    /// How far each of the projectiles or rays of a shot is turned up and to the right, in degrees. Those without a number are not.
    pub turns: Vec<[f64; 2]>,
    /// What it does when it shoots, and after that all that shoots with it.
    pub shots: Vec<Shot>,
    /// The factors for the highest speed and the acceleration of its character.
    pub burden: [f64; 2],
    /// How long before its next shot its character can put it away.
    pub change: f64,
    /// What it is like while its character looks through its sights, unless this is that already. Its ammunition, how it reloads, its
    /// factors for the speed and how it is put away stay the same then.
    pub sights: Option<Arc<Self>>,
    /// Whether the scenario lacks the weapon that shoots through its sights. Then what shot with the sights of the one before it in the same
    /// place goes on to shoot with its own (0x141090980).
    pub borrows: bool,
    /// How far each shot of a row turns it up and to the right, if its recoil is a list.
    pub kicks: Vec<[f64; 2]>,
    /// How its hits turn the view of a player.
    pub punch: Jab,
    /// How it helps its player.
    pub assist: Assist,
    /// What its player sees through its sights.
    pub scope: Scope,
}

/// What a player sees through the sights of a weapon.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Scope {
    /// The field of view of a 16:9 screen from left to right, in degrees.
    pub field: f64,
    /// How far a camera behind him moves back, to the right and up.
    pub shift: [f64; 3],
}

/// How hits of a weapon turn the view of a player up for a moment.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Jab {
    /// How far, in degrees.
    pub angle: f64,
    /// How long that takes, and how long the way back does.
    pub times: [f64; 2],
    /// Whether only hits of the head do so.
    pub needs_head: bool,
    /// Whether the shots of the player do not follow.
    pub is_shown_only: bool,
}

/// What a weapon knows about its character.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Holder {
    /// How long a frame is.
    pub frame: f64,
    /// The time of the game, by which weapons charge, also if the time of the character passes in another way (+0x5a0 of the world).
    pub world: f64,
    /// Whether it lives.
    pub is_alive: bool,
    /// Whether it uses its weapons.
    pub uses_weapons: bool,
    /// Whether it is stunned.
    pub is_stunned: bool,
    /// Whether an ability keeps it from shooting.
    pub is_blocked: bool,
    /// Its level speed.
    pub speed: f64,
    /// The highest speed of its profile.
    pub most: f64,
    /// Whether it crouches on the ground.
    pub crouches: bool,
    /// Whether it is on the ground.
    pub stands: bool,
    /// Whether it crouches, also in the air.
    pub stoops: bool,
    /// Whether it is that of the player.
    pub is_player: bool,
}

/// What a weapon does now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Told {
    /// The spread and the charge of a shot, if it shoots.
    pub shoots: Option<[f64; 2]>,
    /// Whether it may shoot again in the same frame.
    pub again: bool,
    /// Whether its projectiles explode that waited for this.
    pub bursts: bool,
    /// Whether the character takes its highest speed anew.
    pub paces: bool,
    /// Whether a hit of it turns the view of a player up.
    pub punches: bool,
    /// Whether it takes another one of its profiles, as soon as what it has just shot is sent off.
    pub swaps: bool,
    /// How far it turns the view of its player up and to the right, in degrees.
    pub turns: [f64; 2],
}

/// A weapon of a character.
#[derive(Debug, Clone)]
struct Piece {
    /// What it is like, or what it was like last if its place is empty.
    arm: Option<Arc<Arm>>,
    /// What it was like when it loaded its last shot, if its character has become another one since then.
    past: Option<Arc<Arm>>,
    /// The sights whose other shots come with its own one through its sights: now, and as `past` was in its place.
    rests: [Option<Arc<Arm>>; 2],
    /// Whether its settings are those of its sights now.
    is_by_sights: bool,
    /// Whether its place is not empty.
    is_there: bool,
    /// Whether it was the weapon of an ability that is not there any more, so that another one can have its place.
    is_free: bool,
    /// What the rules know about it.
    memory: Memory,
    /// How many of its shots count for the accuracy, and how many hits. Neither a death nor another profile changes that (+0x290 and +0x288
    /// of the game).
    counted: [u32; 2],
}

impl Piece {
    /// Returns an empty place that writes its timers down in a list.
    fn new(arming: &Arming, ledger: Ledger) -> Self {
        let mut memory = arming.program.memory();
        memory.write_to(ledger);
        Self {
            arm: None,
            past: None,
            rests: [None, None],
            is_by_sights: false,
            is_there: false,
            is_free: false,
            memory,
            counted: [0; 2],
        }
    }

    /// Becomes the weapon of another character, or an empty place, which only stands still (0x141090980 and 0x142a09520). It still has to
    /// rest from its last shot, and what it has loaded stays the same until it loads something else.
    fn turn_into(&mut self, arming: &Arming, arm: Option<&Arc<Arm>>) {
        self.is_there = arm.is_some();
        let Some(arm) = arm else {
            return;
        };
        let [is_past, ..] = arming.loads;
        let last = self.arm.replace(arm.clone());
        let [rest, past] = &mut self.rests;
        if self.memory.get(is_past) == 0.0 {
            self.past = last;
            past.clone_from(rest);
        }
        if let Some(sights) = arm.sights.as_ref().filter(|sights| !sights.borrows) {
            *rest = Some(sights.clone());
        }
        self.adjust(arming, false);
        let [_, renew] = arming.renews;
        arming
            .program
            .run(renew, &mut self.memory, 0.0, &mut || 0.0);
    }

    /// Takes the settings of its own profile or of that of its sights, with what the last one that shoots with it is like (0x141094140 and
    /// 0x141094550).
    fn adjust(&mut self, arming: &Arming, by_sights: bool) {
        self.is_by_sights = by_sights;
        let Some(arm) = &self.arm else { return };
        let active = arm.sights.as_ref().filter(|_| by_sights).unwrap_or(arm);
        for (place, value) in &active.settings {
            self.memory.set(*place, *value);
        }
        let [rest, _] = &self.rests;
        let list = if by_sights { rest.as_ref() } else { Some(arm) };
        let others = list.map_or(0, |list| list.shots.len().saturating_sub(1));
        let last = list
            .filter(|_| others > 0)
            .and_then(|list| list.shots.last());
        let [more, bursts] = arming.others;
        self.memory.set(more, others as f64);
        self.memory.set(
            bursts,
            f64::from(u8::from(last.is_some_and(|shot| shot.waits))),
        );
    }
}

/// The weapons of a character.
#[derive(Debug, Clone)]
pub struct Arms {
    /// The rules.
    arming: &'static Arming,
    /// All of them, and after these the ones that only its abilities shoot.
    all: Vec<Piece>,
    /// How many of them it can have in its hands, which is the same number for all characters.
    slots: usize,
    /// Where the weapons of its own abilities are among those after that. There can also be some of the last bots of its rotation.
    guns: Vec<usize>,
    /// Whether its controller holds the key for shooting (+0x260 of the game).
    pub holds: bool,
    /// Whether its controller holds the key for its sights (the second bit of that).
    pub peers: bool,
    /// The number of the one in its hands.
    index: usize,
    /// The number of the one that it wants to have there instead.
    next: Option<usize>,
    /// Whether it wants to shoot.
    shoots: bool,
    /// Where they write their timers down, and when it lets go of its trigger that it only pulls for a frame.
    ledger: Ledger,
    /// Whether it wants to look through its sights, whether it does, whether these still move, the factors for its speed by them and by a
    /// charge, and whether it looks through them so closely that its camera is that of its eyes (+0x2b9, +0x2ba and +0x2b8 of its handler,
    /// +0xdb0, +0xdc4 and +0x980 of itself).
    shared: [f64; SHARED.len()],
    /// The field of view of the sights that have changed what its player sees last, and which part of their zoom he sees.
    lens: [f64; 2],
    /// How far the mouse turns its player, if a weapon without sights has said that last (+0x62c of his controller).
    steer: Option<f64>,
    /// How far sights have moved the camera behind it.
    shift: [f64; 3],
}

impl Arms {
    /// Returns some weapons, all of which are full. Their character has the first place in its hands, and wants the first one that is not
    /// empty (0x141080050). They write their timers down in a list.
    pub fn new(
        arming: &'static Arming,
        arms: [&[Option<Arc<Arm>>]; 2],
        ledger: Ledger,
        dice: &mut Dice,
    ) -> Self {
        let mut own = Self {
            arming,
            index: 0,
            all: Vec::new(),
            slots: arms[0].len(),
            guns: Vec::new(),
            holds: false,
            peers: false,
            next: None,
            shoots: false,
            ledger,
            shared: [0.0, 0.0, 0.0, 1.0, 1.0, 0.0],
            lens: [0.0; 2],
            steer: None,
            shift: [0.0; 3],
        };
        let slots =
            (0..own.slots).map(|index| Piece::new(arming, Clock::Arm.list(index, &own.ledger)));
        own.all.extend(slots);
        own.load(arms, 0.0, dice);
        own
    }

    /// Gets the weapons of another character, which it becomes when it is dead. It lets go of its trigger and stops reloading first
    /// (0x14107f220, 0x14107fef0 and 0x14108ab50).
    pub fn turn_into(&mut self, arms: [&[Option<Arc<Arm>>]; 2], now: f64, dice: &mut Dice) {
        self.shoots = false;
        let [put_down, _] = self.arming.renews;
        self.run(self.index, put_down, now, dice);
        self.load(arms, now, dice);
    }

    /// Lets each place become another weapon, all of which are full, and wants the first one that is not empty (0x14107f9b0). Those that its
    /// abilities shoot come after them and are new. Those of its last abilities stay as long as these are there.
    fn load(&mut self, [arms, guns]: [&[Option<Arc<Arm>>]; 2], now: f64, dice: &mut Dice) {
        let arming = self.arming;
        let [wants, looks, _, _, pace, close] = &mut self.shared;
        (*wants, *looks, *pace) = (0.0, 0.0, 1.0);
        if *close == 0.0 {
            self.shift = [0.0; 3];
        }
        for (piece, arm) in self.all.iter_mut().take(self.slots).zip(arms) {
            piece.turn_into(arming, arm.as_ref());
        }
        self.guns.clear();
        guns.iter().for_each(|gun| self.load_gun(gun.as_ref()));
        if let Some(first) = arms.iter().position(Option::is_some) {
            self.wear(first, now, dice);
        }
    }

    /// Wants to have one in its hands without anybody who sends off what the last one would shoot, because the character is not there yet or
    /// dead.
    fn wear(&mut self, index: usize, now: f64, dice: &mut Dice) {
        if self.take(index, now, dice).is_some() && self.put_away(index, now, dice).swaps {
            self.swap(self.index, now, dice);
        }
    }

    /// Gets a new weapon that only an ability shoots, at the first free place after those that it can have in its hands (0x141040b40).
    fn load_gun(&mut self, arm: Option<&Arc<Arm>>) {
        let guns = self.all.iter().skip(self.slots);
        let place = guns.take_while(|piece| !piece.is_free).count();
        let index = self.slots + place;
        let mut piece = Piece::new(self.arming, Clock::Arm.list(index, &self.ledger));
        piece.turn_into(self.arming, arm);
        self.guns.extend([place]);
        match self.all.get_mut(index) {
            Some(free) => *free = piece,
            None => self.all.extend([piece]),
        }
    }

    /// Returns where the weapons of its own abilities are, counted from the end of those that it can have in its hands.
    pub fn guns(&self) -> &[usize] {
        &self.guns
    }

    /// Tells whether one of its own abilities has a weapon.
    pub fn has_guns(&self) -> bool {
        self.guns
            .iter()
            .any(|gun| self.arm(self.slots + gun).is_some())
    }

    /// Loses the weapon at such a place, because the ability is not there any more that shot it (0x141040bd0).
    pub fn lose_gun(&mut self, gun: usize) {
        if let Some(piece) = self.all.get_mut(self.slots + gun) {
            piece.memory.rest(None);
            (piece.arm, piece.past) = (None, None);
            (piece.is_there, piece.is_free) = (false, true);
        }
    }

    /// Counts shots and hits of one of them for the accuracy.
    pub fn count(&mut self, index: usize, more: [u32; 2]) {
        if let Some(piece) = self.all.get_mut(index) {
            piece.counted = std::array::from_fn(|kind| piece.counted[kind] + more[kind]);
        }
    }

    /// Returns how many shots and hits of the one in its hands have counted, which is what the game shows (0x14113ba30).
    pub fn counted(&self) -> [u32; 2] {
        self.all
            .get(self.index)
            .map_or([0; 2], |piece| piece.counted)
    }

    /// Returns the number of the one in its hands.
    pub fn held(&self) -> usize {
        self.index
    }

    /// Tells whether it wants to shoot.
    pub fn shoots(&self) -> bool {
        self.shoots
    }

    /// Returns what the shot does that a weapon has loaded last.
    pub fn harm(&self, index: usize) -> Option<Harm> {
        let (arm, shot) = self.loaded(index)?;
        Some(arm.shots.get(shot)?.harm)
    }

    /// Returns what a weapon was like when it loaded its last shot, which may have been by its sights, and the number of that shot. It is its
    /// own one when the trigger lets it shoot, and the last one that shoots with it after that (0x141089360 and 0x141091260).
    pub fn loaded(&self, index: usize) -> Option<(&Arc<Arm>, usize)> {
        let piece = self.all.get(index)?;
        let [is_past, sights, own] = self
            .arming
            .loads
            .map(|place| piece.memory.get(place) != 0.0);
        let [rest, past] = &piece.rests;
        let (arm, rest) = if is_past {
            (&piece.past, past)
        } else {
            (&piece.arm, rest)
        };
        let arm = arm.as_ref()?;
        if own {
            return Some((arm.sights.as_ref().filter(|_| sights).unwrap_or(arm), 0));
        }
        let list = if sights { rest.as_ref()? } else { arm };
        Some((list, list.shots.len().saturating_sub(1)))
    }

    /// Returns the profile whose other shots come with a weapon now, which is another one than its own by its sights if the scenario lacks what
    /// shoots through these (+0x1ac0 of the weapon).
    pub fn others(&self, index: usize) -> Option<&Arc<Arm>> {
        let piece = self.all.get(index)?;
        let [rest, _] = &piece.rests;
        if piece.is_by_sights {
            rest.as_ref()
        } else {
            piece.arm.as_ref()
        }
    }

    /// Tells whether projectiles of a weapon can wait for its next shot.
    pub fn lets_wait(&self, index: usize) -> bool {
        let arm = self.arm(index);
        let sights = arm.and_then(|arm| arm.sights.as_ref());
        let rests = self
            .all
            .get(index)
            .into_iter()
            .flat_map(|piece| piece.rests.iter().flatten());
        arm.into_iter()
            .chain(sights)
            .chain(rests)
            .flat_map(|arm| &arm.shots)
            .any(|shot| shot.waits)
    }

    /// Draws a weapon by the weights of those that have a name, or none if all weights are 0 (0x1410a63e0).
    pub fn draw(weights: &[Option<f64>], dice: &mut Dice) -> Option<usize> {
        dice.draw(weights)
    }

    /// Returns the first weapon with a name and a weight above 0 (0x14102ab90).
    pub fn first(weights: &[Option<f64>]) -> Option<usize> {
        weights
            .iter()
            .position(|weight| weight.is_some_and(|weight| weight > 0.0))
    }

    /// Returns how many of them it can have in its hands. Those of its abilities come after them.
    pub fn slots(&self) -> usize {
        self.slots
    }

    /// Returns how many weapons it can have in its hands. The other places are empty.
    pub fn count_weapons(&self) -> usize {
        self.all[..self.slots]
            .iter()
            .filter(|piece| piece.is_there)
            .count()
    }

    /// Tells whether an ability can shoot a weapon of its own, which may not have to wait for its last shot (0x141040d20).
    pub fn can_shoot(&self, gun: usize, waits: bool) -> bool {
        let shown = |which| self.shown_by(self.slots + gun, which);
        let numbers = [1, 2, 3, 4].map(shown);
        let [Some(rest), Some(reloads), Some(ammo), Some(most)] = numbers else {
            return false;
        };
        (most == 0.0 || ammo > 0.0) && reloads == 0.0 && (rest <= 0.0 || !waits)
    }

    /// Returns what a weapon is like, if its place is not empty.
    pub fn arm(&self, index: usize) -> Option<&Arc<Arm>> {
        self.all
            .get(index)
            .filter(|piece| piece.is_there)?
            .arm
            .as_ref()
    }

    /// Returns what a weapon is like now, which may be by its sights (0x141094140 and 0x141094550).
    pub fn active(&self, index: usize) -> Option<&Arc<Arm>> {
        let piece = self.all.get(index)?;
        let arm = piece.arm.as_ref()?;
        let sights = arm.sights.as_ref().filter(|_| piece.is_by_sights);
        Some(sights.unwrap_or(arm))
    }

    /// Returns what the one in its hands is like without its sights (0x14107f790).
    pub fn plain(&self) -> Option<&Arm> {
        self.all.get(self.index)?.arm.as_deref()
    }

    /// Returns what the one in its hands is like now, which may be by its sights (0x14107f7c0).
    pub fn aiming(&self) -> Option<&Arc<Arm>> {
        self.active(self.index)
    }

    /// Returns the kind of the one in its hands, whether it charges by itself, how long it still needs, and whether its trigger is pulled.
    pub fn grasp(&self) -> [f64; 4] {
        let memory = self.all.get(self.index).map(|piece| &piece.memory);
        memory.map_or([0.0; 4], |memory| {
            self.arming.grasp.map(|place| memory.get(place))
        })
    }

    /// Returns which part of its charge the one in its hands has at a time of the game. One that is never charged has all of it, and one that needs no time
    /// for that has none in the moment in which it begins (0x14108cae0).
    pub fn charge(&self, world: f64) -> f64 {
        let shot = self.aiming().and_then(|arm| arm.shots.first());
        if shot.is_none_or(|shot| shot.harm.start.is_none()) {
            return 1.0;
        }
        let memory = &self.all[self.index].memory;
        let [charges, since, full] = self.arming.charges.map(|place| memory.get(place));
        if charges == 0.0 {
            0.0
        } else {
            let part = single(single(world - since) / full);
            if part > 0.0 { part.min(1.0) } else { 0.0 }
        }
    }

    /// Lets go of the trigger of the one in its hands, which shoots if it is charged (0x14113a330).
    pub fn loose(&mut self, now: f64, dice: &mut Dice) -> Told {
        self.run(self.index, self.arming.loose, now, dice)
    }

    /// Tells whether it wants another one.
    pub fn changes(&self) -> bool {
        self.next.is_some()
    }

    /// Returns what the one in its hands says about something that it shows.
    fn shown(&self, which: usize) -> Option<f64> {
        self.shown_by(self.index, which)
    }

    /// Returns what a weapon says about something that it shows.
    fn shown_by(&self, index: usize, which: usize) -> Option<f64> {
        let piece = self.all.get(index).filter(|piece| piece.arm.is_some())?;
        Some(piece.memory.get(self.arming.shown[which]))
    }

    /// Returns how far the shots of the one in its hands spread now.
    pub fn spread(&self) -> f64 {
        self.shown(0).unwrap_or_default()
    }

    /// Tells whether the one in its hands still needs a moment after its last shot.
    pub fn is_busy(&self) -> bool {
        self.shown(1).is_some_and(|rest| rest > 0.0)
    }

    /// Returns how many bullets are left in the one in its hands, and how many that holds, if it can run out of them.
    pub fn bullets(&self) -> Option<[f64; 2]> {
        let [left, most] = [self.shown(3)?, self.shown(4)?];
        (most != 0.0).then_some([left, most])
    }

    /// Returns how often those that it can have in its hands began to reload (0x14106db10).
    pub fn reloaded(&self) -> f64 {
        let pieces = self.all.iter().take(self.slots);
        pieces
            .map(|piece| piece.memory.get(self.arming.reloaded))
            .sum()
    }

    /// Tells whether the one in its hands reloads.
    pub fn reloads(&self) -> bool {
        self.shown(2).is_some_and(|reloads| reloads != 0.0)
    }

    /// Returns the factors for the highest speed and the acceleration of the character.
    pub fn burden(&self) -> [f64; 2] {
        let [speed, acceleration] = self.plain().map_or([1.0; 2], |arm| arm.burden);
        let [_, _, _, share, pace, _] = self.shared;
        [speed * pace * share, acceleration]
    }

    /// Lets a recording press or let go of the key for its sights, or an ability let go of it (0x14106ddd0, 0x14106df00 and 0x14103cfc0).
    pub fn want_sights(&mut self, wants: bool) {
        self.shared[0] = f64::from(u8::from(wants));
    }

    /// Lets the player press or let go of the key for its sights.
    pub fn use_sights(&mut self, is_held: bool, now: f64, dice: &mut Dice) -> Told {
        self.look(if is_held { Look::Press } else { Look::Release }, now, dice)
    }

    /// Raises or lowers its sights, as it wants (0x14107eb30).
    pub fn sight(&mut self, now: f64, dice: &mut Dice) -> Told {
        self.look(Look::Frame, now, dice)
    }

    /// Lowers its sights, as it does when it dies (0x141089810).
    pub fn lower(&mut self, now: f64, dice: &mut Dice) -> Told {
        self.look(Look::Lower, now, dice)
    }

    /// Lets something happen to the sights of the one in its hands.
    fn look(&mut self, look: Look, now: f64, dice: &mut Dice) -> Told {
        let rule = self.arming.looks[look as usize];
        self.run(self.index, rule, now, dice)
    }

    /// Fills all that it can have in its hands (0x14107fdc0).
    pub fn fill(&mut self) {
        for index in 0..self.slots {
            self.fill_one(index);
        }
    }

    /// Fills the one in its hands.
    pub fn fill_held(&mut self) {
        self.fill_one(self.index);
    }

    /// Fills one of them (0x141093740).
    fn fill_one(&mut self, index: usize) {
        let arming = self.arming;
        if let Some(piece) = self.all.get_mut(index) {
            arming
                .program
                .run(arming.fill, &mut piece.memory, 0.0, &mut || 0.0);
        }
    }

    /// Lets the one in its hands wait, because of an ability (0x141094440 and 0x1410944e0).
    pub fn rest(&mut self, rest: Rest, time: f64, now: f64, dice: &mut Dice) {
        self.grip(self.index, rest as usize, [time, 0.0], now, dice);
    }

    /// Lets an ability shoot a weapon of its own, which takes some ammunition more than the shot and may let the one in the hands wait
    /// (0x141040d20).
    pub fn shoot_gun(&mut self, gun: usize, numbers: [f64; 2], now: f64, dice: &mut Dice) -> Told {
        self.grip(self.slots + gun, 3, numbers, now, dice)
    }

    /// Lets an ability let go of the trigger of its own weapon, which has to wait for a time then if it charges by that (0x141040af0).
    pub fn loose_gun(&mut self, gun: usize, pause: f64, now: f64, dice: &mut Dice) -> Told {
        self.grip(self.slots + gun, 4, [pause, 0.0], now, dice)
    }

    /// Runs a rule of an ability for a weapon, with a time and some ammunition.
    fn grip(
        &mut self,
        index: usize,
        rule: usize,
        numbers: [f64; 2],
        now: f64,
        dice: &mut Dice,
    ) -> Told {
        if let Some(piece) = self.all.get_mut(index) {
            let places = self.arming.grip.into_iter().zip(numbers);
            places.for_each(|(place, number)| piece.memory.set(place, number));
        }
        self.run(index, self.arming.grips[rule], now, dice)
    }

    /// Reloads the one in its hands, if that can (0x141085c50).
    pub fn reload(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.index, self.arming.reload, now, dice);
    }

    /// Runs a rule of a weapon, and returns what it does then.
    fn run(&mut self, index: usize, rule: Rule, now: f64, dice: &mut Dice) -> Told {
        let Some(piece) = self.all.get_mut(index).filter(|piece| piece.arm.is_some()) else {
            return Told::default();
        };
        for (place, value) in self.arming.shared.iter().zip(self.shared) {
            piece.memory.set(*place, value);
        }
        self.arming.prepare(piece.arm.as_deref(), &mut piece.memory);
        self.arming
            .program
            .run(rule, &mut piece.memory, now, &mut || dice.roll());
        self.learn(index)
    }

    /// Takes over what a weapon has just decided for the whole character, and returns what else it does. If it shoots by its sights from now
    /// on, or not any more, its settings are others.
    fn learn(&mut self, index: usize) -> Told {
        let arming = self.arming;
        let piece = &mut self.all[index];
        self.shared = arming.shared.map(|place| piece.memory.get(place));
        let [aims, _] = arming.aims;
        let by_sights = piece.memory.get(aims) != 0.0;
        if by_sights != piece.is_by_sights {
            piece.adjust(arming, by_sights);
        }
        self.see(index);
        self.told(index)
    }

    /// Takes over what the sights of a weapon have just done to the view of its player, to his mouse and to the camera behind the character.
    /// Whichever weapon did that last counts, also if it is not in the hands any more. Sights that do not move the camera leave it where others
    /// have moved it, and a weapon without sights only changes how far the mouse turns him (0x141083fe0, 0x14108be50, 0x14108c080, 0x141071380,
    /// 0x14108a440 and 0x141089810).
    fn see(&mut self, index: usize) {
        let Piece { arm, memory, .. } = &self.all[index];
        let Some(arm) = arm else { return };
        let [.., zoom, shift, steer] = self.arming.tells.map(|tell| memory.has_told(tell));
        let [part, way, turn] = self.arming.scope.map(|place| memory.get(place));
        if zoom {
            self.lens = [arm.scope.field, part];
        }
        if zoom || steer {
            self.steer = steer.then_some(turn);
        }
        if shift && (way == 0.0 || arm.scope.shift.iter().any(|far| *far != 0.0)) {
            self.shift = arm.scope.shift.map(|far| far * way);
        }
    }

    /// Returns what a weapon has told.
    fn told(&self, index: usize) -> Told {
        let memory = &self.all[index].memory;
        let [shoot, again, burst, pace, punch, swap, ..] =
            self.arming.tells.map(|tell| memory.has_told(tell));
        Told {
            shoots: shoot.then(|| self.arming.shot.map(|place| memory.get(place))),
            again,
            bursts: burst,
            paces: pace,
            punches: punch,
            swaps: swap,
            turns: self.arming.turns.map(|place| memory.get(place)),
        }
    }

    /// Does something with the trigger. Letting go of it can shoot, as a charged weapon does (0x14107f440, 0x141080310 and 0x141026600).
    pub fn pull(&mut self, trigger: Trigger, now: f64, dice: &mut Dice) -> Told {
        self.shoots = trigger != Trigger::Release;
        let [press, release] = self.arming.triggers;
        if !self.shoots {
            return self.run(self.index, release, now, dice);
        }
        if self.next.is_none() {
            return self.run(self.index, press, now, dice);
        }
        Told::default()
    }

    /// Lets go of its trigger as soon as timers run (0x141026600).
    pub fn release_soon(&self) {
        Clock::Trigger.list(0, &self.ledger).add(When::Soon);
    }

    /// Ends reloading (0x1410872d0).
    pub fn cancel(&mut self, now: f64, dice: &mut Dice) {
        self.run(self.index, self.arming.cancel, now, dice);
    }

    /// Notices that the character is stunned: all weapons end reloading, and one that charges loses its charge without a shot, unless it
    /// charges by itself (0x14108aad0).
    pub fn stun(&mut self, now: f64, dice: &mut Dice) {
        for index in 0..self.all.len() {
            self.run(index, self.arming.stun, now, dice);
        }
    }

    /// Notices that the character has killed somebody who gives it some ammunition. The shots of an automatic weapon do not count for a time
    /// after that (0x141090ec0 and 0x1410937a0).
    pub fn win(&mut self, [gift, spare]: [f64; 2], now: f64, dice: &mut Dice) {
        if let Some(piece) = self.all.get_mut(self.index) {
            let [time, _] = self.arming.spare;
            piece.memory.set(self.arming.gift, gift);
            piece.memory.set(time, spare);
        }
        self.run(self.index, self.arming.kill, now, dice);
    }

    /// Tells whether the shots of a weapon count now.
    pub fn counts(&self, index: usize) -> bool {
        let [_, is_spared] = self.arming.spare;
        self.all
            .get(index)
            .is_some_and(|piece| piece.memory.get(is_spared) == 0.0)
    }

    /// Lets the shots of a weapon count again, because it has hit somebody (0x141088cb0 and 0x141077e00).
    pub fn count_again(&mut self, index: usize) {
        let [_, is_spared] = self.arming.spare;
        if let Some(piece) = self.all.get_mut(index) {
            piece.memory.set(is_spared, 0.0);
        }
    }

    /// Lets go of the trigger of the one in its hands because it wants to have another one there, which can shoot. Nothing comes back if there
    /// is nothing to put away for that (0x14107e880 and the start of 0x14107e1c0).
    pub fn take(&mut self, index: usize, now: f64, dice: &mut Dice) -> Option<Told> {
        self.arm(index)?;
        if index == self.index {
            self.next = self.next.map(|_| index);
            return None;
        }
        let [_, release] = self.arming.triggers;
        Some(self.run(self.index, release, now, dice))
    }

    /// Puts the one in its hands away for another one, after that has shot: it ends reloading and lowers its sights (the rest of 0x14107e1c0).
    pub fn put_away(&mut self, index: usize, now: f64, dice: &mut Dice) -> Told {
        self.cancel(now, dice);
        self.next = Some(index);
        self.look(Look::Away, now, dice)
    }

    /// Lets a weapon take the profile of its sights, or its own one again. That comes after what it has shot because of that, which still belongs
    /// to the last one (0x141094140 and 0x141094550).
    pub fn swap(&mut self, index: usize, now: f64, dice: &mut Dice) -> Told {
        self.run(index, self.arming.swap, now, dice)
    }

    /// Takes the one that it wants as soon as the last one allows that, and returns the number of that one and what it did then
    /// (0x141080570). The last one loses its charge, also if it charges by itself (0x1410944f0). If the character still wants to shoot, that is
    /// up to who holds it.
    pub fn change(&mut self, now: f64, dice: &mut Dice) -> Option<(usize, Told)> {
        let rest = self.shown(1).unwrap_or_default();
        let may = rest <= self.plain().map_or(0.0, |arm| arm.change);
        let next = self.next.take_if(|_| may)?;
        let [_, release] = self.arming.triggers;
        let last = self.index;
        let told = self.run(last, release, now, dice);
        self.cancel(now, dice);
        self.run(last, self.arming.hand_over, now, dice);
        self.index = next;
        Some((last, told))
    }

    /// Tells a weapon what it knows about its character, and whether projectiles are in its list. That has to come before it does anything.
    pub fn feel(&mut self, index: usize, holder: &Holder, has_flying: bool) {
        let is_held = index == self.index;
        let Some((arm, memory)) = self
            .all
            .get_mut(index)
            .and_then(|it| Some((it.arm.as_ref()?, &mut it.memory)))
        else {
            return;
        };
        let is = |value: bool| f64::from(u8::from(value));
        let senses = [
            holder.frame,
            is(holder.is_alive),
            is(holder.uses_weapons),
            is(holder.is_stunned),
            is(holder.is_blocked),
            holder.speed,
            holder.most,
            is(is_held),
            is(holder.is_player),
            is(holder.stands),
            is(holder.stoops),
            holder.world,
        ];
        let [aims, looks] = self.arming.aims.map(|place| memory.get(place) != 0.0);
        let arm = arm.sights.as_ref().filter(|_| aims).unwrap_or(arm);
        let spreads = &arm.spreads[usize::from(looks)][usize::from(holder.crouches)];
        let numbers = spreads.iter().flatten();
        let places = self.arming.senses.iter().chain(&self.arming.spreads);
        for (place, value) in places.zip(senses.iter().chain(numbers)) {
            memory.set(*place, *value);
        }
        memory.set(self.arming.waiting, is(has_flying));
    }

    /// Lets the sights of a weapon move for a frame, before all else that it does. It may shoot by them from now on, or not any more
    /// (0x143051fe0).
    pub fn move_sights(&mut self, index: usize, now: f64, dice: &mut Dice) -> Told {
        let [.., sights] = self.arming.frames;
        self.run(index, sights, now, dice)
    }

    /// Lets a weapon live for a frame, unless its place is empty (0x141097c80 and 0x142a09520).
    pub fn frame(&mut self, index: usize, now: f64, dice: &mut Dice) -> Told {
        let [frame, ..] = self.arming.frames;
        if self.arm(index).is_none() {
            return Told::default();
        }
        self.run(index, frame, now, dice)
    }

    /// Lets a weapon shoot again in the same frame, if its time has come.
    pub fn go_on(&mut self, index: usize, now: f64, dice: &mut Dice) -> Told {
        let [_, pull, _] = self.arming.frames;
        self.run(index, pull, now, dice)
    }

    /// Notices that a weapon has sent off all that shoots with it, the last one of which stays loaded. Then the list of its recoil turns the
    /// view of its player (0x141091260).
    pub fn end_shot(&mut self, index: usize, now: f64, dice: &mut Dice) -> Told {
        let [rest, _] = self.arming.jolts;
        self.run(index, rest, now, dice)
    }

    /// Returns how a hit of a weapon turns the view of a player, if it does so and has not done that just before (0x141085500).
    pub fn punch(&mut self, index: usize, is_head: bool, now: f64, dice: &mut Dice) -> Option<Jab> {
        let jab = self.active(index)?.punch;
        if jab.angle <= 0.0 || jab.needs_head && !is_head {
            return None;
        }
        let [_, punch] = self.arming.jolts;
        self.run(index, punch, now, dice).punches.then_some(jab)
    }

    /// Returns how far the shots of a weapon go up and to the right of where its player looks, because its recoil only turns a part of his
    /// view (0x14108d3c0).
    pub fn lean(&self, index: usize) -> [f64; 2] {
        let Some(piece) = self.all.get(index) else {
            return [0.0; 2];
        };
        let [up, right, tracking] = self.arming.lean.map(|place| piece.memory.get(place));
        [up, right].map(|angle| angle * (1.0 - tracking))
    }

    /// Notices that the player has turned up by himself since the last shot, while he holds the weapon in his hands (0x141092540). Each shot
    /// lets that begin anew (0x141097810).
    pub fn turn(&mut self, up: f64) {
        let place = self.arming.own;
        if let Some(piece) = self.all.get_mut(self.index) {
            let sum = piece.memory.get(place) + up;
            piece.memory.set(place, sum);
        }
    }

    /// Tells whether its character looks so closely through its sights that its camera is that of its eyes (+0x980 of the character).
    pub fn is_close(&self) -> bool {
        let [.., close] = self.shared;
        close != 0.0
    }

    /// Returns how far sights have moved a camera behind its character: back, to the right and up (0x141083fe0).
    pub fn shift(&self) -> [f64; 3] {
        self.shift
    }

    /// Returns how much of a field of view in degrees its player sees because of its sights: the tangent of half of what he sees over that
    /// of half of the field (0x141094650, 0x141083fe0 and 0x14108be50).
    pub fn zoom(&self, field: f64) -> f64 {
        let [near, part] = self.lens;
        let [near, wide] = [near, field].map(|angle| (angle.to_radians() / 2.0).tangent());
        (near / wide - 1.0) * part + 1.0
    }

    /// Returns how far the mouse turns its player, as a part of what it does without sights. That is the part of a field of view in degrees that
    /// he sees, or a number of its own if the last weapon that changed this has no sights (0x141138c30).
    pub fn steer(&self, field: f64) -> f64 {
        self.steer.unwrap_or_else(|| self.zoom(field))
    }

    /// Runs a timer of a weapon, and returns what it does then.
    pub fn wake(&mut self, [index, timer]: [usize; 2], now: f64, dice: &mut Dice) -> Told {
        let Piece { arm, memory, .. } = &mut self.all[index];
        for (place, value) in self.arming.shared.iter().zip(self.shared) {
            memory.set(*place, value);
        }
        self.arming.prepare(arm.as_deref(), memory);
        self.arming
            .program
            .wake_up(timer, memory, now, &mut || dice.roll());
        self.learn(index)
    }
}

/// When a bot changes its weapons. Each profile that it loads begins its own times, and the older ones go on.
#[derive(Debug, Clone)]
pub struct Changer {
    /// The rules.
    changing: &'static Changing,
    /// The times of each profile that it has loaded.
    all: Vec<Memory>,
    /// Where it writes its timers down.
    ledger: Ledger,
}

impl Changer {
    /// Returns that of a bot that has not begun, which writes its timers down in a list.
    pub fn new(changing: &'static Changing, ledger: Ledger) -> Self {
        Self {
            changing,
            all: Vec::new(),
            ledger,
        }
    }

    /// Begins the times of a profile (0x141032c70).
    pub fn load(&mut self, is_aimless: bool, pause: f64, now: f64, dice: &mut Dice) {
        let is_over = |memory: &Memory| memory.next() == f64::INFINITY;
        let free = self.all.iter().position(is_over).unwrap_or(self.all.len());
        if free == self.all.len() {
            let mut memory = self.changing.program.memory();
            memory.write_to(Clock::Change.list(free, &self.ledger));
            self.all.extend([memory]);
        }
        let memory = &mut self.all[free];
        let settings = [f64::from(u8::from(is_aimless)), pause];
        for (place, value) in self.changing.settings.iter().zip(settings) {
            memory.set(*place, value);
        }
        self.changing
            .program
            .run(self.changing.load, memory, now, &mut || dice.roll());
    }

    /// Runs a timer of a profile, and returns what the bot does then.
    pub fn wake(
        &mut self,
        [index, timer]: [usize; 2],
        [uses_weapons, reloads]: [bool; 2],
        pause: f64,
        now: f64,
        dice: &mut Dice,
    ) -> Option<Change> {
        let memory = &mut self.all[index];
        let [_, place] = self.changing.settings;
        memory.set(place, pause);
        for (place, value) in self.changing.senses.iter().zip([uses_weapons, reloads]) {
            memory.set(*place, f64::from(u8::from(value)));
        }
        self.changing
            .program
            .wake_up(timer, memory, now, &mut || dice.roll());
        let told = self.changing.tells.map(|tell| memory.has_told(tell));
        let changes = [Change::First, Change::Draw, Change::Plain];
        changes
            .into_iter()
            .zip(told)
            .find_map(|(change, is_told)| is_told.then_some(change))
    }
}
