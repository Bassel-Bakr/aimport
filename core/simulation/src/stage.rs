//! The bots that are there at the same time, which appear, live and die (docs/app.md).

pub(crate) mod alarms;
mod anew;
mod chain;
mod clock;
pub mod containers;
pub mod customs;
pub mod events;
pub mod fields;
pub mod firearms;
pub mod gates;
mod play;
mod spawner;
pub mod strides;
pub mod tally;
#[cfg(test)]
mod tests;
mod vitals;

use crate::SIMULATION;
use crate::zones::actor::{Actor, Manners, Past};
use crate::zones::agenda::DELAYS;
use crate::zones::carried::Carried;
use crate::zones::crowd::Blocker;
use crate::zones::doors::Doors;
use crate::zones::passing::{Round, Snare};
use crate::zones::role::Role;
use chain::{Halt, TASKS, Task};
use contracts::scenario::{Bots, Order};
use geometry::space::{Point, Rotation};
use physics::PHYSICS;

use alarms::Alarms;
use clock::Clock;
use containers::Containers;
use customs::Customs;
use events::Feat;
use gates::{Grave, Husk, Lock, Search};
use physics::heights::dice::Dice;
use physics::obstacles::{Capsule, Obstacles};
use physics::walls::Rule;
use spawner::Spawner;
use tally::Tally;
use vitals::Vitals;

/// Returns a place as numbers with one digit after the point.
pub fn numbers(point: Point) -> [f32; 3] {
    point
        .axes()
        .map(|part| ((part * 10.0).round() / 10.0) as f32)
}

/// Returns how something is turned and how wide it is from its left to its right side, as a multiple of its mean width, as numbers for the page
/// (`Scene::turns`).
pub(crate) fn posture(turn: Rotation, aside: f64) -> [f32; 5] {
    let steps = SIMULATION.stage.fine;
    [turn.x, turn.y, turn.z, turn.w, aside].map(|part| ((part * steps).round() / steps) as f32)
}

/// Chooses which bot appears next.
pub(crate) struct Choice<'a> {
    /// The bots.
    bots: &'a Bots,
    /// The numbers of the kinds, as often as each of them is there.
    list: Vec<usize>,
    /// How many have been chosen in turn.
    count: usize,
    /// The weights of all kinds in the round of each place, one place after the other. It is 0 for a bot that has
    /// already been in its round.
    rounds: Vec<f64>,
}

impl<'a> Choice<'a> {
    /// Begins with the first one.
    pub(crate) fn new(bots: &'a Bots) -> Self {
        let kinds = bots.kinds.iter().enumerate();
        let list = kinds.flat_map(|(index, kind)| {
            let copies = kind.weight.round().max(1.0) as usize;
            std::iter::repeat_n(index, copies)
        });
        Self {
            bots,
            list: list.collect(),
            count: 0,
            rounds: rounds(bots),
        }
    }

    /// Returns the number of the kind that appears at one of the places of the list.
    pub(crate) fn next(&mut self, slot: usize, dice: &mut Dice) -> usize {
        match self.bots.order {
            Order::Fixed => self.list[slot % self.list.len()],
            Order::InTurn => {
                self.count += 1;
                (self.count - 1) % self.bots.kinds.len()
            }
            Order::Random => {
                let kinds = self.bots.kinds.iter();
                draw(kinds.map(|kind| kind.weight_at(slot)), dice)
            }
            Order::Rounds => self.next_in_round(slot, dice),
        }
    }

    /// Takes a bot out of the round of a place. A new round begins if none is left.
    fn next_in_round(&mut self, slot: usize, dice: &mut Dice) -> usize {
        let kinds = &self.bots.kinds;
        let first = slot * kinds.len() % self.rounds.len();
        let left = &mut self.rounds[first..first + kinds.len()];
        if left.iter().all(|weight| *weight <= 0.0) {
            for (weight, kind) in left.iter_mut().zip(kinds) {
                *weight = kind.weight_at(slot);
            }
        }
        let chosen = draw(left.iter().copied(), dice);
        left[chosen] = 0.0;
        chosen
    }
}

/// Returns the full rounds of all places if the bots appear in rounds. There is a single one if all places
/// are alike.
fn rounds(bots: &Bots) -> Vec<f64> {
    if bots.order != Order::Rounds {
        return Vec::new();
    }
    let places = bots.kinds.iter().map(|kind| kind.places.len()).max();
    let places = 0..places.unwrap_or_default().max(1);
    let weights = |place| bots.kinds.iter().map(move |kind| kind.weight_at(place));
    places.flat_map(weights).collect()
}

/// Returns how many bots are there if a scenario asks for so many. For a number below 0, that is none.
fn amount(asked: i64) -> usize {
    usize::try_from(asked).unwrap_or_default()
}

/// Draws the number of one of these weights. None that is 0 is drawn.
fn draw(weights: impl Iterator<Item = f64> + Clone, dice: &mut Dice) -> usize {
    let total: f64 = weights.clone().sum();
    let mut left = dice.roll() * total;
    let chosen = weights.clone().position(|weight| {
        left -= weight;
        left < 0.0
    });
    chosen.unwrap_or_else(|| {
        let last = weights
            .enumerate()
            .filter(|(_, weight)| *weight > 0.0)
            .last();
        last.map_or(0, |(index, _)| index)
    })
}

/// A bot that is there.
pub struct Living<'a, R> {
    /// Its number among all that have appeared.
    pub number: u64,
    /// The number of its kind.
    pub kind: usize,
    /// When it appeared.
    born: f64,
    /// Whether it has got the first hit, or needs none.
    is_awake: bool,
    /// The times of its health.
    vitals: Vitals,
    /// What its game has read of a file for it.
    pub(crate) shell: Shell,
    /// Whether its behavior tree and the bot itself still take a step in the frame in which a timer has just let it appear.
    steps: Option<[bool; 2]>,
    /// The bot.
    pub actor: Actor<'a, R>,
}

impl<R> Living<'_, R> {
    /// Returns the number of the kind whose body it has.
    pub(crate) fn dress(&self) -> usize {
        self.shell.guise.unwrap_or(self.kind)
    }
}

/// What the game has read of files for a bot, which it uses again and again (AB_M_BOT `Respawn Bot At Location & Initiate` 661 to 2691).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Shell {
    /// Whether it has no file and so no name any more, because chance has taken a number without one, or a try to let it appear has failed.
    pub is_blank: bool,
    /// Whether nobody sees it, which is so after it was to read the body of a missing file (`LoadBotModel` 678 to 916).
    pub is_hidden: bool,
    /// The number of the kind whose body it has read last, if that is not the one whose settings it has.
    pub guise: Option<usize>,
}

/// Whether others cannot move through a bot. The game asks the switch of the last file before it reads the next one, so it counts one file late (AB_M_BOT
/// `LoadBotModel` 10292 to 12322, `Load Bot Config` 997 and `Respawn Bot At Location & Initiate` 661 to 1114).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Bulk {
    /// Whether they cannot.
    pub is_solid: bool,
    /// What the file says that it has read last (`EnableBotCollisions?`).
    switch: bool,
    /// The number of the kind whose file it has, unless the last try to let it appear has failed or found none (`Bot_SGO`).
    file: Option<usize>,
}

impl Bulk {
    /// Tries to let the bot appear as a kind, or without a file, and tells whether it reads another file for that. Without one, nothing about it changes
    /// (`LoadBotModel` 950 to 1239).
    fn begin(&mut self, kind: Option<usize>) -> bool {
        let is_new = kind.is_some() && self.file != kind;
        self.file = kind;
        if is_new {
            self.is_solid = self.switch;
        }
        is_new
    }
}

/// How something of the player came to the place of a bot that it hit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Blow {
    /// The way from where it began to the place that it hit. For something that flies, it begins where that was at the begin of the
    /// frame, and for an explosion in its middle.
    pub way: Point,
    /// The number of the weapon whose push counts. For a ray, that is the one that the player has after the hit.
    pub arm: usize,
    /// Whether it flew there, and was no ray.
    pub flies: bool,
    /// How far the place that it hit is from the middle of what flew there or exploded, as a part of the radius of the explosion. It is
    /// 0 without an explosion.
    pub share: f64,
    /// When the shot came, by the end of the timer of that.
    pub at: f64,
}

/// A place in the list of the bots that are there at the same time.
pub struct Slot<'a, R> {
    /// The bot, if there is one.
    pub bot: Option<Living<'a, R>>,
    /// The number of its last kind, and what a bot of that takes from its last life.
    past: Option<(usize, Past)>,
    /// What its last bot leaves to the next one, if its game uses the same one again.
    carried: Option<Carried>,
    /// Whether a bot has already been there.
    was_used: bool,
    /// The number of the spawn point of its last bot, if the game closes them.
    gate: Option<usize>,
    /// The spawn points that its last bot keeps closed.
    held: Vec<usize>,
    /// Where the middle of the body of its last bot lies while that is dead. A bot that has not appeared yet lies in the middle of the map.
    lying: Point,
    /// What its last bot closes when somebody asks the dead one to.
    grave: Option<Grave>,
    /// What is there instead of a bot if the last one appeared without a file.
    husk: Option<Husk>,
    /// Its last bot, which is dead, as long as no other one has appeared. A timer of its events can still run, and its life can end once more.
    ghost: Option<Living<'a, R>>,
    /// The number of its last bot among all that have appeared.
    last: u64,
    /// Where its last bot went as it died: ahead and to the right.
    ways: [i8; 2],
    /// Whether the target of that began at the ground.
    was_low: bool,
    /// Whether it has no bot that could come, because there are fewer than the list has places.
    is_out: bool,
    /// What the game has read of files for its bot.
    shell: Shell,
    /// Whether others cannot move through its bot.
    bulk: Bulk,
    /// Whether the engine has already counted the delays of its dead bot in this frame.
    has_passed: bool,
    /// Whether the game goes through what its bot has asked for.
    is_granting: bool,
    /// Whether the movement of its bot has killed it in this frame. It goes away after its own step.
    has_fallen: bool,
    /// The delays that its last bot was waiting for when a timer of this frame ended its life. They are still in their list until the next frame.
    stuck: Option<[bool; DELAYS]>,
    /// How many bots the game has made for this place. A new one knows nothing of the last (`UPDATE BOT AMOUNT`).
    made: u32,
    /// Whether its bot has left the world. The game counts that among those that are there, so nobody takes its place.
    is_lost: bool,
}

/// Lets bots appear, live and die. All times are those of the game.
pub struct Stage<'a, R> {
    /// Seconds of a frame.
    pub(crate) beat: f64,
    /// The bots.
    bots: &'a Bots,
    /// Each kind in its room, if there is a place for it.
    roles: &'a [Option<Role<'a>>],
    /// How the game treats them.
    manners: Manners<'a, R>,
    /// Whether bots may wait for the first hit.
    can_wait: bool,
    /// Which one appears next.
    choice: Choice<'a>,
    /// The chance for the choice.
    dice: Dice,
    /// The chance for the delays.
    delays: Dice,
    /// The chance for how large bots are that appear at spawn points of the game.
    builds: Dice,
    /// The number from which the chance of each bot comes.
    seed: u64,
    /// Where the middle of the player is, if there is one.
    player: Option<Point>,
    /// Which part of the time of the run is left. It is 1 without an end.
    left: f64,
    /// How many bots have appeared.
    count: u64,
    /// The bots that are there at the same time.
    pub slots: Vec<Slot<'a, R>>,
    /// The body of each of them that others cannot move through, if it has one.
    blockers: Vec<Option<Blocker>>,
    /// What the rules of the game say besides how bots move, if somebody told them.
    pub(crate) customs: Option<&'a Customs>,
    /// When the frame ends that is played now. A timer that is set in it only begins then (0x1430716c8 to 0x14307190c, 0x143079612).
    until: f64,
    /// The heap of all timers.
    alarms: Alarms,
    /// The speed over the ground and the full one with which the player has moved last.
    walk: [f64; 2],
    /// How often the player has died.
    deaths: u32,
    /// The number of the frame that is played now, and whether its timers run, which is after the steps of all actors.
    turn: (u64, bool),
    /// Lets bots appear by these rules.
    spawner: Option<Spawner<'a>>,
    /// The places in the list of the bots that hurt the player without a shot, and how much.
    pub(crate) blows: Vec<(usize, f64)>,
    /// The clock of the run, if somebody plays it.
    clock: Option<Clock>,
    /// What counts for the score so far.
    pub tally: Tally,
    /// How many bots are there at the same time at most.
    most: usize,
    /// The number of bots for which the scenario or its last event has asked, which can be below 0 (`BotNumber` in `AI_Spawner_Manager`).
    asked: i64,
    /// This number and how many bots are there at the same time at most, as a run begins (`InitialBotNumber`).
    initial: (i64, usize),
    /// When the timer of each event of the scenario ends.
    timers: Vec<f64>,
    /// How many bots the player has killed.
    pub(crate) kills: u32,
    /// The place of the last bot that the player has hit.
    mark: Option<usize>,
    /// The number of the weapon that the player has.
    pub(crate) arm: usize,
    /// The numbers of the slots whose bots wait for another life, in the order in which they began to (`Available Bots Pool` of `AI_Spawner_Manager`).
    /// A bot can be there several times. The end of a run also leaves empty places there, and bots that still live.
    pool: Vec<Option<usize>>,
    /// The numbers of the slots whose bots the game counts among those that are there, in the order in which they appeared (`Spawned Bots`).
    spawned: Vec<usize>,
    /// Copies of that list, one after the other, for each time that an event takes bots away meanwhile.
    doomed: Vec<usize>,
    /// The bots that go away now because the run ends.
    leaving: Vec<usize>,
    /// What is still to be done in the middle of a death or of the end of the run.
    todo: Vec<(Task, f64)>,
    /// The number of the weapon that the player had as the end of the run stopped it, until the weapon knows that.
    pub(crate) halted: Option<usize>,
    /// How the rest of an event waits for the other weapon of the player.
    halt: Halt,
    /// How each spawn point is, if the game closes them.
    locks: Vec<Lock>,
    /// What the last tries to find a spawn point have left.
    search: Search,
    /// The body of the player.
    guest: Option<Capsule>,
    /// Whether the game has destroyed the player. Then no event reaches the score, the clock or the weapon any more.
    is_deserted: bool,
    /// The target of each of them that blinks of others cannot go through, if it has one.
    targets: Vec<Option<Capsule>>,
    /// The bodies that one of them cannot get into where a teleporter leads.
    bodies: Vec<Capsule>,
    /// The numbers of the slots of those that one of them has touched in its movement.
    touched: Vec<usize>,
    /// The boxes of the map that take somebody away or end the run, as they are now.
    boxes: Vec<Snare>,
    /// What is still to happen to somebody who has moved.
    round: Round,
    /// What the teleporters of the map remember.
    doors: Doors,
    /// How the blocks are that change during a run.
    containers: Containers<'a>,
}

impl<R> Default for Slot<'_, R> {
    /// Returns a place where no bot has been.
    fn default() -> Self {
        Self {
            bot: None,
            past: None,
            carried: None,
            was_used: false,
            gate: None,
            held: Vec::new(),
            lying: Point::default(),
            grave: None,
            husk: None,
            ghost: None,
            last: 0,
            ways: [0; 2],
            was_low: true,
            is_out: false,
            shell: Shell::default(),
            bulk: Bulk::default(),
            has_passed: false,
            is_granting: false,
            has_fallen: false,
            stuck: None,
            made: 0,
            is_lost: false,
        }
    }
}

impl<'a, R: Rule> Slot<'a, R> {
    /// Returns its bot, if shots and others can touch that.
    pub(crate) fn felt(&self) -> Option<&Living<'a, R>> {
        self.bot.as_ref().filter(|living| !living.actor.is_loose())
    }
}

impl<'a, R> Slot<'a, R> {
    /// Returns its bot, or the dead one, or both.
    fn all(&mut self) -> impl Iterator<Item = &mut Living<'a, R>> {
        self.bot.iter_mut().chain(&mut self.ghost)
    }
}

impl<R> Slot<'_, R> {
    /// Tells whether a timer of this frame has ended the life of its last bot, so that the delays of that are still in their list.
    pub(crate) fn is_stuck(&self) -> bool {
        self.stuck.is_some()
    }

    /// Tells whether the game has destroyed its last bot in the middle of something, so that nothing is left of it.
    fn is_empty(&self) -> bool {
        self.bot.is_none() && self.ghost.is_none() && self.husk.is_none() && !self.is_lost
    }

    /// Returns how many bots the game has made for this place.
    pub(crate) fn made(&self) -> u32 {
        self.made
    }

    /// Takes its bot away for good.
    fn dismiss(&mut self) {
        (self.bot, self.past, self.carried, self.grave) = (None, None, None, None);
        (self.ghost, self.husk, self.lying) = (None, None, Point::default());
        (self.was_used, self.is_out, self.is_lost) = (false, true, false);
        (self.shell, self.bulk) = (Shell::default(), Bulk::default());
        self.made += 1;
        self.held.clear();
    }

    /// Notes that its bot could not appear at a spawn point as a kind, or without a file. The dead one has no file any more then, like one from before version 1.4, so
    /// the next time that somebody asks it to, it closes that point (AB_M_BOT 5538, 7748 and 7772). It has read the body of that file, though (5477).
    fn fail(&mut self, gate: usize, kind: Option<usize>) {
        self.forget_kind();
        self.bulk.file = None;
        self.shell = Shell {
            is_blank: true,
            is_hidden: kind.is_none(),
            guise: kind.or(self.shell.guise),
        };
        let place = self.grave.map(|grave| grave.place).unwrap_or_default();
        let turn = self.grave.map(|grave| grave.turn).unwrap_or_default();
        self.grave = Some(Grave {
            place,
            turn,
            gate: Some(gate),
        });
    }

    /// Lets the next life of its bot read all settings again, because the last try to let it appear has failed
    /// (AB_M_BOT `Respawn Bot At Location & Initiate` 2658).
    fn forget_kind(&mut self) {
        if let Some(last) = &mut self.carried {
            last.kind = usize::MAX;
        }
    }
}

impl<R: Rule> Slot<'_, R> {
    /// Returns the body of the bot if others cannot move through it.
    fn blocker(&self) -> Option<Blocker> {
        self.bot.as_ref()?.actor.blocker()
    }
}

impl<'a, R: Rule> Stage<'a, R> {
    /// Returns an empty stage in a game with frames of some seconds. The seed decides about all chance.
    pub fn new(
        bots: &'a Bots,
        roles: &'a [Option<Role<'a>>],
        manners: Manners<'a, R>,
        (seed, beat): (u64, f64),
        can_wait: bool,
    ) -> Self {
        let mut all = Dice(seed.wrapping_mul(PHYSICS.distances.spread));
        let mut next = || all.fine().to_bits();
        let count = if bots.kinds.is_empty() {
            0
        } else {
            bots.count.max(1)
        };
        let slots = (0..count).map(|_| Slot::default());
        Self {
            beat,
            bots,
            roles,
            manners,
            can_wait,
            choice: Choice::new(bots),
            dice: Dice(next()),
            delays: Dice(next()),
            builds: Dice(next()),
            seed: next(),
            player: None,
            left: 1.0,
            count: 0,
            slots: slots.collect(),
            blockers: (0..count).map(|_| None).collect(),
            customs: None,
            until: 0.0,
            alarms: Alarms::default(),
            walk: [0.0; 2],
            deaths: 0,
            turn: (0, false),
            spawner: None,
            blows: Vec::new(),
            clock: None,
            tally: Tally::default(),
            most: count as usize,
            asked: i64::from(count),
            initial: (i64::from(count), count as usize),
            timers: Vec::new(),
            kills: 0,
            mark: None,
            arm: 0,
            pool: Vec::new(),
            spawned: Vec::new(),
            doomed: Vec::with_capacity(count as usize),
            leaving: Vec::with_capacity(count as usize),
            todo: Vec::with_capacity(count as usize * TASKS),
            halted: None,
            halt: Halt::default(),
            locks: Vec::new(),
            search: Search::default(),
            guest: None,
            is_deserted: false,
            targets: (0..count).map(|_| None).collect(),
            bodies: Vec::new(),
            touched: Vec::new(),
            boxes: Vec::new(),
            round: Round::default(),
            doors: Doors::default(),
            containers: Containers::new(beat),
        }
    }

    /// Tells it what stops characters, what stops shots and what ends the way of a ball, if these can change during a run.
    pub(crate) fn within(mut self, rooms: [&'a Obstacles; 3]) -> Self {
        self.containers.stand_in(rooms);
        self
    }

    /// Tells it what the rules of the game say besides how bots move. Such a scenario can also begin without any bot (`Spawn AI` 4929).
    pub fn ruled_by(mut self, customs: &'a Customs) -> Self {
        let count = customs.spawning.count.unwrap_or(i64::from(self.bots.count));
        self.asked = if customs.spawning.is_off { 0 } else { count };
        self.most = self.most.min(amount(self.asked));
        self.initial = (self.asked, self.most);
        let events = &customs.events.all;
        let feats = events.iter().flat_map(|event| &event.feats);
        let counts = feats.filter_map(|feat| match feat {
            Feat::Count(count) => Some(*count),
            _ => None,
        });
        let counts = counts.chain([self.asked]);
        let [least, most] = counts.fold([0; 2], |[least, most], count| {
            [least.min(count), most.max(count)]
        });
        let most = self.most.max(amount(most - least));
        let points = customs.gates.points.len();
        self.slots.resize_with(most, Slot::default);
        self.slots
            .iter_mut()
            .skip(self.most)
            .for_each(|slot| slot.is_out = true);
        self.blockers.resize_with(most, || None);
        self.targets.resize_with(most, || None);
        Self {
            customs: Some(customs),
            timers: vec![f64::INFINITY; events.len()],
            pool: (0..self.most).map(Some).collect(),
            locks: vec![Lock::default(); points],
            spawner: Some(Spawner::new(
                &customs.spawning,
                customs.events.is_ruling,
                self.beat,
            )),
            ..self
        }
    }

    /// Returns how many frames there are from one picture to the next.
    pub(crate) fn frames(&self) -> usize {
        (PHYSICS.clock.frame / self.beat).round() as usize
    }

    /// Begins a frame that ends at a time, if it has not begun yet.
    pub(crate) fn open(&mut self, until: f64) {
        if until > self.until {
            self.until = until;
            self.turn = (self.turn.0 + 1, false);
            self.tally.pass(self.beat);
            self.begin_timers();
        }
    }
}
