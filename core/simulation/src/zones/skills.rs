//! Bots that use the abilities of their character by rules in files (docs/logic.md, docs/porting-followup.md, C-031).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;
use crate::clocks::Clock;
use crate::growth::{of_ball, takes};
use geometry::space::Point;
use logic::{Ledger, Memory, Program, Rule};
use physics::heights::dice::Dice;
use serde::Deserialize;
use std::collections::VecDeque;
use std::ops::Range;

/// The rules by which bots of a game decide when they try their abilities, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Wishing {
    /// All rules.
    program: Program,
    /// How a run begins.
    begin: Rule,
    /// What begins the time until it tries its abilities by the settings of another character.
    load: Rule,
    /// What draws whether it wants to use them.
    wish: Rule,
    /// What begins the time at the start of a run in which it uses none.
    block: Rule,
    /// How every later life of a run begins.
    again: Rule,
    /// What ends the time at the start of a run in which the bot uses no abilities.
    allow: Rule,
    /// Where it says whether that time goes on.
    waits: usize,
    /// Where it says whether the bot cannot attack, and whether it can do nothing at all.
    blocks: [usize; 2],
    /// What it tells when the bot tries its abilities.
    tries: usize,
}

impl TryFrom<Program> for Wishing {
    type Error = String;

    /// Finds the names that the simulation uses.
    fn try_from(program: Program) -> Result<Self, String> {
        Ok(Self {
            begin: program.rule("begin")?,
            load: program.rule("load")?,
            wish: program.rule("wish")?,
            block: program.rule("block")?,
            again: program.rule("again")?,
            allow: program.rule("allow")?,
            waits: program.place("must_wait")?,
            blocks: [program.place("is_blocked")?, program.place("is_held")?],
            tries: program.tell("try")?,
            program,
        })
    }
}

/// The rules by which bots of a game use each of their abilities, and the names in them that the simulation uses.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Program")]
pub struct Using {
    /// All rules.
    program: Program,
    /// How the first life of a run begins, or the first one with another character.
    begin: Rule,
    /// How every later one begins.
    again: Rule,
    /// What lets the bot try the ability again.
    open: Rule,
    /// Where it says whether the bot can try it.
    can_try: usize,
    /// Where it says whether it goes on.
    is_on: usize,
    /// What happens in each frame.
    frame: Rule,
    /// What a try does.
    tries: Rule,
    /// What a hit does.
    hit: Rule,
    /// What ends the ability before its time.
    stop: Rule,
    /// What the death of somebody does whom the character has hurt.
    kill: Rule,
    /// What the key of a player does.
    uses: Rule,
    /// Where it says whether a key that is held uses the ability again and again.
    repeats: usize,
    /// Where it says which part of the time of the ability is over.
    part: usize,
    /// Where the length of a frame is.
    length: usize,
    /// Where the damage of a hit is.
    damage: usize,
    /// Where it says whether the ability is blocked.
    blocked: usize,
    /// Where it says what the bot knows at a try.
    senses: [usize; 7],
    /// What it tells: that the ability is used, that it goes on, and that it ends.
    tells: [usize; 3],
}

impl TryFrom<Program> for Using {
    type Error = String;

    /// Finds the names that the simulation uses.
    fn try_from(program: Program) -> Result<Self, String> {
        let place = |name: &str| program.place(name);
        Ok(Self {
            begin: program.rule("begin")?,
            again: program.rule("again")?,
            open: program.rule("open")?,
            can_try: place("can_try")?,
            is_on: place("is_on")?,
            frame: program.rule("frame")?,
            tries: program.rule("try")?,
            hit: program.rule("hit")?,
            stop: program.rule("stop")?,
            kill: program.rule("kill")?,
            uses: program.rule("use")?,
            repeats: place("is_automatic")?,
            part: place("part")?,
            length: place("frame")?,
            damage: place("damage")?,
            blocked: place("is_blocked")?,
            senses: [
                place("stands")?,
                place("own.health")?,
                place("has_target")?,
                place("target.health")?,
                place("away")?,
                place("angle")?,
                place("is_free")?,
            ],
            tells: [
                program.tell("use")?,
                program.tell("move")?,
                program.tell("end")?,
            ],
            program,
        })
    }
}

/// What a bot knows when it tries an ability.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sense {
    /// Whether it stands.
    pub stands: bool,
    /// Which part of its health it has left.
    pub health: f64,
    /// What it knows about its target, if it has one.
    pub target: Option<Target>,
}

/// What a bot knows about its target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// Which part of its health it has left.
    pub health: f64,
    /// How far away it is.
    pub away: f64,
    /// The angle in degrees between the view of the bot and the way to it.
    pub angle: f64,
    /// Whether nothing is between them.
    pub is_free: bool,
}

/// What an ability does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Deed {
    /// It moves the character.
    Dash(Dash),
    /// It makes the character faster or slower.
    Sprint(Sprint),
    /// It hits everybody in front of the character.
    Strike(Strike),
    /// It shoots a weapon of its own.
    Shoot(Shoot),
    /// It takes the character back to where it was some time ago.
    Recall(Recall),
    /// It does nothing, as an empty place in the list of a character.
    Nothing,
}

impl Deed {
    /// Tells whether the character cannot do it now, because it cannot attack or because its keys stay as they are, and whether the
    /// weapon in its hands still needs a moment (0x14103f120, 0x14103cfc0, 0x141040d20 and 0x1410402a0).
    fn is_blocked(&self, [attack, all]: [bool; 2], is_busy: bool) -> bool {
        match self {
            Self::Strike(strike) => all || strike.time <= 0.0 || strike.waits && is_busy,
            Self::Shoot(_) => attack,
            Self::Dash(_) | Self::Sprint(_) | Self::Recall(_) | Self::Nothing => all,
        }
    }
}

/// How an ability shoots its own weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shoot {
    /// The number of the weapon among those of the abilities of the character.
    pub arm: usize,
    /// How much ammunition it takes on top of that of the shot.
    pub rounds: i64,
    /// For how long the weapon in the hands of the character cannot shoot.
    pub pause: f64,
    /// Whether it does nothing while its weapon still needs a moment after its last shot.
    pub waits: bool,
}

/// How an ability takes the character back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recall {
    /// How long the way back takes in seconds.
    pub time: f64,
    /// For how long the character cannot shoot after that.
    pub pause: f64,
    /// How many of its last places it remembers.
    pub places: usize,
    /// How long it is from one of these to the next in seconds.
    pub beat: f64,
    /// Whether all weapons are full after that.
    pub fills: bool,
}

/// What an ability does to the weapons of its character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grip {
    /// It lets go of the trigger (0x141080310).
    Release,
    /// It lowers the sights (+0x2b9 of the weapons).
    Lower,
    /// It ends reloading (0x1410872d0).
    Cancel,
    /// It fills the weapon in the hands, if that has a magazine (0x141093740).
    Fill,
    /// It fills all weapons (0x14107fdc0).
    FillAll,
    /// The weapon in the hands needs at least this time until its next shot, and its burst begins anew (0x141094440 and 0x1410944e0).
    Rest(f64),
    /// The weapon in the hands needs exactly this time, and its burst begins anew.
    Pause(f64),
    /// It shoots a weapon of its own (0x141040d20).
    Shoot(Shoot),
    /// It lets go of the trigger of that weapon (0x141040af0).
    Loose(Shoot),
    /// It lets the character use its weapons again, whose trigger is as its controller holds it from then on (0x141071030).
    Return,
}

/// What an ability does to somebody else than its character, or to what its character carries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    /// The ability with this number begins to hit others.
    Strike(usize),
    /// It does not hit anybody any more.
    Calm(usize),
    /// The character takes this damage from itself.
    Hurt(f64),
    /// The dash with this number begins to move its character, after that has taken its damage.
    Dash(usize),
    /// The ability with this number begins to take the character back.
    Recall(usize),
    /// It is on its way back, of which this part is left.
    Back(usize, f64),
    /// It has arrived.
    Arrive(usize),
    /// Something happens to its weapons.
    Grip(Grip),
}

/// A move by an ability, or a single push if that takes no time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dash {
    /// How long it takes in seconds.
    pub time: f64,
    /// Its speed where it leads.
    pub speed: f64,
    /// What it adds to its speed up.
    pub up: f64,
    /// Whether it leads where the keys do.
    pub follows_keys: bool,
    /// Whether it also leads up and down.
    pub climbs: bool,
    /// Whether it keeps the direction that it has at first.
    pub keeps_way: bool,
    /// Whether the character has no weight meanwhile, and does not keep its own speed up.
    pub is_weightless: bool,
    /// Which part of the speed is left at the end.
    pub left: f64,
    /// Which part of the speed is left if something ends it that is in its way, if that happens.
    pub stopped: Option<f64>,
    /// Whether the character cannot turn meanwhile.
    pub keeps_view: bool,
    /// Whether its keys stay as they are meanwhile.
    pub keeps_keys: bool,
    /// How much health it gives.
    pub health: f64,
    /// How it hits others that it meets, if it does.
    pub strike: Option<Strike>,
    /// Whether the character cannot shoot meanwhile.
    pub stops_attacks: bool,
    /// Whether it ends as soon as the character wants to shoot.
    pub yields: bool,
    /// Whether it reloads the weapon in the hands of the character.
    pub reloads: bool,
}

/// How an ability changes the highest speed of a character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprint {
    /// The factor for the highest speed.
    pub factor: f64,
    /// Whether it works ahead and sideways, sideways, back and sideways, and back.
    pub ways: [bool; 4],
    /// Whether it ends as soon as the keys lead where it does not work, or nowhere.
    pub ends_by_keys: bool,
    /// Whether the character cannot use its keys to the sides while it runs ahead.
    pub leads_ahead: bool,
    /// Whether the character cannot attack meanwhile.
    pub stops_attacks: bool,
    /// Whether it ends as soon as the character pulls the trigger.
    pub yields: bool,
    /// How long it takes in seconds. It has no end by itself if that is 0 or less.
    pub time: f64,
}

impl Sprint {
    /// Returns the factor for the highest speed with keys ahead and to the right, if it works there.
    pub fn factor(&self, [ahead, right]: [f64; 2]) -> Option<f64> {
        let [aslant, aside, behind, back] = self.ways;
        let works = match (ahead, right) {
            (0.0, 0.0) => false,
            (0.0, _) => aside,
            (ahead, 0.0) if ahead > 0.0 => true,
            (ahead, _) if ahead > 0.0 => aslant,
            (_, 0.0) => back,
            _ => behind,
        };
        works.then_some(self.factor)
    }
}

/// How an ability hits others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strike {
    /// The radius of the ball that hits. That of a melee ability touches the front of the body, and that of a dash is around its middle.
    pub reach: f64,
    /// How long it lasts in seconds.
    pub time: f64,
    /// Its damage.
    pub damage: f64,
    /// Which part of the damage pushes those that stand, and those in the air.
    pub push: [f64; 2],
    /// The least and the most level push, and the same for the push up.
    pub flat: [[f64; 2]; 2],
    /// For how long the character cannot shoot.
    pub pause: f64,
    /// Whether it does nothing while the weapon in the hands of the character still needs a moment after its last shot.
    pub waits: bool,
}

/// An ability of a bot.
#[derive(Debug, Clone)]
pub struct Skill {
    /// What it does.
    pub deed: Deed,
    /// What the rules know about it.
    memory: Memory,
    /// The direction that it keeps, if it does.
    way: Option<Point>,
    /// The speed with which the bot met something that ends it in the last frame, if it did.
    met: Option<Point>,
    /// Whether its key still wants to use it.
    is_wanted: bool,
    /// Whether the player holds that key and it has not used the ability yet, whatever a recording does.
    is_held: bool,
    /// Whether it shoots a weapon of its own that cannot shoot now.
    is_dry: bool,
    /// The radius of the body for which it was made, if its character has become another one since then.
    girth: Option<f64>,
    /// The scale that the body of the ball with which it hits others has got last (0x142e8a520).
    grown: [f64; 2],
    /// Whether it is not there any more.
    is_gone: bool,
}

/// How a bot uses its abilities.
#[derive(Debug, Clone)]
pub struct Skills {
    /// The rules for its tries.
    wishing: &'static Wishing,
    /// What these know about it.
    wishes: Memory,
    /// The rules for each ability.
    using: &'static Using,
    /// The abilities of the last bots of its rotation that are still there, and then its own ones in the order in which it tries them.
    all: Vec<Skill>,
    /// How many of these are its own ones.
    own: usize,
    /// Whether its own ones are new in this frame, because its character has just become another one.
    are_new: bool,
    /// How many have come before all of these. The number of an ability never changes, so that of the first one here is this.
    gone: usize,
    /// What they still have to do to others.
    orders: VecDeque<Order>,
    /// Whether the weapon in the hands of the character still needs a moment after its last shot.
    is_busy: bool,
    /// The time until a key of a player works again.
    rest: f64,
}

/// What an ability does now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Told {
    /// Whether it begins.
    pub begins: bool,
    /// Whether it goes on.
    pub moves: bool,
    /// Whether it ends.
    pub ends: bool,
}

/// What it is time for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// The bot tries all its abilities.
    Try,
    /// One of the abilities does something.
    Skill(usize, Told),
    /// Something that changes nothing outside the rules.
    Nothing,
}

/// The values of settings, each with its name in the rules.
pub type Settings<'a> = &'a [(&'a str, f64)];

impl Skills {
    /// Returns those of a bot with the settings of its tries and of each ability. A name that the rules do not have is a mistake
    /// in their file.
    pub fn new(
        (wishing, using): (&'static Wishing, &'static Using),
        tries: Settings,
        abilities: impl Iterator<Item = (Deed, Vec<(&'static str, f64)>)>,
        frame: f64,
    ) -> Self {
        let abilities = abilities.map(|(deed, settings)| {
            let mut memory = filled(&using.program, &settings);
            memory.set(using.length, frame);
            Skill {
                deed,
                memory,
                way: None,
                met: None,
                is_wanted: false,
                is_held: false,
                is_dry: false,
                girth: None,
                grown: [1.0; 2],
                is_gone: false,
            }
        });
        let mut all = Vec::new();
        all.extend(abilities);
        Self {
            wishing,
            wishes: filled(&wishing.program, tries),
            using,
            own: all.len(),
            are_new: false,
            gone: 0,
            all,
            orders: VecDeque::new(),
            is_busy: false,
            rest: 0.0,
        }
    }

    /// Returns how many abilities it has.
    pub fn count(&self) -> usize {
        self.own
    }

    /// Returns the numbers of all abilities that are there, also of those that the last bots of its rotation had.
    pub fn living(&self) -> Range<usize> {
        self.gone..self.gone + self.all.len()
    }

    /// Returns the numbers of its own abilities.
    pub fn own(&self) -> Range<usize> {
        let end = self.living().end;
        end - self.own..end
    }

    /// Returns the numbers of those that are new in this frame.
    pub fn news(&self) -> Range<usize> {
        let own = self.own();
        if self.are_new { own } else { own.end..own.end }
    }

    /// Notices that a frame is over in which some may have been new.
    pub fn settle(&mut self) {
        self.are_new = false;
    }

    /// Returns its own abilities.
    fn own_ones(&mut self) -> &mut [Skill] {
        let first = self.all.len() - self.own;
        &mut self.all[first..]
    }

    /// Returns what one of its abilities does.
    pub fn deed(&self, index: usize) -> Deed {
        self.all[index - self.gone].deed
    }

    /// Returns the radius of the body for which one of them was made, if its character has become another one since then.
    pub fn girth(&self, index: usize) -> Option<f64> {
        self.all[index - self.gone].girth
    }

    /// Returns the scale of the ball with which one of them hits others.
    pub fn grown(&self, index: usize) -> [f64; 2] {
        self.all[index - self.gone].grown
    }

    /// Lets the balls of all of them follow another size of their character, if they notice such a small change (0x142e8a520). A new one has its written
    /// size first, because the game only hangs it on its character after that (0x14103c790, 0x14103db50 and 0x1429f01b0).
    pub fn resize(&mut self, scale: [f64; 2], follows_all: bool) {
        for skill in &mut self.all {
            if takes(of_ball(skill.grown), scale, follows_all) {
                skill.grown = scale;
            }
        }
    }

    /// Tells whether one of its abilities goes on.
    pub fn is_on(&self, index: usize) -> bool {
        self.all[index - self.gone].memory.get(self.using.is_on) != 0.0
    }

    /// Returns how far one of its abilities is on its time line, which goes from 0 to 1, or from 1 to 0 on a way back.
    pub fn part(&self, index: usize) -> f64 {
        self.all[index - self.gone].memory.get(self.using.part)
    }

    /// Remembers what an ability has to do to others.
    pub fn order(&mut self, orders: impl IntoIterator<Item = Order>) {
        self.orders.extend(orders);
    }

    /// Returns the first of the things that they still have to do to others, once.
    pub fn next_order(&mut self) -> Option<Order> {
        self.orders.pop_front()
    }

    /// Has frames of another length from now on, because the time of its character passes at another pace (0x14136c840).
    pub fn keep_time(&mut self, beat: f64) {
        let place = self.using.length;
        self.own_ones()
            .iter_mut()
            .for_each(|skill| skill.memory.set(place, beat));
    }

    /// Learns whether the weapon in the hands of the character still needs a moment after its last shot.
    pub fn feel_weapon(&mut self, is_busy: bool, can_shoot: impl Fn(usize, bool) -> bool) {
        self.is_busy = is_busy;
        for skill in &mut self.all {
            skill.is_dry =
                matches!(skill.deed, Deed::Shoot(shoot) if !can_shoot(shoot.arm, shoot.waits));
        }
    }

    /// Lets the key of one of them be as the player holds it, and tells whether that lets go of it.
    pub fn free(&mut self, index: usize) -> bool {
        let skill = &mut self.all[index - self.gone];
        let was_wanted = std::mem::replace(&mut skill.is_wanted, skill.is_held);
        was_wanted && !skill.is_held
    }

    /// Gets something back for a kill (0x1410532f0 and 0x141054e80).
    pub fn win(&mut self, now: f64, dice: &mut Dice) {
        for index in self.own() {
            self.run(index, self.using.kill, now, dice);
        }
    }

    /// Presses the key of one of its own ones or lets go of it (0x141053b10 and 0x141053ff0).
    pub fn press(&mut self, key: usize, is_pressed: bool) {
        if let Some(skill) = self.own_ones().get_mut(key) {
            skill.is_wanted = is_pressed;
        }
    }

    /// Holds the key of one of its own ones or lets go of it. That only counts later if something else has its keys now (0x141053b10 and
    /// 0x141053ff0).
    pub fn hold(&mut self, key: usize, is_held: bool, is_free: bool) {
        if let Some(skill) = self.own_ones().get_mut(key) {
            skill.is_held = is_held;
            if is_free {
                skill.is_wanted = is_held;
            }
        }
    }

    /// Lets the time pass in which no key of a player works (0x141053ef0).
    pub fn pass_rest(&mut self, frame: f64) {
        let rest = f64::from((self.rest - frame) as f32);
        self.rest = rest.clamp(0.0, SIMULATION.zones_practice.longest_rest);
    }

    /// Forgets the key of an ability that begins, unless holding it uses that again and again. A recording that has the keys goes on holding its
    /// own one (0x141054810 and 0x141053b70). One of the last bot of a rotation has no key any more.
    pub fn spend(&mut self, index: usize, is_free: bool) {
        let repeats = self.using.repeats;
        let is_own = self.own().contains(&index);
        let skill = &mut self.all[index - self.gone];
        if is_own && skill.memory.get(repeats) == 0.0 {
            skill.is_held = false;
            skill.is_wanted &= !is_free;
        }
    }

    /// Uses one of them if its key wants that. Each key needs a pause after any other one, and is forgotten if it comes earlier (0x141053ef0).
    pub fn use_by_key(&mut self, index: usize, pause: f64, now: f64, dice: &mut Dice) -> Told {
        if !self.all[index - self.gone].is_wanted {
            return Told::default();
        }
        if self.rest > 0.0 {
            self.all[index - self.gone].is_wanted = false;
            return Told::default();
        }
        self.rest = pause;
        self.run(index, self.using.uses, now, dice)
    }

    /// Returns the direction that one of its abilities keeps, if it does.
    pub fn way(&self, index: usize) -> Option<Point> {
        self.all[index - self.gone].way
    }

    /// Lets one of its abilities keep a direction.
    pub fn keep_way(&mut self, index: usize, way: Option<Point>) {
        self.all[index - self.gone].way = way;
    }

    /// Lets a time pass at once.
    pub fn pass(&mut self, time: f64) {
        self.wishes.pass(time);
        for skill in &mut self.all {
            skill.memory.pass(time);
        }
    }

    /// Returns which part of the speed is left if something is in the way of one of its abilities, if that ends it and it goes on.
    pub fn stopped(&self, index: usize) -> Option<f64> {
        let skill = &self.all[index - self.gone];
        let Deed::Dash(dash) = skill.deed else {
            return None;
        };
        dash.stopped.filter(|_| self.is_on(index))
    }

    /// Remembers the speed with which the bot met something that ends one of its abilities.
    pub fn meet(&mut self, index: usize, speed: Point) {
        self.all[index - self.gone].met = Some(speed);
    }

    /// Returns that speed once.
    pub fn met(&mut self, index: usize) -> Option<Point> {
        self.all[index - self.gone].met.take()
    }

    /// Goes on while the bot is dead for some time, and begins its next life. The game keeps what it knows about them, and only fills
    /// their charges as at the start (docs/porting-followup.md, C-031).
    pub fn lie(&mut self, pause: f64, beat: f64, dice: &mut Dice) {
        self.block([true, false, true]);
        for frame in 1..=(pause / beat).round() as usize {
            let now = frame as f64 * beat;
            for index in self.living() {
                self.frame(index, now, dice);
            }
            while self.next(now, dice).is_some() {}
        }
        self.pass(pause);
        self.come_back(0.0, dice);
    }

    /// Becomes those of another character, for a bot of a rotation that had these with a body of this radius before. These are still there until
    /// somebody ends them, but nothing reaches them any more that goes to the abilities of a character (0x141052e30 and 0x141053330).
    pub fn turn_into(&mut self, next: &Self, girth: f64, ledger: &Ledger) {
        self.take_tries(next);
        self.own_ones()
            .iter_mut()
            .for_each(|skill| skill.girth = Some(girth));
        let last = self.own;
        self.all.extend(next.all.iter().cloned());
        (self.own, self.are_new) = (next.own, true);
        self.write_to(ledger);
        self.hand_over(last);
    }

    /// Tries its abilities as the next controller does, which goes on with what the last one was allowed to do and waited for.
    fn take_tries(&mut self, next: &Self) {
        let Wishing { allow, waits, .. } = *self.wishing;
        let mut wishes = next.wishes.clone();
        wishes.take(&self.wishes, waits, allow);
        self.wishes.rest(Some(allow));
        self.wishes = wishes;
    }

    /// Keeps its abilities, but gets the controller of another bot, which has these too.
    pub fn change_leader(&mut self, next: &Self, ledger: &Ledger) {
        self.take_tries(next);
        self.write_to(ledger);
    }

    /// Lets its own abilities know what its controller remembers about those before them, of which there were this many: which of them it has just
    /// tried, and which keys it holds. The game does not look at the change there.
    fn hand_over(&mut self, last: usize) {
        let Using { can_try, open, .. } = *self.using;
        let first = self.all.len() - self.own;
        let (old, new) = self.all.split_at_mut(first);
        for (old, new) in old[first - last..].iter_mut().zip(new) {
            new.is_held = old.is_held;
            new.memory.take_over(&mut old.memory, can_try, open);
        }
    }

    /// Learns where the weapons are that its own abilities shoot.
    pub fn load_guns(&mut self, guns: &[usize]) {
        for skill in self.own_ones() {
            if let Deed::Shoot(shoot) = &mut skill.deed {
                shoot.arm = guns.get(shoot.arm).copied().unwrap_or(shoot.arm);
            }
        }
    }

    /// Takes one of them away that the last bot of a rotation had, without an end of what it does (0x1429f3050).
    pub fn lose(&mut self, index: usize) {
        let skill = &mut self.all[index - self.gone];
        skill.memory.rest(None);
        (skill.deed, skill.is_gone) = (Deed::Nothing, true);
        let old = &self.all[..self.all.len() - self.own];
        let gone = old.iter().take_while(|skill| skill.is_gone).count();
        self.all.drain(..gone);
        self.gone += gone;
    }

    /// Begins the first life of a run at a time.
    pub fn begin(&mut self, now: f64, dice: &mut Dice) {
        let (wishing, using) = (self.wishing.begin, self.using.begin);
        self.run_all(wishing, using, now, dice);
    }

    /// Begins all abilities of a character that has just got them (0x141053330). Those that the last bot of its rotation had keep their charges.
    pub fn begin_uses(&mut self, now: f64, dice: &mut Dice) {
        let using = self.using;
        for skill in self.own_ones() {
            using
                .program
                .run(using.begin, &mut skill.memory, now, &mut || dice.roll());
        }
    }

    /// Begins the time until it tries its abilities, as its controller takes another character (0x14102fd40).
    pub fn plan_tries(&mut self, now: f64, dice: &mut Dice) {
        self.run_wish(self.wishing.load, now, dice);
    }

    /// Draws whether it wants to use its abilities (0x14103a640).
    pub fn wish(&mut self, now: f64, dice: &mut Dice) {
        self.run_wish(self.wishing.wish, now, dice);
    }

    /// Begins the time at the start of a run in which it uses none (0x1410294b0).
    pub fn hold_back(&mut self, now: f64, dice: &mut Dice) {
        self.run_wish(self.wishing.block, now, dice);
    }

    /// Runs a rule for its tries.
    fn run_wish(&mut self, rule: Rule, now: f64, dice: &mut Dice) {
        self.wishing
            .program
            .run(rule, &mut self.wishes, now, &mut || dice.roll());
    }

    /// Begins a later life at a time. All other times go on.
    pub fn come_back(&mut self, now: f64, dice: &mut Dice) {
        self.begin_tries(now, dice);
        self.refill(now, dice);
    }

    /// Begins the time until it tries its abilities.
    pub fn begin_tries(&mut self, now: f64, dice: &mut Dice) {
        let program = &self.wishing.program;
        program.run(self.wishing.again, &mut self.wishes, now, &mut || {
            dice.roll()
        });
    }

    /// Fills all abilities as a later life begins.
    pub fn refill(&mut self, now: f64, dice: &mut Dice) {
        let using = self.using;
        for skill in self.own_ones() {
            using
                .program
                .run(using.again, &mut skill.memory, now, &mut || dice.roll());
        }
    }

    /// Runs a rule for its tries, and another one for each ability.
    fn run_all(&mut self, wishing: Rule, using: Rule, now: f64, dice: &mut Dice) {
        let roll = &mut || dice.roll();
        self.wishing
            .program
            .run(wishing, &mut self.wishes, now, roll);
        let program = &self.using.program;
        for skill in self.own_ones() {
            program.run(using, &mut skill.memory, now, roll);
        }
    }

    /// Writes its timers down in a list from now on.
    pub fn write_to(&mut self, ledger: &Ledger) {
        self.wishes.write_to(Clock::Tries.list(0, ledger));
        for (index, skill) in (self.gone..).zip(&mut self.all) {
            skill.memory.write_to(Clock::Skill.list(index, ledger));
        }
    }

    /// Runs a timer of its tries, and tells whether it tries all of its abilities now.
    pub fn wake(&mut self, timer: usize, now: f64, dice: &mut Dice) -> bool {
        let program = &self.wishing.program;
        program.wake_up(timer, &mut self.wishes, now, &mut || dice.roll());
        self.wishes.has_told(self.wishing.tries)
    }

    /// Runs a timer of one of its abilities, and returns what that tells.
    pub fn wake_one(&mut self, index: usize, timer: usize, now: f64, dice: &mut Dice) -> Told {
        let memory = &mut self.all[index - self.gone].memory;
        self.using
            .program
            .wake_up(timer, memory, now, &mut || dice.roll());
        self.told(index)
    }

    /// Lets one of its abilities live for a frame.
    pub fn frame(&mut self, index: usize, now: f64, dice: &mut Dice) -> Told {
        self.run(index, self.using.frame, now, dice)
    }

    /// Tries one of its abilities.
    pub fn attempt(&mut self, index: usize, sense: Sense, now: f64, dice: &mut Dice) -> Told {
        let is = |value: bool| f64::from(u8::from(value));
        let target = sense.target;
        let values = [
            is(sense.stands),
            sense.health,
            is(target.is_some()),
            target.map_or(0.0, |it| it.health),
            target.map_or(0.0, |it| it.away),
            target.map_or(0.0, |it| it.angle),
            is(target.is_some_and(|it| it.is_free)),
        ];
        let memory = &mut self.all[index - self.gone].memory;
        for (place, value) in self.using.senses.iter().zip(values) {
            memory.set(*place, value);
        }
        self.run(index, self.using.tries, now, dice)
    }

    /// Lets something hit the bot. An ability only begins later by that.
    pub fn hit(&mut self, damage: f64, now: f64, dice: &mut Dice) {
        for index in self.own() {
            self.all[index - self.gone]
                .memory
                .set(self.using.damage, damage);
            self.run(index, self.using.hit, now, dice);
        }
    }

    /// Ends one of its abilities before its time.
    pub fn stop(&mut self, index: usize, now: f64, dice: &mut Dice) {
        self.run(index, self.using.stop, now, dice);
    }

    /// Tells the rules whether the bot cannot attack, whether it cannot use any ability, and whether it does not even try.
    pub fn block(&mut self, [attack, all, is_held]: [bool; 3]) {
        let is = |value: bool| f64::from(u8::from(value));
        for (place, value) in self.wishing.blocks.iter().zip([attack, is_held]) {
            self.wishes.set(*place, is(value));
        }
        for skill in &mut self.all {
            let is_blocked = skill.is_dry || skill.deed.is_blocked([attack, all], self.is_busy);
            skill.memory.set(self.using.blocked, is(is_blocked));
        }
    }

    /// Runs the timer whose time came first, and returns what it does. There may be none left whose time has come.
    pub fn next(&mut self, now: f64, dice: &mut Dice) -> Option<Due> {
        let abilities = self.all.iter().map(|skill| skill.memory.next()).enumerate();
        let first = abilities.min_by(|(_, one), (_, other)| one.total_cmp(other));
        let first = first.filter(|(_, time)| *time < self.wishes.next());
        let roll = &mut || dice.roll();
        let Some((index, _)) = first else {
            let program = &self.wishing.program;
            let is_due = program.wake_first(&mut self.wishes, now, roll);
            let tries = self.wishes.has_told(self.wishing.tries);
            return is_due.then_some(if tries { Due::Try } else { Due::Nothing });
        };
        let program = &self.using.program;
        let is_due = program.wake_first(&mut self.all[index].memory, now, roll);
        is_due.then(|| Due::Skill(self.gone + index, self.told(self.gone + index)))
    }

    /// Runs a rule of one of its abilities, and returns what that tells.
    fn run(&mut self, index: usize, rule: Rule, now: f64, dice: &mut Dice) -> Told {
        let memory = &mut self.all[index - self.gone].memory;
        let program = &self.using.program;
        program.run(rule, memory, now, &mut || dice.roll());
        self.told(index)
    }

    /// Returns what the last run of the rules for an ability told.
    fn told(&self, index: usize) -> Told {
        let memory = &self.all[index - self.gone].memory;
        let [begins, moves, ends] = self.using.tells.map(|tell| memory.has_told(tell));
        Told {
            begins,
            moves,
            ends,
        }
    }
}

/// Returns a new memory of some rules with these settings.
fn filled(program: &Program, settings: Settings) -> Memory {
    let mut memory = program.memory();
    for (name, value) in settings {
        let place = program.place(name);
        memory.set(place.unwrap_or_else(|error| panic!("{error}")), *value);
    }
    memory
}
