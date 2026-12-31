//! The arena, which plays a scenario of KovaaKs as the game does (docs/porting-followup.md, C-107).

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

pub mod adapting;
pub mod aim;
pub mod arms;
pub mod being;
pub mod bodies;
pub mod cells;
mod changes;
pub mod dance;
pub mod darts;
pub mod fate;
pub mod habits;
pub mod health;
pub mod help;
pub mod jolts;
pub mod lives;
pub mod lumps;
pub mod objects;
pub mod places;
pub mod recall;
pub mod recorders;
pub mod role;
pub mod score;
pub mod shots;
pub mod show;
pub mod sight;
pub mod skins;
mod stamps;
mod start;
pub mod strikes;
pub mod tale;
pub mod targets;
pub(crate) mod timers;
pub mod turns;

use crate::SIMULATION;
use crate::clocks::Clock;
use crate::zones::crowd::Blocker;
use crate::zones::figure::Mind;
use crate::zones::figure::hands::Wish;
use crate::zones::passing::Passed;
use crate::zones::pilot::track::Track;
use crate::zones::pilot::{Due, Route, Steering};
use crate::zones::skills;
use adapting::Adapted;
use aim::{Aiming, Trigger};
use arms::{Arming, Changing};
use being::Being;
use bodies::Mold;
use cells::Ball;
use changes::Changes;
use contracts::run::{Stroke, Sums};
use contracts::scenario::map::Zone;
use dance::Notice;
use darts::Flight;
use fate::Blow;
use geometry::maths::Maths;
use geometry::mesh::Placement;
use geometry::space::Point;
use health::single;
use help::{Cause, Helping};
use logic::Ledger;
use objects::{Deed, Object};
use physics::PHYSICS;
use physics::heights::dice::Dice;
use physics::obstacles::{Form, Trunk};
use places::{Place, Search};
use recorders::{Fresh, Recorders, Step};
use role::{Limits, Prelude, Slot};
use score::Score;
use sight::{Seen, Walls};
use std::sync::Arc;
use tale::Tale;
use targets::{Choosing, Outcome};
use timers::Timers;

/// The rules of the game.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    /// How bots move.
    pub steering: &'static Steering,
    /// How they aim.
    pub aiming: &'static Aiming,
    /// How they choose their targets.
    pub choosing: &'static Choosing,
    /// How weapons shoot and reload.
    pub arming: &'static Arming,
    /// When bots change them.
    pub changing: &'static Changing,
    /// How they help their player.
    pub helping: &'static Helping,
    /// What characters notice for their poses.
    pub noticing: Notice,
}

/// The clock of a run whose frames are uneven.
struct Wobble {
    /// Where the chance for that comes from.
    dice: Dice,
    /// How long a frame is on average.
    beat: f64,
    /// After how many frames one ends exactly when it should.
    apart: usize,
}

/// A scenario that can be played.
#[derive(Clone)]
pub struct Stage<'a> {
    /// Its characters. The player comes first.
    pub slots: &'a [Slot<'a>],
    /// What the game makes of it for free play.
    pub prelude: Prelude<'a>,
    /// Where they appear.
    pub places: &'a [Place],
    /// The path of each of these places.
    pub routes: Arc<[Route]>,
    /// The recording that the player repeats each time that he appears, if there is one.
    pub first: Option<Arc<Track>>,
    /// The objects on its map.
    pub zones: &'a [Zone],
    /// The height of the lowest corner of its map.
    pub lowest: f64,
    /// What stops lines and characters.
    pub walls: Walls<'a>,
    /// The rules of its game.
    pub rules: Rules,
    /// What ends a run.
    pub limits: Limits,
    /// Whether it blocks cheats, such as the help of weapons with aiming, and whether nobody knows where targets will be
    /// (`BlockCheats` and `BlockProjectilePredictors`).
    pub blocks: [bool; 2],
    /// How many aim profiles the numbers of [`habits::Shared`] go up to.
    pub sights: usize,
    /// How much faster whatever has the gravity 1 falls in a second.
    pub pull: f64,
    /// The length of a frame of its game in seconds.
    pub beat: f64,
}

/// A run of a scenario.
pub struct Arena<'a> {
    /// The scenario.
    stage: Stage<'a>,
    /// Its characters.
    pub all: Vec<Being<'a>>,
    /// What each of them can know about the others.
    pub seen: Vec<Seen>,
    /// A body of each form that their parts with flat sides have.
    forms: [Option<Trunk>; 2],
    /// The pieces of the models of others that the character who moves now cannot move through, each with the number of the other one.
    pads: Vec<(usize, Blocker)>,
    /// The number of the player, if there is one.
    pub(crate) player: Option<usize>,
    /// The objects on the map.
    objects: Vec<Object>,
    /// What they still have to do, and to whom.
    deeds: Vec<(usize, Deed)>,
    /// To which of them the part of a character comes now. One that is put somewhere else meanwhile adds its own at the end.
    met: Vec<usize>,
    /// Which of them the capsule of a character passed in this frame: on which of its ways, after which part of that, and the number.
    passed: Vec<Passed>,
    /// How many times objects have put a character somewhere else within one step.
    leaps: usize,
    /// The timers that all of them share.
    timers: Timers,
    /// The order in which all of them have their steps.
    pub recorders: Recorders,
    /// Where these are written down.
    ledger: Ledger,
    /// The projectiles that fly.
    pub darts: Vec<Flight>,
    /// How many there have been so far.
    shot: usize,
    /// The balls in which nobody appears now.
    balls: Vec<Ball>,
    /// What looks for the places where characters appear.
    search: Search,
    /// Whom the shots of now have hit, with the damage of each. A shot that comes from another one adds its own at the end.
    found: Vec<(usize, f64, bool)>,
    /// Where those of the last shot begin.
    base: usize,
    /// Whom a ray goes through: the part of its way, the number, the point, and whether it is the head.
    struck: Vec<(f64, usize, Point, bool)>,
    /// How many frames are over.
    frames: u64,
    /// What makes its frames uneven, if anything does.
    clock: Option<Wobble>,
    /// The time of whoever does something now, at the end of the frame that is played. That is the time of the game, or that of a character
    /// ([`Arena::within`]).
    pub now: f64,
    /// The time of the game at the start of this frame.
    start: f64,
    /// The time of the game at its end.
    time: f64,
    /// The same as the game tells it to weapons and zones, which adds the frames up with 32 bits (`GetTimeSeconds`, 0x142d51f10). In the game it goes on since the level was loaded, so nobody
    /// knows its last digits.
    pub world: f64,
    /// How many seconds the player has left.
    pub(crate) left: f64,
    /// How the scenario has changed its bots.
    pub adapted: Adapted,
    /// Which of the aim profiles are simple by now.
    simple: Vec<bool>,
    /// Where the settings of a weapon have the time between two shots, if its rules know that.
    gap: Option<usize>,
    /// Whether something ended the run.
    pub is_over: bool,
    /// The points of the player and what his shots have done, as they were when that happened.
    result: Option<(Option<f64>, Sums)>,
    /// What the weapons of the player have done.
    pub(crate) tale: Tale,
    /// The keys that the player has pressed or let go of and that wait for the next frame, in their order.
    strokes: Vec<Stroke>,
    /// How many degrees a 16:9 screen of the player shows from left to right without sights, and how many times as wide as high his picture is.
    pub(super) screen: [f64; 2],
    /// What counts for his points.
    score: Score,
}

impl<'a> Arena<'a> {
    /// Begins a run, in which all chance comes from a seed.
    pub fn new(stage: Stage<'a>, seed: u64) -> Self {
        let stage = Stage {
            beat: f64::from(stage.beat as f32),
            ..stage
        };
        let mut dice = Dice(seed);
        let ledger = Ledger::new();
        let mut all = Vec::new();
        let recorders = Recorders::new(stage.slots.len());
        all.extend(stage.slots.iter().enumerate().map(|slot| {
            let switch = recorders.list(slot.0);
            Being::new(&stage, slot, dice.fine().to_bits(), [&ledger, &switch])
        }));
        let mut simple = Vec::new();
        simple.resize(stage.sights, false);
        for being in &mut all {
            being.load_sights(&mut simple);
        }
        let mut seen = Vec::new();
        seen.extend(all.iter().map(|being| Seen {
            rest: being.spare.map(|_| Box::default()),
            ..being.seen()
        }));
        let mut objects = Vec::new();
        objects.extend(stage.zones.iter().map(|zone| Object::new(zone, all.len())));
        objects.extend([Object::pit(stage.lowest, all.len())]);
        let mut arena = Self {
            player: all.iter().position(|being: &Being| being.wits.is_none()),
            all,
            seen,
            forms: bodies::forms(),
            pads: Vec::new(),
            objects,
            deeds: Vec::new(),
            met: Vec::new(),
            passed: Vec::new(),
            leaps: 0,
            timers: Timers::default(),
            recorders,
            ledger,
            darts: Vec::new(),
            shot: 0,
            balls: Vec::new(),
            search: Search::default(),
            found: Vec::new(),
            base: 0,
            struck: Vec::new(),
            frames: 0,
            clock: None,
            now: 0.0,
            start: 0.0,
            time: 0.0,
            world: 0.0,
            left: stage.limits.time,
            adapted: Adapted::new(stage.limits.adapting),
            simple,
            gap: stage.rules.arming.place("interval").ok(),
            is_over: false,
            result: None,
            tale: Tale::default(),
            strokes: Vec::new(),
            screen: [SIMULATION.arena.field, SIMULATION.arena.wide],
            score: Score::default(),
            stage,
        };
        arena.begin_to_adapt();
        arena.begin();
        arena
    }

    /// Notices how a character is now, so that others can know that.
    fn refresh(&mut self, index: usize) {
        let stamp = self.all[index].stamp();
        if stamp.is_none() || stamp != self.seen[index].stamp {
            self.tell(index);
            self.seen[index].stamp = stamp.or_else(|| self.all[index].stamp());
        }
    }

    /// Tells others how a character is now.
    fn tell(&mut self, index: usize) {
        self.all[index].fit(self.seen[index].outline.as_ref());
        self.all[index].show(&mut self.seen[index]);
        self.all[index].changes = Changes::NONE;
        let rest = self.seen[index].rest.take();
        self.seen[index].rest = self.all[index].rest(rest);
        if self.seen[index].rest.is_some() {
            self.seen[index].around.set(None);
        }
    }

    /// Lets the frames end at uneven moments, as on a real computer, but for the last one of each picture. The rate stays the same, and chance comes from a seed.
    pub(super) fn run_unevenly(&mut self, seed: u64) {
        self.clock = Some(Wobble {
            dice: Dice(seed),
            beat: self.stage.beat,
            apart: (PHYSICS.clock.frame / self.stage.beat).round() as usize,
        });
    }

    /// Returns how long a frame is on average.
    pub(super) fn usual_beat(&self) -> f64 {
        let clock = self.clock.as_ref();
        clock.map_or(self.stage.beat, |clock| clock.beat)
    }

    /// Returns when this frame ends, and gives it that length for everything in it. An uneven one ends anywhere nearer to its own even end than to those of its neighbours.
    /// The game keeps the length of a frame with 32 bits, and its clock adds them up with 64 (0x143051140, +0x140).
    fn end_of_frame(&mut self) -> f64 {
        let Some(clock) = &mut self.clock else {
            return self.time + f64::from(self.stage.beat as f32);
        };
        let aside = if (self.frames as usize).is_multiple_of(clock.apart) {
            0.0
        } else {
            clock.dice.fine() - 0.5
        };
        let end = (self.frames as f64 + aside) * clock.beat;
        let beat = f64::from((end - self.time) as f32);
        self.stage.beat = beat;
        for being in &mut self.all {
            being.keep_time(beat);
        }
        self.time + beat
    }

    /// Plays a frame of the game, in which the player wants to do something. What a timer has made comes last (0x142d51b00, 0x14304e390 and
    /// 0x14304bb50). The time of the run and the difficulty only live after the whole tick of the world, because they belong to none (0x142c65bc2 and 0x143051b80).
    pub fn frame(&mut self, wish: &Wish) {
        if self.is_over {
            return;
        }
        self.start = self.time;
        self.begin_timers();
        self.frames += 1;
        self.time = self.end_of_frame();
        self.now = self.time;
        self.world = single(self.world + self.stage.beat);
        for being in &mut self.all {
            being.grow_older(self.stage.beat);
        }
        self.recorders.begin(self.stage.beat);
        self.begin_queue(wish);
        self.follow_queue();
        self.each(|arena, index| {
            if arena.recorders.is_led(index) {
                arena.animate(index);
            }
        });
        self.each(|arena, index| {
            if arena.recorders.is_led(index) {
                arena.act(index);
            }
        });
        for being in &mut self.all {
            being.settle(self.stage.beat);
        }
        self.recorders.admit();
        self.count_strafes();
        self.replay_all();
        if self.frames == 1 {
            self.recorders.settle();
        }
        self.begin_new();
        self.recorders.admit();
        for index in 0..self.all.len() {
            self.place_camera(index);
        }
        self.begin_new();
        self.recorders.admit();
        self.wait_for_poses();
        self.run_timers(None);
        self.focus();
        if !self.is_over {
            self.begin_new();
            self.end_queue();
        }
        self.run_out();
        self.adapt();
        self.draw();
    }

    /// Lets everything live for this frame that has come into the queue since the last group, in the order in which it was made: projectiles, abilities of
    /// the next bot of a rotation, and recorders. What is made by that waits until the queue takes it in (0x14304bb50).
    fn begin_new(&mut self) {
        while let Some(fresh) = self.recorders.take_next() {
            match fresh {
                Fresh::Dart(id) => self.begin_dart(id),
                Fresh::Burn(id) => self.burn_dart(id),
                Fresh::Skills(index) | Fresh::Recorder(index) | Fresh::Weapon([index, _])
                    if self.all[index].has_left => {}
                Fresh::Weapon([index, weapon]) => {
                    self.within(index, |arena| arena.live(index, weapon))
                }
                Fresh::Skills(index) => self.within(index, |arena| arena.begin_skills(index)),
                Fresh::Recorder(index) if self.recorders.is_on(index) => {
                    self.within(index, |arena| arena.replay(index))
                }
                Fresh::Recorder(_) => {}
                Fresh::Reel(step) => self.go_on(step),
            }
        }
        self.clear_darts();
    }

    /// Lets everything live that is new since the timers, and then what is made by that, again and again until nothing is new or the engine gives up
    /// (0x14304e390).
    fn end_queue(&mut self) {
        for _ in 0..SIMULATION.arena.rounds {
            if !self.recorders.admit() {
                return;
            }
            self.begin_new();
        }
        self.give_up();
    }

    /// Lets everything that is still new live as usual from the next frame on, because the engine has given up for this one (0x14304a670).
    fn give_up(&mut self) {
        self.recorders.admit();
        while let Some(fresh) = self.recorders.take_next() {
            match fresh {
                Fresh::Skills(index) => self.all[index].figure.settle_skills(),
                Fresh::Dart(_)
                | Fresh::Burn(_)
                | Fresh::Recorder(_)
                | Fresh::Weapon(_)
                | Fresh::Reel(_) => {}
            }
        }
    }

    /// Lets everything live for a frame whose step waits for no other one, in the order of the places in the queue (0x14304b890): controllers, weapons,
    /// abilities, what holds these, the objects of the map that hurt, and the flight of projectiles. What has lost its step by then does nothing any more.
    fn begin_queue(&mut self, wish: &Wish) {
        let mut at = 0;
        while let Some((step, is_on)) = self.recorders.first(at) {
            at += 1;
            let is_there = step.index().is_none_or(|index| !self.all[index].has_left);
            if is_on && is_there {
                self.begin_step(step, wish);
            }
        }
    }

    /// Lets everything live for a frame that has waited for something in the first part of that, in the order in which this was done (0x14304bf40 and
    /// 0x143043ff0): a movement for its controller, the own step of a projectile for its flight, and a body for a movement that has waited for nothing.
    fn follow_queue(&mut self) {
        let mut at = 0;
        while let Some((step, _)) = self.recorders.first(at) {
            at += 1;
            match step {
                Step::Mind(index) if !self.all[index].has_left => {
                    self.within(index, |arena| arena.travel(index))
                }
                Step::Walk(index) if !self.all[index].has_left => self.within(index, |arena| {
                    arena.animate(index);
                    arena.act(index);
                }),
                Step::Dart(id) => self.burn_dart(id),
                _ => {}
            }
        }
    }

    /// Lets something live for a frame that has its turn in the first part of that.
    fn begin_step(&mut self, step: Step, wish: &Wish) {
        match step {
            Step::Kit(index) => self.within(index, |arena| arena.press_skills(index)),
            Step::Rack(index) => self.within(index, |arena| arena.handle(index)),
            Step::Mind(index) => self.within(index, |arena| arena.lead(index, wish)),
            Step::Walk(index) => self.within(index, |arena| arena.travel(index)),
            Step::Skill([index, skill]) => self.within(index, |arena| arena.practise(index, skill)),
            Step::Gun([index, skill]) => self.within(index, |arena| arena.live_by(index, skill)),
            Step::Weapon([index, weapon]) => self.within(index, |arena| arena.live(index, weapon)),
            Step::Object(object) => self.tick(object),
            Step::Dart(id) => self.fly_dart(id),
            Step::Burn(id) => self.burn_dart(id),
            Step::Sway(_) | Step::Slow(_) => self.go_on(step),
        }
    }

    /// Lets a time line go on for a frame.
    fn go_on(&mut self, step: Step) {
        match step {
            Step::Sway(index) if !self.all[index].has_left => {
                self.within(index, |arena| arena.sway(index))
            }
            Step::Slow(index) if !self.all[index].has_left => {
                self.within(index, |arena| arena.recover(index))
            }
            _ => {}
        }
    }

    /// Lets an object of the map live for a frame. What it does to somebody takes effect before the next one looks.
    fn tick(&mut self, object: usize) {
        let deeds = &mut self.deeds;
        self.objects[object].tick(self.world, |index, deed| deeds.extend([(index, deed)]));
        self.do_deeds();
    }

    /// Lets the camera of the player look where he does once more, which the game does after all that waits for a time (0x142d51b00 and
    /// 0x142edf380). What hangs on it may touch somebody by that (0x142af8400 and 0x142b9b950).
    fn focus(&mut self) {
        let Some(player) = self.player else { return };
        if let Mind::Player(hands) = &mut self.all[player].figure.mind {
            hands.focus();
        }
        self.within(player, |arena| arena.clash(player));
    }

    /// Lets each character that is there do something in its own time. What waits for a controller comes after all others in the game: at the end of its
    /// queue as soon as that controller has lived (0x14304bf40, 0x143043ff0 and 0x14148e1a0). So they go in the order of their controllers.
    fn each(&mut self, mut step: impl FnMut(&mut Self, usize)) {
        let mut at = 0;
        while let Some(index) = self.recorders.after(at) {
            at += 1;
            if !self.all[index].has_left {
                self.within(index, |arena| step(arena, index));
            }
        }
    }

    /// Lets the controller of a character live for a frame. That of a bot does nothing while nobody can see it (0x141038ae0), and does not live any more
    /// once it has lost its last life (0x141034ee0). That of a player goes on turning his view and helping him, also while he is dead (0x142edd080 and
    /// 0x141139a20).
    fn lead(&mut self, index: usize, wish: &Wish) {
        if self.all[index].is_gone {
            return;
        }
        let begin = self.start_of(index);
        self.use_grips(index, wish.grips);
        let figure = &mut self.all[index].figure;
        let is_hidden = figure.is_hidden();
        if let Mind::Player(hands) = &mut figure.mind
            && hands.touch(wish.held, is_hidden)
        {
            self.return_by_hand(index);
        }
        let being = &mut self.all[index];
        being.figure.hover();
        let (bonds, is_away, is_hidden) = (
            being.figure.bonds(),
            being.figure.is_away(),
            being.figure.is_hidden(),
        );
        if let Mind::Player(hands) = &mut being.figure.mind {
            if is_hidden {
                hands.ignore(wish);
            } else {
                let up = hands.press(wish, bonds);
                being.arms.turn(up);
            }
            hands.swing();
            self.help(index);
            self.forget_jolts(index);
        } else if !is_hidden {
            self.steer(index);
        }
        if is_away {
            self.obey_track(index);
            self.refresh(index);
            return;
        }
        self.obey(index, begin);
        self.refresh(index);
        self.clash(index);
    }

    /// Lets a bot look for its target, choose its keys and aim.
    fn steer(&mut self, index: usize) {
        self.feel_floor(index);
        let (beat, walls) = (self.beat_of(index), self.stage.walls);
        let figure = &mut self.all[index].figure;
        figure.rig.lead = [figure.mind.front(), 0.0, 0.0];
        let mut outcome = Outcome::Same;
        self.think(index, |wits, around, now, dice| {
            around.aim.go_on(beat, &around.eyes, &mut around.view, dice);
            outcome = wits.frame(around, now, dice);
        });
        if outcome == Outcome::Lost && self.all[index].uses_weapons() {
            self.use_trigger(index, Trigger::Release);
        }
        let being = &mut self.all[index];
        let eyes = being.figure.eyes();
        let sees = self
            .player
            .is_some_and(|player| walls.sees(eyes, &self.seen[player]));
        let target = being.target().map(|target| &self.seen[target]);
        let mut sense = being.sense(sees, target, beat);
        sense.is_lost = outcome == Outcome::Lost;
        sense.is_found = outcome == Outcome::New;
        let is_free = |place| walls.is_free(place, sense.middle);
        let Mind::Pilot(pilot) = &mut being.figure.mind else {
            return;
        };
        let uses_keys = pilot.frame(&sense, is_free, self.now, &mut being.dice);
        let (aims, turns) = (pilot.aims(), pilot.turns_to_point());
        being.figure.be_led(uses_keys);
        if turns {
            being.figure.straighten();
            being.figure.follow_view();
        }
        if aims {
            let camera = self.camera(index);
            self.think(index, |_, around, _, dice| {
                let ends = around.eyes.target.map(|target| [camera, target.camera]);
                let is_free = || ends.is_some_and(|[from, to]| walls.is_free(from, to));
                around
                    .aim
                    .frame(beat, &around.eyes, is_free, &mut around.view, dice);
            });
        }
    }

    /// Does what the recording of a character has done with its keys and with its own step since the last time, in this order.
    fn obey_track(&mut self, index: usize) {
        while let Some(hold) = self.all[index].figure.mind.next_hold() {
            self.hold(index, hold);
        }
    }

    /// Does what the controller or the recording of a character wants at a time.
    fn obey(&mut self, index: usize, time: f64) {
        self.obey_track(index);
        let [dies, aims_anew] = self.all[index].figure.obey(time);
        if aims_anew {
            self.think(index, |_, around, _, dice| {
                around.aim.swerve(&around.eyes, &mut around.view, dice);
            });
        }
        if dies {
            self.die(index);
        }
    }

    /// Lets the keys for the abilities of a character do something (0x141053ef0). For a bot this comes after its abilities, because the game makes these
    /// before what holds their keys has its step (0x141053c10).
    fn press_skills(&mut self, index: usize) {
        let beat = self.beat_of(index);
        let being = &mut self.all[index];
        let pause = being.member.traits.patience;
        if being.figure.feel_keys(beat) {
            self.each_skill(index, |arena, skill| {
                arena.all[index].figure.use_key(skill, pause, arena.now)
            });
        }
        self.refresh(index);
    }

    /// Lets something happen to each of the abilities of a character, one place in their list after the other. What the first ones do may make it the
    /// next bot of a rotation, and then the later places have the abilities of that one (0x141039790 and 0x141053ef0).
    fn each_skill(&mut self, index: usize, mut act: impl FnMut(&mut Self, usize)) {
        let mut place = 0;
        while let Some(skill) = self.all[index].figure.own_skills().nth(place) {
            place += 1;
            self.feel_weapon(index);
            act(self, skill);
            self.finish(index);
        }
    }

    /// Lets the abilities of a character live for this frame that are new in it, because it has become the next bot of a rotation.
    fn begin_skills(&mut self, index: usize) {
        for skill in self.all[index].figure.new_skills() {
            self.practise(index, skill);
            self.live_by(index, skill);
        }
        self.all[index].figure.settle_skills();
    }

    /// Lets an ability of a character live for a frame.
    fn practise(&mut self, index: usize, skill: usize) {
        self.feel_weapon(index);
        self.all[index].figure.practise(skill, self.now);
        self.finish(index);
        self.refresh(index);
    }

    /// Lets the weapon live for a frame that only an ability shoots, if it has one.
    fn live_by(&mut self, index: usize, skill: usize) {
        if let Some(gun) = self.all[index].figure.gun(skill) {
            self.live(index, self.all[index].arms.slots() + gun);
        }
    }

    /// Lets the abilities of a character know which weapons can shoot now.
    fn feel_weapon(&mut self, index: usize) {
        let Being { figure, arms, .. } = &mut self.all[index];
        figure.feel_weapon(arms.is_busy(), |gun, waits| arms.can_shoot(gun, waits));
    }

    /// Lets what an ability of a character has just done take effect on others and on what the character carries.
    fn finish(&mut self, index: usize) {
        self.gain(index);
        self.carry_out(index);
    }

    /// Tells a character about the others that it cannot move through, as they are now.
    fn show_others(&mut self, index: usize) {
        let meets = self.all[index].meets();
        let [is_solid, meets_shapes] = meets;
        self.pads.clear();
        let others = self
            .all
            .iter()
            .enumerate()
            .filter(|(other, _)| meets_shapes && *other != index);
        self.pads.extend(
            others.flat_map(|(other, being)| being.skin.bodies().map(move |body| (other, body))),
        );
        let being = &mut self.all[index];
        let others = blockers(&self.seen, index, meets).chain(self.pads.iter().copied());
        being.figure.loosen(!is_solid);
        being.figure.meet(others.map(|(_, blocker)| blocker));
        let trunks = trunks(&self.seen, index, meets_shapes);
        being
            .figure
            .meet_trunks(trunks.filter_map(|(_, mold, place, body)| {
                let form = match mold {
                    Mold::Own(form) => Form::Trunk(self.forms[form].as_ref()?),
                    Mold::Cloth(hull) => Form::Hull(hull),
                };
                Some((form, place, body))
            }));
    }

    /// Lets a character whose recording could end now know whether a floor would carry it then, among the others as they are now
    /// (0x141044070).
    fn feel_floor(&mut self, index: usize) {
        if self.all[index].figure.can_end_track() {
            self.show_others(index);
            self.all[index].figure.feel_floor();
        }
    }

    /// Moves a character for a frame, which waits for its controller (0x142bd2a20 and 0x141045dc0).
    fn travel(&mut self, index: usize) {
        let begin = self.start_of(index);
        self.show_others(index);
        let being = &mut self.all[index];
        let meets = being.meets();
        being.figure.travel(begin);
        being.figure.halt(self.now);
        self.run_into(index, meets);
        self.finish(index);
        self.refresh(index);
        self.touch(index);
        self.clash(index);
    }

    /// Lets all others whom a character has met in its last frame notice that, too (0x142b5ed80).
    fn run_into(&mut self, index: usize, meets: [bool; 2]) {
        let [_, meets_shapes] = meets;
        let mut place = 0;
        while let Some(meeting) = self.all[index].figure.clash(place) {
            place += 1;
            let others = blockers(&self.seen, index, meets)
                .chain(self.pads.iter().copied())
                .map(|(other, _)| other);
            let mut others =
                others.chain(trunks(&self.seen, index, meets_shapes).map(|(other, ..)| other));
            if let Some(other) = meeting.other.and_then(|other| others.nth(other)) {
                self.all[other].figure.be_hit(&meeting);
            }
        }
    }

    /// Lets the keys of a character do what they do for its next frame, and lets its own times pass. That waits for its movement
    /// (0x142b73050 and 0x141075300).
    fn act(&mut self, index: usize) {
        self.notice_pose(index);
        let begin = self.start_of(index);
        let walls = self.stage.walls;
        let is_free = |from, to| walls.has_room(from, to);
        let speed = self.all[index].figure.speed();
        let lift = self.all[index].sway();
        self.all[index].figure.act([begin, self.now], lift, is_free);
        self.refresh(index);
        self.foresee(index, speed);
        self.flinch(index);
        self.pass_time(index);
        self.refresh(index);
        self.run_timers(Some(index));
        self.all[index].figure.bow([begin, self.now]);
        self.refresh(index);
        self.shake(index);
    }

    /// Lets all recordings go on whose recorders had a step as the frame began, after all characters have lived for it, each in the place of its recorder
    /// (0x1410493c0). Before that, the others lose what a recording has done with their keys that has been stopped in this frame.
    fn replay_all(&mut self) {
        self.recorders.hear();
        self.each(|arena, index| {
            if !arena.recorders.is_on(index) {
                arena.obey(index, arena.now);
                arena.refresh(index);
            }
        });
        let mut at = 0;
        while let Some((index, is_on)) = self.recorders.turn(at) {
            at += 1;
            if is_on && !self.all[index].has_left {
                self.within(index, |arena| arena.replay(index));
            }
            self.recorders.hear();
        }
    }

    /// Lets the recording of a character go on for a frame.
    fn replay(&mut self, index: usize) {
        self.feel_floor(index);
        let beat = self.beat_of(index);
        let being = &mut self.all[index];
        being.figure.replay(beat, self.now, &mut being.dice);
        self.obey(index, self.now);
        self.refresh(index);
    }

    /// Gives a character the health that its abilities have won.
    fn gain(&mut self, index: usize) {
        let being = &mut self.all[index];
        being.health.heal(being.figure.gained());
    }

    /// Runs a timer of the health of a character, which may change by itself then.
    fn live_on(&mut self, index: usize, timer: usize) {
        if let Some(damage) = self.all[index].health.wake(timer, self.now) {
            self.strike(index, &Blow::still(damage, Some(index)));
        }
    }

    /// Lets the delays of a character pass until it is there.
    fn pass_time(&mut self, index: usize) {
        let being = &mut self.all[index];
        let step = being
            .lives
            .step(&being.member.terms, self.stage.beat, self.time);
        if step.stops {
            being.figure.stop();
        }
        if step.lands {
            being.figure.land();
        }
        if step.plays {
            self.play_first(index);
        }
        if step.shows {
            self.show(index);
        }
    }

    /// Runs a timer from the heap of a character, or from that which all share.
    fn wake(&mut self, owner: Option<usize>, [number, timer]: [usize; 2]) {
        let (clock, place) = Clock::of(number);
        if clock == Clock::Dart {
            return self.end_dart(timer);
        }
        let index = owner.unwrap_or(place);
        if clock == Clock::Husk {
            return self.recorders.clear(index);
        }
        if index >= self.all.len() {
            self.recorders.leave(index);
            return;
        }
        if clock == Clock::Leave {
            return self.within(index, |arena| arena.take_away(index));
        }
        if clock == Clock::Relic {
            return self.within(index, |arena| arena.lose_skill(index, timer));
        }
        if !self.all[index].has_left {
            self.within(index, |arena| arena.wake_up(index, (clock, place), timer));
        }
    }

    /// Runs a timer of a character. Some of its clocks belong to one of its abilities, weapons or profiles.
    fn wake_up(&mut self, index: usize, (clock, place): (Clock, usize), timer: usize) {
        let now = self.now;
        let being = &mut self.all[index];
        match clock {
            Clock::Tries => self.try_skills(index, timer),
            Clock::Skill => {
                self.feel_weapon(index);
                self.all[index].figure.wake_skill(place, timer, now);
                self.finish(index);
            }
            Clock::Help => self.wake_help(index, timer),
            Clock::Late => self.tell_help(index, Cause::Begin),
            Clock::Targets => self.think(index, |wits, around, now, dice| {
                wits.wake(timer, around, now, dice);
            }),
            Clock::Aim => self.think(index, |_, around, _, dice| {
                around.aim.wake(timer, &around.eyes, &mut around.view, dice);
            }),
            Clock::Settling => being
                .wits
                .iter_mut()
                .for_each(|wits| wits.aim.end_settling()),
            Clock::Moves => self.wake_pilot(index, Due::Timer(timer)),
            Clock::Answer => self.wake_pilot(index, Due::Answer),
            Clock::Learn => self.wake_pilot(index, Due::Learn),
            Clock::Trigger => self.use_trigger(index, Trigger::Release),
            Clock::Arm => self.wake_arm(index, [place, timer]),
            Clock::Change => self.choose_arm(index, [place, timer]),
            Clock::Health => self.live_on(index, timer),
            Clock::Shield => being.health.bare(),
            Clock::Rise => {
                let walls = self.stage.walls;
                being
                    .figure
                    .rise(now, being.sway(), |from, to| walls.has_room(from, to));
            }
            Clock::Daze => being.figure.come_to(),
            Clock::Passage => self.go_through(index),
            Clock::Return => {
                being.lives.wake();
                self.respawn(index);
            }
            Clock::Place => self.place(index),
            Clock::Jumps => {
                being.lives.jump();
                being.figure.bar(false);
            }
            Clock::Pace => {
                let due = being.figure.go_on_with_pace();
                Clock::Pace.list(index, &self.ledger).again(timer, due);
            }
            Clock::Trail => self.remember(index, timer),
            Clock::Way => return self.measure_way(index, timer),
            Clock::Looks | Clock::Leave | Clock::Relic | Clock::Dart | Clock::Husk => return,
        }
        self.obey(index, now);
        self.refresh(index);
    }

    /// Runs a timer of what chooses the keys of a bot.
    fn wake_pilot(&mut self, index: usize, due: Due) {
        self.feel_floor(index);
        let (beat, walls) = (self.beat_of(index), self.stage.walls);
        let being = &mut self.all[index];
        let target = being.target().map(|target| &self.seen[target]);
        let sense = being.sense(false, target, beat);
        let is_free = |place| walls.is_free(place, sense.middle);
        if let Mind::Pilot(pilot) = &mut being.figure.mind {
            pilot.wake(due, &sense, is_free, self.now, &mut being.dice);
        }
    }

    /// Lets all bots hear a shot that listen to its character, such as those that have it as their target. They know how long the weapon
    /// takes until the next one, and each of them counts by its own time (the end of 0x141091260, 0x141038470).
    fn be_heard(&mut self, index: usize, weapon: usize) {
        let arm = self.all[index].arms.active(weapon);
        let settings = self.gap.zip(arm.map(|arm| &arm.settings));
        let gap =
            settings.and_then(|(gap, settings)| settings.iter().find(|(place, _)| *place == gap));
        let Some((_, gap)) = gap.copied() else {
            return;
        };
        for being in self.all.iter_mut().filter(|being| !being.has_left) {
            let [_, now] = being.clock;
            let hears = being
                .wits
                .as_ref()
                .is_some_and(|wits| wits.seeker.hears(index));
            if let Mind::Pilot(pilot) = &mut being.figure.mind
                && hears
            {
                pilot.hear(gap, now, &mut being.dice);
            }
        }
    }

    /// Runs a timer of the tries of a character, which may try all of its abilities one after the other (0x141039790).
    fn try_skills(&mut self, index: usize, timer: usize) {
        self.feel_weapon(index);
        let tries = self.all[index].figure.wake(timer, self.now);
        self.finish(index);
        if tries {
            self.each_skill(index, |arena, skill| arena.try_skill(index, skill));
        }
    }

    /// Takes an ability away that the last bot of a rotation had, with its ball, what it remembers and the weapon that only it shoots
    /// (0x1429f2780 and 0x141040bd0).
    fn lose_skill(&mut self, index: usize, skill: usize) {
        self.recorders.lose(index, skill);
        let being = &mut self.all[index];
        let gun = being.figure.gun(skill);
        being.swings.lose(skill);
        being.trails.lose(skill);
        being.figure.lose_skill(skill);
        if let Some(gun) = gun {
            being.arms.lose_gun(gun);
            let weapon = being.arms.slots() + gun;
            self.forget_weapon(index, weapon);
        }
    }

    /// Lets a character try one of its abilities. It uses no weapon of these while a recording has its weapons.
    fn try_skill(&mut self, index: usize, skill: usize) {
        let (walls, camera) = (self.stage.walls, self.camera(index));
        let being = &mut self.all[index];
        let uses_weapons = being.member.arsenal.uses_weapons && !being.figure.mind.deck().fights();
        let own = being.seen();
        let target = being.target().map(|target| &self.seen[target]);
        let target = target.filter(|target| !own.is_mate(target));
        let target = target.zip(being.wits.as_ref()).map(|(target, wits)| {
            let [from, to] = wits.aim.expected();
            let [yaw, pitch, _] = being.figure.camera().map(f64::to_radians);
            let ((sin, cos), (up, out)) = (yaw.sine_cosine(), pitch.sine_cosine());
            let ahead = geometry::space::Point::new(cos * out, sin * out, up);
            let angle = (to - from).unit().dot(ahead).clamp(-1.0, 1.0);
            skills::Target {
                health: target.health,
                away: (target.end.middle - own.end.middle).length(),
                angle: angle.arccosine().to_degrees(),
                is_free: walls.is_free(camera, target.end.camera),
            }
        });
        let sense = skills::Sense {
            stands: own.stands,
            health: own.health,
            target,
        };
        being.figure.attempt(skill, uses_weapons, sense, self.now);
    }
}

/// Returns the parts with flat sides of others that a character cannot move through: whose they are, their form, where they are and how they move.
fn trunks(
    seen: &[Seen],
    index: usize,
    meets_shapes: bool,
) -> impl Iterator<Item = (usize, Mold, Placement, Blocker)> {
    let others = seen.iter().enumerate();
    let others = others.filter(move |(other, _)| meets_shapes && *other != index);
    others.flat_map(|(other, seen)| {
        seen.bodies().filter_map(move |(limb, body)| {
            let (mold, place) = limb.part.trunk()?;
            Some((other, mold, place, body?))
        })
    })
}

/// Returns the bodies of others that a character cannot move through, each with its number: their capsules, and the parts that shots hit too, because
/// both answer to its capsule (0x14105d270 and 0x1410717e0). It meets both, only the capsules or nobody ([`Being::meets`]).
fn blockers(
    seen: &[Seen],
    index: usize,
    [is_solid, meets_shapes]: [bool; 2],
) -> impl Iterator<Item = (usize, Blocker)> {
    let others = seen.iter().enumerate();
    let others = others.filter(move |(other, _)| is_solid && *other != index);
    others.flat_map(move |(other, seen)| {
        let round = seen
            .bodies()
            .filter_map(move |(limb, body)| body.filter(|_| meets_shapes && limb.part.is_round()));
        seen.blocker
            .into_iter()
            .chain(round)
            .map(move |body| (other, body))
    })
}
