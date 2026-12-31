//! Lets a bot live in its room frame by frame, so that somebody can watch it or play against it.
//!
//! This is the run of a bot among the zones of a map with everything else that it does: it turns around at
//! walls by the rule of its game, others push it, and it dashes, stops and pushes itself up.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::acts::{Act, Acts, Axis, Cue, Done};
use super::agenda::{DELAYED, DELAYS, Delay, OTHERS, Others, Queue, TIMED, TIMERS, Timer, Told};
use super::bursts::{Aim, Bursts, Moment, Sense};
use super::carried::Carried;
use super::crowd::Blocker;
use super::gait::{Gait, Goal, Leader};
use super::gaze::{Focus, Gaze};
use super::glide::{Glide, Glider};
use super::growth::{Growth, Sizes};
use super::hops::{Hopper, Hops};
use super::keys::Keys;
use super::lean::Lean;
use super::legs::{Legs, Part, Stand, apart};
use super::marks::Marks;
use super::perch::Perch;
use super::reels::Squat;
use super::role::Role;
use super::stance::Stance;
use super::takes::{LISTS, Take};
use super::tries::{Tried, Tries};
use super::wings::Wings;
use super::{Fate, Run, begins_back, capsule, renew, renew_upright};
use crate::SIMULATION;
use crate::stage::alarms::before;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Area, Path};
use contracts::scenario::profiles::{
    Approach, Bot, Heading, Hitbox, Jumps, Movement, Pattern, Range, Renewal, Shape, Step, Swing,
};
use contracts::scene::Press;
use geometry::maths::Maths;
use geometry::mesh::Placement;
use geometry::space::Point;
use links::Links;
use logic::beats::{Since, lasting};
use logic::{Ledger, Memory};
use physics::PHYSICS;
use physics::distances::Rise;
use physics::distances::crossing::{Crossing, Sweep};
use physics::distances::{self, Way, draw};
use physics::drag::brake;

use physics::heights::dice::Dice;
use physics::jet::{Burner, Jet};
use physics::keys::{Key, Place};
use physics::obstacles::{Capsule, Line};
use physics::walking::{Climb, Own, Walls, directions, facing, moved, sight, time_of};
use physics::walls::{Rule, Side, Timers, View, end_time, leads_away, obey};
use std::array::from_fn;
use std::mem;
use std::ptr;
use std::sync::Arc;

mod links;
mod order;
mod strides;
mod visits;
mod vital;

/// What a game does with a bot in its own way.
#[derive(Debug)]
pub struct Manner<R> {
    /// The rules by which it turns around at walls: between left and right, and between ahead and back.
    pub turns: [R; 2],
    /// How its height changes besides its jumps.
    pub height: Height,
    /// How its target flies up and down by the rules of its game, if it does.
    pub wings: Option<Arc<Wings>>,
    /// How it walks by the rules of its game with its pattern, if it does.
    pub legs: Option<Arc<Legs>>,
    /// How it leaps and blinks by the rules of its game, if it does.
    pub bursts: Option<Arc<Bursts>>,
    /// Time of a frame of its game in seconds.
    pub beat: f64,
    /// How it keeps its distance with these times ahead and back, if it moves from one end of it to the other.
    pub sweep: Option<(Sweep, Swing)>,
    /// How it changes its size by itself, if it does.
    pub growth: Option<Growth>,
    /// What it does by itself at certain moments.
    pub acts: Arc<[Act]>,
    /// How its target flies one way up or down at a time, if it does.
    pub glider: Option<Glider>,
    /// How it tries to jump by itself, if it does so without a key.
    pub hops: Option<Hops>,
    /// Whether it begins on the ground below its target, which stays as far above it.
    pub is_raised: bool,
    /// How it walks to places beside it, and stops, crouches and jumps by looping timers, if its game does that.
    pub gait: Option<Arc<Gait>>,
}

/// How the height of a bot changes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Height {
    /// By its own times, until a floor or a ceiling stops it.
    #[default]
    Stopped,
    /// It has no times, and nothing takes away a speed that something else gave it.
    Kept,
    /// By a jetpack with its own times.
    Lifted(Jet),
}

/// The chance for each thing that a bot decides. They are apart, so that one more decision about something does
/// not change all others.
#[derive(Debug)]
struct Chances {
    /// For the sides.
    sides: Dice,
    /// For ahead and back.
    ahead: Dice,
    /// For up and down, and for jumps.
    height: Dice,
    /// For its patterns.
    patterns: Dice,
    /// For dashes, stops and pushes of itself.
    moves: Dice,
    /// For when it crouches.
    stoops: Dice,
    /// For what it does at certain moments, and for the ways of its target.
    acts: Dice,
    /// For a flight by the rules of its game.
    flight: Dice,
    /// For its way to the sides, ahead and back by the rules of its game.
    walk: Dice,
    /// For its leaps and blinks by the rules of its game.
    bursts: Dice,
    /// For its looping timers by the rules of its game.
    tries: Dice,
    /// For how large it is.
    build: Dice,
}

impl Chances {
    /// Returns those of the bot with a number. The one before that for its tries decides nothing, so that a seed gives the same bots as in older versions.
    fn new(seed: u64) -> Self {
        let mut all = Dice(seed.wrapping_mul(PHYSICS.distances.spread));
        let [
            sides,
            ahead,
            height,
            patterns,
            moves,
            stoops,
            acts,
            flight,
            walk,
            bursts,
            _,
            tries,
            build,
        ] = from_fn(|_| Dice(all.fine().to_bits()));
        Self {
            sides,
            ahead,
            height,
            patterns,
            moves,
            stoops,
            acts,
            flight,
            walk,
            bursts,
            tries,
            build,
        }
    }
}

/// Something that a bot does again and again.
#[derive(Debug, Clone, Copy)]
struct Clock {
    /// When it is time for it.
    next: f64,
    /// Until when it lasts.
    until: f64,
}

/// A fast move of a bot.
#[derive(Debug, Clone, Copy)]
struct Rush {
    /// Until when it lasts.
    until: f64,
    /// Its speed.
    speed: [f64; 2],
    /// Its speed up, if the bot does not fall.
    up: Option<f64>,
    /// Which part of its speed it leaves, if that is known.
    kept: Option<f64>,
    /// The speed of the bot before it.
    before: [f64; 2],
}

/// What a bot takes from one of its lives to the next, if the times of its patterns begin anew. All times are from its
/// death on.
#[derive(Debug, Clone, Copy)]
pub struct Past {
    /// The number of its pattern.
    turn: usize,
    /// Which of its patterns already came, as bits, if each comes once before any comes again.
    came: u64,
    /// When it takes the next one.
    until: f64,
    /// Whether it last moved to the right, and back.
    is_back: [bool; 2],
    /// When it turns around between ahead and back.
    turns: f64,
    /// What its rule for walls is about to do.
    timers: Option<Timers>,
    /// What it does with its keys.
    keys: Keys,
}

/// Gives a bot the manner of its game for one of its patterns.
pub type Manners<'a, R> = &'a dyn Fn(&Bot, Option<&Pattern>) -> Manner<R>;

/// What is known already as a life begins: the area that it keeps and a step away from that, how wide its body is and how long the middle part of that, and
/// where the player is.
type Known<'a> = (Option<(&'a Area, Point)>, Option<[f64; 2]>, Option<Point>);

/// A bot during one of its lives.
pub struct Actor<'a, R> {
    /// Which bot it is.
    role: &'a Role<'a>,
    /// The kind whose body it has, if that is another one.
    guise: Option<&'a Role<'a>>,
    /// Whether others cannot move through it, which its spawner decides.
    pub is_solid: bool,
    /// Its run.
    run: Run<'a>,
    /// Gives it the manner of its game for a pattern.
    manners: Manners<'a, R>,
    /// Its manner now.
    manner: Manner<R>,
    /// How it moves with its pattern.
    movement: Movement,
    /// Its chance.
    chances: Chances,
    /// Where the middle of the player is.
    player: Point,
    /// The direction from the feet of the player to their head.
    player_up: Point,
    /// How fast the player moves.
    pace: Point,
    /// How fast the physics found them to move in the last frame.
    drift: Point,
    /// How fast the player turned in the last frame from ahead to the right, in radians per second.
    spin: f64,
    /// Its directions ahead and to the right in its last movement, if they stay until the next one.
    faced: Option<[[f64; 2]; 2]>,
    /// The places between which the thing on which it stands has carried it in this frame.
    carrier: Option<[Placement; 2]>,
    /// Whether the player is gone.
    is_alone: bool,
    /// Whether it stood on the ground after its last movement. What pushes it up after that only takes it off the ground when it moves again.
    stood: bool,
    /// How its new directions lead to each other.
    links: Links,
    /// Its delays in the order in which they end.
    queue: Queue,
    /// Whether it waits for the first hit.
    sleeps: bool,
    /// What zones have done to it.
    fate: Fate,
    /// The number of its pattern if they follow each other.
    turn: usize,
    /// The number of the frame.
    frame: usize,
    /// The mean acceleration by the pushes of other bots.
    push: Point,
    /// The speed after its last move. A jump or a leap since then only changes it in the next one.
    settled: Option<Point>,
    /// How its target flies by the rules of its game, if it does.
    wings: Option<Wings>,
    /// How it walks by the rules of its game, if it does.
    legs: Option<Legs>,
    /// How it leaps and blinks by the rules of its game, if it does.
    bursts: Option<Bursts>,
    /// Where its blink begins and ends, if it is on its way.
    blink: Option<[Point; 2]>,
    /// Whether it was on such a way when the last frame ended, so that it has no keys.
    is_adrift: bool,
    /// Whether it is the same bot again, so that its settings are not read anew.
    is_again: bool,
    /// What its controller looks at. That of a bot that has never lived does not know about the player yet (`SetTargetFocus` 1232).
    gaze: Gaze,
    /// The whole speed that a leap is about to give it: to the sides, ahead and up.
    thrown: Option<([f64; 2], f64)>,
    /// When it lands again, because one of its acts has just pushed it down on the floor.
    lands: Option<f64>,
    /// When it pushes itself up.
    boosts: Clock,
    /// When it dashes.
    dashes: Clock,
    /// When it stops.
    stops: Clock,
    /// Its dash, if it makes one.
    rush: Option<Rush>,
    /// Whether it crouches.
    stoop: Key,
    /// How far down it is for that.
    stance: Stance,
    /// How wide and how high it is, as multiples of what it is at first.
    size: [f64; 2],
    /// Its jetpack with its own times, once it uses one.
    burner: Option<Burner>,
    /// Its way from one end of its distance to the other, if it moves like that.
    crossing: Option<Crossing>,
    /// What it does by itself at certain moments.
    acts: Acts,
    /// The way of its target, if that flies one at a time.
    glide: Glide,
    /// Its timer for the next try to jump.
    hopper: Hopper,
    /// Where its target is, if that is not always where its body is.
    perch: Option<Perch>,
    /// Where it moved in the last frame: to the sides, ahead or back, and up or down.
    ways: [f64; 3],
    /// When its acts wanted it to take the opposite directions, to the sides and ahead, if it has not yet.
    turned: [Option<f64>; 2],
    /// Until when its acts cannot turn it away from the two directions to the sides, and from those ahead and back.
    locked: [[f64; 2]; 2],
    /// Other bots that are in its way now.
    crowd: Vec<Line>,
    /// The targets of other bots that its blinks cannot go through.
    targets: Vec<Capsule>,
    /// What it takes from its last life, if it had one and does that.
    past: Option<Past>,
    /// The place to which it walks, if its game lets it do that.
    goal: Goal,
    /// Its looping timers by the rules of its game, if it has any.
    tries: Option<Tries>,
    /// The share of the time of the run that is left.
    left: f64,
    /// How wide its body is and how long the middle part of it is without any change of its size, as parts of its usual size.
    build: [f64; 2],
    /// How large its head is now and from the next change of its size on, as parts of its usual size and without any change.
    heads: [f64; 2],
    /// The same as the last change of its size or its way down to a crouch has left it.
    trunk: [f64; 2],
    /// How wide the round ends of its body are after the last change of its size.
    ends: f64,
    /// How wide it is from its left to its right side, as a multiple of its width.
    aside: f64,
    /// Its way down to a crouch by its looping timers.
    squat: Option<Squat>,
    /// Where it is on its way through its sizes.
    sizes: Sizes,
    /// Whether it lives without a file, as its last life has left it.
    is_hollow: bool,
    /// Which of its delays waited as an event ended its life, if the chain of that has not come to its end yet.
    fallen: Option<[bool; DELAYS]>,
    /// How often its events have ended its life in the middle of what they do, until the game has noticed each of these.
    falls: usize,
    /// Whether its death has ended the timer for the next swap of its profile.
    stays: bool,
    /// Whether it has taken its own step in this frame, whose end is still to come.
    has_acted: bool,
    /// Which delays of others wait, and since when.
    others: [Since; OTHERS],
    /// Those of all its delays that are over in this frame, until they do what they have waited for.
    ended: [Option<Delay>; DELAYS],
    /// In which order it sets the timers for its directions and its place, if somebody wants to know that.
    ledger: Ledger,
    /// The parts of the middle of its body and of its speed that its last pattern leaves it while it crouches by these timers. The class
    /// has 0 for both.
    low: [f64; 2],
    /// The number of the pattern that chance last found by the rules of its game.
    found: usize,
    /// Where it is in a recorded movement of its game, if it repeats one.
    take: Option<Take>,
    /// Which keys the player holds: ahead, back, left and right.
    led: [bool; 4],
    /// The size that its changes have given it, as a multiple of its own one (`CurrentSizeMultiplier`).
    scale: f64,
}

impl<'a, R: Rule> Actor<'a, R> {
    /// Begins the life with a number. The bot may have to wait for the first hit until it moves.
    pub fn new(
        role: &'a Role<'a>,
        seed: u64,
        manners: Manners<'a, R>,
        can_wait: bool,
        past: Option<Past>,
    ) -> Self {
        Self::inside(
            role,
            seed,
            manners,
            can_wait,
            past,
            (None, None, None),
            None,
        )
    }

    /// Begins the life with a number like [`Actor::new`], a step away from an area that it keeps or else in one that it draws. It can already be decided
    /// how wide its body is and how long the middle part of that, and known where the player is.
    pub(crate) fn inside(
        role: &'a Role<'a>,
        seed: u64,
        manners: Manners<'a, R>,
        can_wait: bool,
        past: Option<Past>,
        (area, build, player): Known<'a>,
        carried: Option<&Carried>,
    ) -> Self {
        let mut queue = carried.map(|it| it.queue.clone()).unwrap_or_default();
        queue.begin_life();
        let mut run = Run::new(&role.traveler, seed, area);
        let sleeps = can_wait && role.bot.waits;
        let last = past.and_then(|past| role.traveler.patterns.get(past.turn));
        if sleeps || last.is_some() {
            run.came = past.map_or(0, |past| past.came);
        }
        if let Some(last) = last {
            run.pattern = Some(&last.value);
        } else if role.bot.patterns_in_order {
            run.pattern = role.traveler.patterns.first().map(|it| &it.value);
        }
        let mut chances = Chances::new(seed);
        let mut first = |time: Option<(Range, bool)>| {
            let wait = time.map(|(pause, waits)| (draw(pause, &mut chances.moves), waits));
            Clock {
                next: wait.map_or(
                    f64::INFINITY,
                    |(wait, waits)| if waits { wait } else { 0.0 },
                ),
                until: 0.0,
            }
        };
        let bot = role.bot;
        let boosts = first(
            bot.boost
                .as_ref()
                .map(|it| (it.value.pause, it.value.waits)),
        );
        let dash = bot.dash.as_ref().map(|it| &it.value);
        let dash = dash.filter(|dash| dash.hits.is_none() && dash.time > 0.0);
        let dashes = first(dash.map(|dash| (dash.pause, dash.waits)));
        let stops = first(
            bot.freeze
                .as_ref()
                .map(|it| (it.value.pause, it.value.waits)),
        );
        let mut manner = manners(bot, run.pattern);
        let profiles = manner.gait.as_ref().map(|gait| &gait.profiles);
        let place = profiles.map(|profiles| profiles.first(&mut chances.patterns));
        if let Some(pattern) = place.and_then(|place| role.traveler.patterns.get(place)) {
            run.pattern = Some(&pattern.value);
            manner = manners(bot, run.pattern);
        }
        run.is_flat = manner.gait.as_ref().is_some_and(|gait| gait.is_flat);
        let last = carried.map(|it| it.goal).unwrap_or_default();
        let goal = Goal::new(
            manner.gait.as_ref().map(|gait| &gait.markers),
            manner.beat,
            run.middle(),
            last,
        );
        let acts = Acts::new(&manner.acts, &mut chances.acts, manner.beat);
        let mut wings = manner.wings.as_deref().cloned();
        if let Some(wings) = &mut wings {
            wings.keep_time(manner.beat);
            wings.begin(0.0, &mut chances.flight);
            if let Some(last) = carried.and_then(|it| it.wings.as_ref()) {
                wings.keep(last, carried.is_some_and(|it| it.is_same));
            }
        }
        let burner = carried.and_then(|it| {
            let (jet, burner) = it.burner.as_ref()?;
            let next = if let Height::Lifted(next) = &manner.height {
                next
            } else {
                jet
            };
            Some(burner.rest([jet, next], it.stood, it.pause, &mut chances.height))
        });
        let (burner, leapt) = burner.unzip();
        let mut actor = Self {
            role,
            guise: None,
            is_solid: false,
            manner,
            movement: Movement {
                speed: bot.character.movement.speed.max(0.0),
                ..bot.character.movement.clone()
            },
            run,
            manners,
            chances,
            player: player.unwrap_or(role.traveler.map.player_spawns[0].position),
            player_up: Point::new(0.0, 0.0, 1.0),
            pace: Point::default(),
            drift: Point::default(),
            spin: 0.0,
            faced: None,
            carrier: None,
            is_alone: false,
            stood: true,
            links: Links::new(),
            queue,
            sleeps,
            fate: Fate::default(),
            turn: place.or(past.map(|past| past.turn)).unwrap_or_default(),
            frame: 0,
            push: Point::default(),
            settled: None,
            wings,
            legs: None,
            bursts: None,
            blink: None,
            is_adrift: false,
            is_again: carried.is_some_and(|it| it.is_same),
            gaze: Gaze::after(if carried.is_some() {
                Focus::Player
            } else {
                Focus::Nothing
            }),
            thrown: None,
            lands: None,
            boosts,
            dashes,
            stops,
            rush: None,
            stoop: Key::default(),
            stance: Stance::default(),
            size: [1.0; 2],
            burner,
            crossing: None,
            acts,
            glide: carried.map_or_else(Glide::default, |it| Glide::after(it.flown)),
            hopper: Hopper::default(),
            perch: None,
            ways: [0.0; 3],
            turned: [None; 2],
            locked: [[0.0; 2]; 2],
            crowd: Vec::new(),
            targets: Vec::new(),
            past,
            goal,
            tries: carried.and_then(|it| it.tries.clone()),
            fallen: None,
            falls: 0,
            stays: false,
            low: [0.0; 2],
            found: carried.map_or(0, |it| it.found),
            take: carried.and_then(|it| it.take).filter(Take::is_waiting),
            led: [false; 4],
            scale: 1.0,
            left: 1.0,
            build: [1.0; 2],
            heads: [1.0; 2],
            trunk: [1.0; 2],
            ends: 1.0,
            aside: 1.0,
            squat: carried.and_then(|it| it.squat.clone()),
            sizes: Sizes::default(),
            is_hollow: false,
            has_acted: false,
            others: [None; OTHERS],
            ended: [None; DELAYS],
            ledger: Ledger::default(),
        };
        actor.run.keep_time(actor.manner.beat);
        actor.run.pending = carried.and_then(|it| it.shoved);
        if let Some((last, leapt)) = carried.zip(leapt.flatten()) {
            let mut last = last.clone();
            last.leap(last.died - last.pause + leapt);
            actor.run.pending = last.shoved;
        }
        actor.begin(0.0);
        actor.carry_on(carried);
        if actor.manner.gait.is_some() {
            actor.run.look_around();
        } else {
            actor.run.settle();
        }
        actor.run.hasten(actor.haste());
        let haste = actor.haste();
        if let Some(wings) = &mut actor.wings {
            wings.hasten(haste);
        }
        if actor.manner.gait.is_some() {
            actor.run.lean = Lean::of(actor.run.area.rotation);
        }
        actor.lower();
        actor.dress(build, carried.map_or(1.0, |it| it.scale));
        actor.faced = actor.as_put();
        actor.look_first();
        actor.bursts = actor.manner.bursts.as_deref().cloned();
        if let Some(bursts) = &mut actor.bursts {
            bursts.keep_time(actor.manner.beat);
        }
        actor.burst(Moment::Spawn, actor.front(), 0.0);
        if let Some((bursts, last)) = actor
            .bursts
            .as_mut()
            .zip(carried.and_then(|it| it.bursts.as_ref()))
        {
            bursts.go_on_from(last);
        }
        actor.step_up(carried.map(|it| it.stood));
        actor.take_size();
        actor
    }

    /// Does what it still does in the frame in which a timer has let it appear, after all timers: its behavior tree may take its first step, and the bot itself
    /// one too, in which it looks around and its delays already lose that frame (`SetActorTickEnabled` 5489 and 5509, 0x142a4a280, 0x14306a100, 0x142d60613). Others
    /// tell which of their delays wait and are over.
    /// Its delays only lose that frame if the dead one had none, because the engine counts them once in a frame (0x142d577b1).
    pub(crate) fn arise(&mut self, [asks, ticks]: [bool; 2], others: Others, counts: bool) {
        let Some(gait) = &self.manner.gait else {
            return self.pass_delays(others);
        };
        if asks {
            self.goal
                .appear(&gait.markers, self.run.middle(), self.run.half());
            self.gaze.step(None);
        }
        self.run.wake(&self.movement);
        self.stood = self.run.climb.stands;
        if self.manner.growth.is_some() {
            self.grow(self.run.beat * self.haste());
        }
        if ticks {
            let middle = self.middle();
            self.look_upright(0.0);
            self.walk(middle, 0.0);
            self.fire_up();
            self.tick(-self.run.beat);
            if counts {
                self.pass_delays(others);
            } else {
                self.wait_on(others.0);
            }
        }
    }

    /// Ends that frame after its delays, if it has taken a step of its own in it. A flight that it has begun by that runs in the same frame.
    pub(crate) fn end_arising(&mut self, ticks: bool) {
        if ticks && self.manner.gait.is_some() {
            self.flap(0.0);
            self.finish_acts(0.0, self.stood);
            self.warm();
        }
        self.fit(0.0);
    }

    /// Returns its directions ahead and to the right as its game puts it at its place, if that is a game in which it walks to places. Its controller only
    /// turns it at the begin of the next frame.
    fn as_put(&self) -> Option<[[f64; 2]; 2]> {
        self.manner.gait.as_ref().map(|_| {
            self.run
                .view
                .unwrap_or_else(|| facing(self.run.area.rotation))
        })
    }

    /// Goes on with what it knows from its last life. Its death puts its own speed back (`Disable Bot` 1431, 0x143077300), but timers
    /// that went on until its next life can have changed it again. If its settings are read again, it has its own speed until it goes down
    /// or up again (`Load Bot Config` 15639 in `AB_M_BOT`).
    fn carry_on(&mut self, carried: Option<&Carried>) {
        let Some(last) = carried else { return };
        if let Some((_, hopper)) = &last.hops {
            self.hopper.keep(hopper);
        }
        if let (Some(legs), Some(last)) = (&mut self.legs, &last.legs) {
            legs.keep(last);
        }
        self.go_on_still(last);
        self.acts.keep(last.heard, last.lives);
        self.acts.await_all(last.resumes);
        self.acts.await_ticks(last.ticks);
        self.acts.await_touches(last.touches);
        self.low = last.low;
        let body = self.block();
        if let Some(from) = self.squat.as_mut().and_then(|it| it.from.as_mut()) {
            *from = [0, 1].map(|part| from[part] / body[part]);
        }
        if let Some(pace) = last.pace.filter(|_| last.is_same) {
            self.acts.go_at(pace);
        }
        self.hurry();
    }

    /// Goes on with the timers for its directions and its jumps that have begun since its death, if it had a movement before and has none now. Their settings stay those of that
    /// movement (`InitLMP` 3059 and `JumpTimerEvent` 104021 in `AB_M_BOT`).
    fn go_on_still(&mut self, last: &Carried) {
        let Some(gait) = self.manner.gait.as_ref().filter(|gait| gait.is_still) else {
            return;
        };
        let legs = last.legs.as_ref().filter(|_| !gait.is_led);
        self.legs = legs.map(|legs| legs.left(gait.leftover, 0.0, &mut self.chances.walk));
        if let Some((hops, hopper)) = last.hops {
            self.manner.hops = Some(Hops {
                speed: gait.jump,
                room: gait.room,
                ..hops
            });
            self.hopper = hopper;
        }
    }

    /// Returns what the next life in its slot takes over if it dies at an age, if its game uses the same bot again.
    pub fn carried(&self, kind: usize, [age, died]: [f64; 2]) -> Option<Carried> {
        let gait = self.manner.gait.as_ref()?;
        let (body, above) = (self.block(), self.headroom());
        let jet = match self.manner.height {
            Height::Lifted(jet) => Some(jet),
            _ => None,
        };
        Some(Carried {
            beat: self.run.beat,
            kind,
            died,
            age,
            frame: (0, false),
            goal: self.goal.place(),
            pause: 0.0,
            is_same: false,
            legs: self.legs.clone(),
            wings: self.wings.clone(),
            burner: jet.zip(self.burner.as_ref().map(|it| it.since(age))),
            stood: self.run.climb.stands,
            hops: self.manner.hops.map(|hops| (hops, self.hopper)),
            touches: self.acts.touches(),
            count: self.run.spring.count,
            flown: self
                .wings
                .as_ref()
                .map(Wings::sent)
                .filter(|way| *way != 0.0)
                .unwrap_or(self.glide.last()),
            above: (above, (above >= gait.room).then_some(gait.jump)),
            found: self.found,
            scale: self.scale,
            pace: self.acts.paced(),
            resumes: self.acts.resumes(),
            ticks: self.acts.ticks().map(|tick| tick - age),
            low: self.low,
            lowest: gait.squat.counting(self.low)[1],
            squat: self.squat.clone().map(|mut squat| {
                squat.from = squat
                    .from
                    .map(|[wide, long]| [wide * body[0], long * body[1]]);
                squat
            }),
            haste: self.haste(),
            speed: self.run.speed(),
            shoved: self.run.pending,
            pushed: died,
            tries: self.tries.clone(),
            bursts: self.bursts.as_ref().and_then(|bursts| bursts.left(age)),
            take: self.take.filter(Take::is_waiting),
            queue: self.queue.clone(),
            heard: self.acts.heard(),
            lives: self.acts.lives(),
        })
    }

    /// Returns the shape of its body at first, which is that of another kind if a try to become that has failed.
    fn hitbox(&self) -> &'a Hitbox {
        &self.guise.unwrap_or(self.role).bot.character.hitbox
    }

    /// Returns the radius and half of the height of its body at its own size.
    fn block(&self) -> [f64; 2] {
        let hitbox = self.hitbox();
        [hitbox.radius, hitbox.height / 2.0]
    }

    /// Returns the same for the capsule with which it moves.
    fn walker(&self) -> [f64; 2] {
        let gait = self.manner.gait.as_ref();
        gait.and_then(|gait| gait.build.capsule)
            .unwrap_or_else(|| self.block())
    }

    /// Tells it that another bot has lived in its place before.
    pub fn come_back(&mut self) {
        self.run.climb.come_back();
    }

    /// Parts its target from its body if only that flies, and puts the body on the ground below it if it begins there.
    fn lower(&mut self) {
        let flies = self.manner.glider.is_some() || self.wings.is_some();
        let is_raised = self.manner.is_raised;
        if !flies && !is_raised {
            return;
        }
        let raised = if is_raised { self.run.sink() } else { 0.0 };
        self.perch = Some(Perch::new(raised));
    }

    /// Returns where the middle of its target is, which is that of its body for most bots.
    pub fn middle(&self) -> Point {
        let body = self.run.middle();
        match &self.perch {
            Some(perch) => perch.middle(body, self.axes()),
            None => body,
        }
    }

    /// Returns where the middle of its body is with its size now, and that size: how wide and how high it is, as
    /// multiples of what it is at first. The feet of a bot that crouches on the ground stay where they are.
    pub fn seen(&self) -> (Point, [f64; 2]) {
        let [wide, tall] = self.size;
        let half = self.hitbox().height / 2.0;
        let is_lower = self.role.bot.character.movement.crouch.shrinks_body;
        let drop = if self.manner.gait.is_some() {
            0.0
        } else if is_lower || self.run.climb.stands {
            half * (wide - tall) - self.run.lower / 2.0
        } else {
            0.0
        };
        (self.middle() - Point::new(0.0, 0.0, drop), self.size)
    }

    /// Returns what it presses now. One that follows a path or flies at the player has no keys.
    pub fn press(&self, now: f64) -> Option<Press> {
        let has_keys = self.role.path.is_none() && self.role.bot.approach.is_none();
        let Run {
            sides,
            ahead,
            climb,
            ..
        } = &self.run;
        let [jumps, sinks] = climb.holds(&self.movement, now);
        has_keys.then(|| Press {
            sideways: sides.half(now),
            forward: ahead.half(now),
            jumps,
            crouches: sinks || self.stoop.is_down,
        })
    }

    /// Returns where its keys have led as it chose its way for the last time: 1, 0 or -1 ahead and to the right.
    pub fn ways(&self) -> [i8; 2] {
        self.goal
            .ways
            .map(|way| way.partial_cmp(&0.0).map_or(0, |order| order as i8))
    }

    /// Returns the health that it has left.
    pub fn health(&self) -> f64 {
        self.run.health
    }

    /// Tells it where the middle of the player is, if there is still one. The engine answers 0, 0, 0 for one that is gone (0x14151f080 in the program of
    /// Aimbeast).
    pub fn face(&mut self, player: Option<Point>) {
        if player.is_none() && !self.is_alone && self.faced.is_none() {
            self.faced = Some(self.facing());
        }
        self.player = player.unwrap_or_default();
        self.is_alone = player.is_none();
    }

    /// Tells it how the body of the player leans.
    pub fn lean_player(&mut self, up: Point) {
        self.player_up = up;
    }

    /// Tells it how fast the player moves, and how fast the physics found them to move and to turn from ahead to the right in the last frame, in radians per
    /// second.
    pub fn tell_speed(&mut self, speed: Point, (drift, turn): (Point, f64)) {
        (self.pace, self.drift, self.spin) = (speed, drift, turn);
    }

    /// Returns the body of the player if it is a wall when the bot looks for walls (channel `WallDetection` of Aimbeast). One that is gone has none.
    fn guest(&self) -> Option<Capsule> {
        let [radius, half] = self.manner.gait.as_ref().filter(|_| !self.is_alone)?.guest;
        Some(Capsule {
            axis: self.player_up,
            ..Capsule::upright(self.player, [radius, half])
        })
    }

    /// Returns what a blink of another bot cannot go through (channel `Camera` of Aimbeast).
    pub fn barrier(&self) -> Option<Capsule> {
        self.manner.gait.as_ref().filter(|_| !self.is_loose())?;
        let [wide, tall] = self.size;
        let body = capsule(&self.role.bot.character, self.middle());
        Some(Capsule {
            radius: body.radius * wide,
            half: body.half * tall,
            axis: self.up(),
            ..body
        })
    }

    /// Tells it about the targets of the others.
    pub fn mind(&mut self, targets: impl Iterator<Item = Capsule>) {
        self.targets.clear();
        self.targets.extend(targets);
    }

    /// Tells it which keys the player holds: ahead, back, left and right.
    pub fn heed(&mut self, held: [bool; 4]) {
        self.led = held;
    }

    /// Returns which keys the player holds, unless the player is gone.
    fn led_by(&self) -> Option<[bool; 4]> {
        (!self.is_alone).then_some(self.led)
    }

    /// Returns its body if others cannot move through it.
    pub fn blocker(&self) -> Option<Blocker> {
        let (bot, middle) = (self.role.bot, self.run.middle());
        let usual = || Blocker::new(&bot.character.hitbox, middle);
        let feet = self.run.feet.as_ref();
        let body = || feet.map_or_else(usual, |feet| feet.capsule(middle).into());
        let (drift, turn) = feet.map_or_else(Default::default, |feet| {
            (feet.drift(middle, self.run.beat), feet.turn())
        });
        self.is_solid.then(|| {
            body()
                .moving(self.run.speed())
                .drifting(drift)
                .turning(Point::new(0.0, 0.0, turn))
        })
    }

    /// Tells it about the others that it cannot move through.
    pub fn meet(&mut self, others: impl Iterator<Item = Blocker>) {
        if self.run.feet.is_some() {
            return self.meet_all(others);
        }
        self.crowd.clear();
        if let Some(own) = self.blocker() {
            self.crowd
                .extend(others.filter_map(|other| other.wall_for(&own)));
        }
        if !self.crowd.is_empty() {
            self.run.body.free = 0.0;
        }
    }

    /// Gives it a push on top of its speed when it moves next, which also lifts it off the ground. The last launch of a frame counts, whether that is a push, a jump
    /// or a leap (`LaunchCharacter`, 0x142b413a0, 0x1429fd730 and 0x1429fc800).
    pub fn shove(&mut self, push: Point) {
        self.run.send(self.pace_now() + push);
    }

    /// Returns the speed that it had after its last movement. A push only changes it with the next one, unless the bot does not move as a capsule.
    fn pace_now(&self) -> Point {
        let last = self.settled.filter(|_| self.run.feet.is_none());
        last.unwrap_or_else(|| self.run.speed())
    }

    /// Tells whether it is on the ground.
    pub fn stands(&self) -> bool {
        self.run.climb.stands
    }

    /// Lets a hit of the player change its speed for a time (AB_C_Trainer `Hit` 36539).
    pub fn slow(&mut self, slow: [f64; 2], now: f64) {
        self.acts.slow(slow, now);
        self.hurry();
    }

    /// Lets a shot hit it, and tells whether that kills it. Its events answer at once to each hit that does not (AB_M_BOT 59480, 47969). The first hit wakes it. Its keys have gone on without any effect until
    /// then, so it may be in the middle of a direction (docs/porting-followup.md, C-016).
    pub fn hit(&mut self, damage: f64, now: f64) -> bool {
        self.sleeps = false;
        if !self.role.bot.character.invincible && self.run.lose(damage) {
            return true;
        }
        self.acts.hear(Cue::Hit, now);
        self.answer(now);
        self.burst(Moment::Hit, self.front(), now);
        false
    }

    /// Takes its first directions.
    fn begin(&mut self, now: f64) {
        let Self { run, chances, .. } = self;
        let first = run.pattern.map(|it| it.first).unwrap_or_default();
        let swings = run.pattern.map_or([None; 3], |it| {
            [it.sideways, it.forward, it.steady_upward()]
        });
        let time = self
            .role
            .traveler
            .pattern_end(0.0, run.pattern, &mut chances.patterns);
        let gait = self.manner.gait.as_deref();
        run.until = swap_end(gait, run.beat, now, time);
        swap_again(gait, self.is_again, run, now, &mut chances.patterns);
        run.sides = Own::new(swings[0], first.sideways, &mut chances.sides);
        run.ahead = Own::new(swings[1], first.forward, &mut chances.ahead);
        let draws = run.pattern.map_or([None; 2], |it| it.draws);
        run.sides.begin(draws[0], &mut chances.sides);
        run.ahead.begin(draws[1], &mut chances.ahead);
        run.climb.upward = Own::new(swings[2], first.upward, &mut chances.height);
        if let Some(time) = run.pattern.and_then(|it| it.detour) {
            run.sides.detour(time, &mut chances.sides);
        }
        for own in [&mut run.sides, &mut run.ahead, &mut run.climb.upward] {
            own.rests += now;
            own.until += now;
        }
        if let Some(renewal) = run.pattern.and_then(|it| it.renewal) {
            self.enter(renewal, now);
        }
        self.adapt(now);
        self.prepare(now);
    }

    /// Goes on with the keys of its last life. In its first one, the first key is that for up.
    fn recall(&mut self, keys: Option<Keys>) {
        let upright = self.run.pattern.and_then(Pattern::upright);
        let upward = self.run.climb.upward;
        match keys {
            Some(keys) if upright.is_none() => self.hold(keys),
            Some(keys) => self.hold(Keys { upward, ..keys }),
            None if upward.swing.is_none() => self.run.climb.upward.is_back = true,
            None => {}
        }
    }

    /// Takes its first times, and its first directions if this is its first life or they come back in each.
    fn enter(&mut self, renewal: Renewal, now: f64) {
        let past = self.past.take();
        if let Some(timers) = past.and_then(|past| past.timers) {
            self.manner.turns[0].recall(timers);
        }
        self.recall(past.map(|past| past.keys));
        let Self { run, chances, .. } = self;
        let mut patterns = self.role.traveler.patterns.iter();
        let is_now = |it: &Sourced<Pattern>| run.pattern.is_some_and(|now| ptr::eq(now, &it.value));
        self.turn = patterns.position(is_now).unwrap_or_default();
        let Some(first) = run.pattern.map(|it| it.first) else {
            return;
        };
        let [aside, along] = renewal.returns;
        let [right, back] = past.map_or([true, false], |past| past.is_back);
        [run.sides.is_back, run.ahead.is_back] = [right, back];
        let dice = &mut chances.sides;
        renew(
            &mut run.sides,
            first.sideways,
            aside && past.is_none(),
            true,
            now,
            dice,
        );
        if aside || past.is_none() {
            run.sides
                .face(now, begins_back(&run.sides, first.sideways, true, dice));
        }
        if renewal.at_spawn {
            run.sides.renew(now, dice);
        }
        let begins = along || past.is_none();
        renew(
            &mut run.ahead,
            first.forward,
            begins,
            false,
            now,
            &mut chances.ahead,
        );
        if let Some(past) = past.filter(|_| !renewal.at_spawn) {
            run.until = now + past.until;
            run.ahead.until = now + past.turns;
        }
    }

    /// Returns what it takes to its next life if it dies now and appears again after a time.
    pub fn past(&mut self, now: f64, time: f64) -> Option<Past> {
        self.run.pattern?.renewal?;
        self.choose(now);
        self.finish(now);
        let renewal = self.run.pattern?.renewal?;
        let keys = self.grip();
        let Self {
            run,
            chances,
            manner,
            ..
        } = self;
        let mut last = 0.0;
        let mut past = Past {
            turn: self.turn,
            came: run.came,
            until: run.until - now,
            is_back: [
                run.sides.is_back != (now < run.sides.rests),
                run.ahead.is_back,
            ],
            turns: run.ahead.until - now,
            timers: manner.turns[0].timers().map(|it| it.since(now)),
            keys: keys.since(now),
        };
        if renewal.at_spawn {
            past.until = f64::INFINITY;
        }
        let traveler = &self.role.traveler;
        let mut pattern = run.pattern?;
        let pair = [&mut chances.height, &mut chances.stoops];
        past.keys.restart(pattern, 0.0, pair);
        while past.until.min(past.turns) < time {
            if past.turns <= past.until {
                let time = pattern
                    .forward
                    .map(|swing| time_of(&swing, past.is_back[1]));
                let time = time.map_or(f64::INFINITY, |time| draw(time, &mut chances.ahead));
                past.turns += time.max(PHYSICS.clock.frame);
                continue;
            }
            if let Some(timers) = &mut past.timers {
                manner.turns[0].idle(timers, [last, past.until], &mut chances.sides);
            }
            last = past.until;
            let pair = [&mut chances.height, &mut chances.stoops];
            past.keys.idle(pattern, past.until, pair);
            let dice = &mut chances.patterns;
            let before = past.turn;
            past.turn = self.role.next(before, &mut past.came, dice);
            pattern = &traveler.patterns[past.turn].value;
            if past.turn != before && !self.role.bot.patterns_in_order {
                let pair = [&mut chances.height, &mut chances.stoops];
                past.keys.restart(pattern, past.until, pair);
            }
            *manner = (self.manners)(self.role.bot, Some(pattern));
            let renewal = pattern.renewal?;
            let [mut sides, mut ahead] = past.is_back.map(Own::still);
            (sides.swing, ahead.swing) = (pattern.sideways, pattern.forward);
            let [aside, along] = renewal.returns;
            let since = past.until;
            renew(
                &mut sides,
                pattern.first.sideways,
                aside,
                true,
                since,
                &mut chances.sides,
            );
            renew(
                &mut ahead,
                pattern.first.forward,
                along,
                false,
                since,
                &mut chances.ahead,
            );
            past.is_back = [sides.is_back, ahead.is_back];
            past.turns = ahead.until;
            past.until = traveler
                .pattern_end(past.until, Some(pattern), &mut chances.patterns)
                .max(past.until + PHYSICS.clock.frame);
        }
        let pair = [&mut chances.height, &mut chances.stoops];
        past.keys.idle(pattern, time, pair);
        past.keys = past.keys.since(time);
        past.until -= time;
        past.turns -= time;
        if let Some(timers) = &mut past.timers {
            manner.turns[0].idle(timers, [last, time], &mut chances.sides);
            *timers = timers.since(time);
        }
        Some(past)
    }

    /// Begins the time until its next try to jump with its pattern.
    fn prepare(&mut self, now: f64) {
        let hops = self.manner.hops.as_ref();
        self.hopper.begin(
            hops,
            self.run.spring.count,
            (now, self.run.beat),
            &mut self.chances.height,
        );
    }

    /// Moves like its pattern wants.
    fn adapt(&mut self, now: f64) {
        self.run.rewind(now);
        let manner = (self.manners)(self.role.bot, self.run.pattern);
        let last = mem::replace(&mut self.manner, manner);
        for (own, last) in self.manner.turns.iter_mut().zip(last.turns) {
            own.resume(last);
        }
        let reach = self.manner.turns.iter().map(Rule::reach);
        self.run.reach = reach.fold(0.0, f64::max);
        self.run.center = None;
        self.change_gait(now);
        self.change_legs(now);
        let sweep = self.manner.sweep.filter(|_| self.legs.is_none());
        self.crossing = sweep.map(|sweep| self.crossing(sweep, now));
        let pattern = self.run.pattern;
        let is_fresh = pattern.is_none_or(|pattern| pattern.renewal.is_none());
        if is_fresh && self.tries.is_none() {
            self.stoop = Key::default();
            self.stoop.restart(now);
        }
        self.stoop(now);
    }

    /// Chooses the place to which it walks and begins its looping timers with its pattern, if its game does that. A new pattern does
    /// so before it chooses any direction (`InitLMP` in `AB_M_BOT`).
    fn change_gait(&mut self, now: f64) {
        let Some(gait) = &self.manner.gait else {
            return;
        };
        self.low = gait.squat.parts.unwrap_or(self.low);
        self.take = gait.takes.as_ref().map(|_| self.take.unwrap_or_default());
        self.squat
            .get_or_insert_with(|| Squat::new(gait.squat.time));
        if self.frame > 0 {
            self.choose_goal(now);
        }
        let Some(gait) = &self.manner.gait else {
            return;
        };
        let beat = self.manner.beat;
        let tries = self.tries.get_or_insert_with(|| {
            let mut tries = gait.tries.clone();
            tries.memory().keep_time(beat);
            tries
        });
        if gait.is_still {
            tries.begin_still(&gait.tries, now, &mut self.chances.tries);
        } else {
            tries.begin(&gait.tries, now, &mut self.chances.tries);
        }
        if self.frame > 0 {
            self.measure();
        }
    }

    /// Chooses the place to which it walks, and begins the time until it does so again. It only takes a new direction where its
    /// game lets it do so, and acts that answer to that can turn it around at once (`UpdateNextMovementPosition` in `AB_M_BOT`).
    fn choose_goal(&mut self, now: f64) {
        let Some(markers) = self.manner.gait.as_ref().map(|gait| gait.markers) else {
            return;
        };
        self.goal
            .renew(&markers, [self.run.beat, self.haste()], now);
        self.tell_goal();
        let stands = self.stood;
        if self.blink.is_some() {
            return self.goal.stay(self.run.middle());
        }
        if stands || !markers.keeps_direction {
            let turned = self.goal.turned(self.wishes(now));
            for (cue, _) in [Cue::Aside, Cue::Along]
                .into_iter()
                .zip(turned)
                .filter(|it| it.1)
            {
                self.acts.hear(cue, now);
                self.finish_acts(now, stands);
                self.hurry();
            }
            self.goal.ways = self.wishes(now);
        }
        let [front, right] = self.front();
        let front = front.map(|part| part * self.run.lean.level());
        self.goal.lead(&markers, self.run.middle(), [front, right]);
    }

    /// Lets its path follower lead it for its next movement, and its behavior tree ask for a new way.
    fn follow_goal(&mut self) {
        if let Some(gait) = &self.manner.gait {
            self.goal.follow(
                &gait.markers,
                self.run.middle(),
                self.run.half(),
                !self.run.climb.stands,
            );
        }
    }

    /// Does something of its walk step by step.
    fn do_steps(&mut self, part: Part, now: f64) {
        let steps = self.legs.as_ref().map_or(&[][..], |legs| legs.steps(part));
        for rule in steps {
            if let Some(legs) = &mut self.legs {
                legs.run(*rule, now, &mut self.chances.walk);
            }
            self.cool(now);
        }
        self.tread();
    }

    /// Stops, moves again, goes down or up, or jumps in the air when one of its looping timers wants that, or what waits since one of them.
    fn answer_try(&mut self, tried: Tried, now: f64) {
        if let Some(squat) = self.squat.as_mut().filter(|_| tried.bends) {
            squat.go(self.tries.as_ref().is_some_and(Tries::is_low));
        }
        if tried.stops || tried.moves {
            self.acts.go_at(if tried.moves { 1.0 } else { 0.0 });
            self.hurry();
        }
        let Some(gait) = self.manner.gait.as_ref().filter(|_| tried.jumps) else {
            return;
        };
        let (speed, room) = (gait.jump, gait.room);
        self.acts.hear(Cue::Jump, now);
        self.finish_acts(now, self.stood);
        if self.headroom() >= room {
            self.perform(Done::Push(speed), now);
        }
        if let Some(tries) = &mut self.tries {
            tries.count(now, &mut self.chances.tries);
        }
    }

    /// Loses a part of its speed if it falls too fast, if its game does that.
    fn brake_fall(&mut self) {
        let brake = self.manner.gait.as_ref().and_then(|gait| gait.brake);
        if let Some(brake) = brake {
            let climb = &mut self.run.climb;
            climb.speed = brake.slow(climb.speed, self.run.frame);
        }
    }

    /// Walks by the rules of its game with its pattern from now on, if it does that. A recording begins anew unless the bot has to end what it does (`InitLMP`
    /// 73548 and `InitTDS` 73685 in `AB_M_BOT`).
    fn change_legs(&mut self, now: f64) {
        let next = self.manner.legs.as_deref();
        let is_new = self.legs.is_none();
        if let (Some(legs), Some(next)) = (&mut self.legs, next) {
            legs.change(next);
            self.do_steps(Part::Change, now);
        } else {
            self.legs = next.cloned();
            if let Some(legs) = &mut self.legs {
                legs.memory().keep_time(self.manner.beat);
            }
            self.share_order();
        }
        if self.frame > 0
            && self
                .legs
                .as_ref()
                .is_some_and(|legs| is_new || !legs.finishes())
        {
            self.record();
        }
        if !is_new {
            self.look_around(now);
        }
    }

    /// Takes its first directions as it appears, and looks around for the first time. Only after that does it count as alive, so a floor or a ceiling that is too close already leads to a direction up
    /// or down, but that begins no time and delays nothing (`InitLMP` 73586 to 73614, 1415 and 2736 in `AB_M_BOT`).
    fn look_first(&mut self) {
        self.count_as_alive(false);
        let begins = self.legs.as_mut().is_some_and(Legs::begins);
        if begins {
            self.do_steps(Part::Begin, 0.0);
        }
        self.look_around(0.0);
        if begins {
            self.do_steps(Part::Live, 0.0);
        }
        self.count_as_alive(true);
    }

    /// Tells its flight whether it counts as alive.
    fn count_as_alive(&mut self, lives: bool) {
        if let Some(wings) = &mut self.wings {
            wings.count_as_alive(lives, 0.0, &mut self.chances.flight);
        }
    }

    /// Looks up, down and to all sides at once, because it takes a movement profile (`CheckWallDistance` 76240 in `AB_M_BOT`).
    fn look_around(&mut self, now: f64) {
        let middle = self.middle();
        if self.manner.gait.is_some() {
            self.look_upright(now);
        }
        self.walk(middle, now);
    }

    /// Goes to another place in its recorded movement, if it repeats one.
    fn record(&mut self) {
        let player = self.led_by();
        let takes = self
            .manner
            .gait
            .as_ref()
            .and_then(|gait| gait.takes.as_ref());
        if let (Some(take), Some(takes)) = (&mut self.take, takes) {
            let step = take.draw(takes, player, &mut self.chances.sides);
            self.follow_step(step);
        }
    }

    /// Takes the directions of a step of its recorded movement, if there is one.
    fn follow_step(&mut self, step: Option<Step>) {
        if let (Some(legs), Some(step)) = (&mut self.legs, step) {
            legs.take(step.sideways, step.forward);
            self.tread();
        }
    }

    /// Goes on in a list of its recorded movement, because the time of a step is over. A wall may turn the bot around until the next one.
    fn replay_list(&mut self, list: usize) {
        let player = self.led_by();
        let takes = self
            .manner
            .gait
            .as_ref()
            .and_then(|gait| gait.takes.as_ref());
        if let (Some(take), Some(takes)) = (&mut self.take, takes) {
            let step = take.go_on(list, takes, player, &mut self.chances.sides);
            self.follow_step(step);
        }
    }

    /// Goes at once where the rules of its game want it to.
    fn tread(&mut self) {
        let Some(legs) = &self.legs else { return };
        let [sides, ends] = legs.halves();
        self.run.sides.hold(sides, 0.0);
        self.run.ahead.hold(ends, 0.0);
    }

    /// Looks around at the end of a frame, from where its target was before it looked up and down. The game has found the begin of all six looks before the first one, so a flight that begins by
    /// one of them does not move the others (`CheckWallDistance` 76265 in `AB_M_BOT`).
    fn walk(&mut self, middle: Point, now: f64) {
        let stand = Stand {
            middle,
            front: self.front(),
            lean: self.run.lean,
            player: apart(self.run.middle(), self.player),
            guest: self.guest(),
        };
        let reach = self.marks().reach;
        let Some(legs) = &mut self.legs else { return };
        legs.measure(reach);
        legs.look(stand, self.run.traveler.obstacles);
        let begins = legs.begins();
        if begins {
            self.do_steps(Part::Begin, now);
        }
        self.do_steps(Part::Look, now);
        if begins {
            self.do_steps(Part::Live, now);
        }
    }

    /// Flies for the first time in a frame that ends at a moment, if it already does so.
    fn flap_anew(&mut self, now: f64) {
        self.glide.begin_frame();
        if let Some(wings) = &mut self.wings {
            wings.begin_frame();
        }
        self.flap(now);
    }

    /// Flies for a frame that ends at a moment, if it does so and has not done it in this frame yet (`FlyUp/Down_TL`, 77967, and the time lines of `V1` in
    /// `AB_M_BOT`). It does so before anybody moves, or at the end of the frame in which it begins. Nothing solid holds its target back.
    fn flap(&mut self, now: f64) {
        let (frame, axes) = (self.run.beat * self.haste(), self.axes());
        let feet = self.sole();
        let Some(perch) = &mut self.perch else { return };
        let glider = self.manner.glider.as_ref();
        if let Some(place) = glider.and_then(|glider| self.glide.fly(glider, frame)) {
            perch.raised = place + feet;
        }
        let height = perch.middle(self.run.middle(), axes).z;
        let Some(wings) = &mut self.wings else { return };
        if let Some(flown) = wings.fly(height, self.acts.lift, now, &mut self.chances.flight) {
            perch.lift(flown - height, axes);
            self.turn_upright(now);
            if let Some(wings) = &mut self.wings {
                wings.end_move(now, &mut self.chances.flight);
            }
            self.hurry();
        }
    }

    /// Lets its flight do something. If it begins to fly by that, its target already goes a first step at once, and the bot only keeps what that leaves of its speed. Whatever follows
    /// in the same frame goes on from there (`PlayFromStart` 77934, 77967 and 78569 in `AB_M_BOT`, 0x143073010).
    pub(super) fn fly_by(&mut self, act: impl FnOnce(&mut Wings, &mut Dice)) {
        let (axes, middle) = (self.axes(), self.middle());
        let Some(wings) = &mut self.wings else { return };
        wings.wait_at(middle.z, self.acts.lift);
        act(wings, &mut self.chances.flight);
        if let (Some(way), Some(perch)) = (wings.take_off(), &mut self.perch) {
            perch.lift(way, axes);
            self.hurry();
        }
    }

    /// Looks up and down from its target at the end of a frame, and turns away from a floor or a ceiling (`CheckWallDistance`, 76240 in `AB_M_BOT`).
    fn look_upright(&mut self, now: f64) {
        let (guest, middle, axes, marks) = (self.guest(), self.middle(), self.axes(), self.marks());
        if let Some(wings) = &mut self.wings {
            wings.measure(&marks);
            let obstacles = self.run.traveler.obstacles;
            match axes {
                Some([_, up]) => wings.look_along(obstacles, guest, middle, up),
                None => wings.look(obstacles, guest, middle),
            }
            for rule in wings.looks(middle.z) {
                self.fly_by(|wings, dice| wings.run(*rule, now, dice));
                self.turn_upright(now);
            }
        }
        let up = self.up();
        let [down, high] = marks.ends;
        let guests = [self.guest_way(down, up * -1.0), self.guest_way(high, up)];
        let feet = self.sole();
        if let (Some(glider), Some(perch)) = (&self.manner.glider, &mut self.perch) {
            let body = self.run.middle();
            perch.measure(self.run.traveler, (body, axes), marks.ends);
            let mut room = perch.room(body, axes);
            for (end, way) in room.iter_mut().enumerate() {
                *way = way.min(guests[end]);
                *way = if *way <= glider.shares[end] * marks.sizes[end] {
                    *way
                } else {
                    f64::INFINITY
                };
            }
            let from = perch.raised - feet;
            let speed = self.movement.speed;
            let place = self
                .glide
                .look(glider, room, (from, speed), &mut self.chances.acts);
            perch.raised = place.map_or(perch.raised, |place| place + feet);
        }
    }

    /// Returns how far the body of the player is in a direction from a point that is some way that way from the middle of its target, if that is a wall for
    /// it.
    pub(super) fn guest_way(&self, far: f64, way: Point) -> f64 {
        let start = self.middle() + way * far;
        let guest = self.guest().and_then(|guest| guest.way(start, way));
        guest.unwrap_or(f64::INFINITY)
    }

    /// Lets a frame pass for all its delays, and tells which of them are over. They have the time of the world, however fast the bot is (0x142a4d170). The way of a blink is one of them, and
    /// moves the bot.
    fn count_down(&mut self, others: [bool; OTHERS]) -> [bool; DELAYS] {
        let frame = self.run.beat;
        let bursts = self.bursts.as_mut();
        let (bursts, part) =
            bursts.map_or_else(Default::default, |bursts| bursts.count_down(frame));
        if let Some(part) = part {
            self.travel(part);
        }
        let told = Told {
            legs: self
                .legs
                .as_mut()
                .map_or([false; 12], |legs| legs.count_down(frame)),
            wings: self
                .wings
                .as_mut()
                .map_or([false; 3], |wings| wings.count_down(frame)),
            bursts,
            tries: self
                .tries
                .as_mut()
                .map_or([false; 3], |tries| tries.count_down(frame)),
            take: self
                .take
                .as_mut()
                .map_or([false; 9], |take| take.count_down(frame)),
            jet: self
                .burner
                .as_mut()
                .is_some_and(|burner| burner.count_down(frame)),
            acts: self.acts.count_down(frame),
            hops: self.hopper.count_down(frame),
            others,
        };
        told.all()
    }

    /// Tells which of its delays wait, and since when.
    fn delayed(&self) -> [Since; DELAYS] {
        let told = Told {
            legs: self.legs.as_ref().map_or([None; 12], Legs::delayed),
            wings: self.wings.as_ref().map_or([None; 3], Wings::delayed),
            bursts: self.bursts.as_ref().map_or([None; 4], Bursts::delayed),
            tries: self.tries.as_ref().map_or([None; 3], Tries::delayed),
            take: self.take.as_ref().map_or([None; 9], Take::delayed),
            jet: self.burner.as_ref().and_then(Burner::delayed),
            acts: self.acts.delayed(),
            hops: self.hopper.delayed(),
            others: self.others,
        };
        told.all()
    }

    /// Ends its own step of a frame, and lets a frame pass for its delays, of which those that are over leave their list at once. Then each of them does what it has waited for, in the order of their
    /// places there. That comes before the timers of a frame (0x142d5faf0, 0x142d60a50). Others tell which of theirs wait and which of these are over.
    fn pass_delays(&mut self, others: Others) {
        self.turn_back();
        self.pass_dead_delays(others);
    }

    /// Does the same for its delays alone, also if it is dead and takes no step of its own.
    fn pass_dead_delays(&mut self, (waits, over): Others) {
        self.others = waits;
        self.queue.note(self.delayed());
        let over = self.count_down(over);
        self.ended = self.queue.end(over);
    }

    /// Notes which delays of others wait, without letting any of all delays lose time.
    fn wait_on(&mut self, others: [Since; OTHERS]) {
        self.others = others;
        self.queue.note(self.delayed());
        self.ended = [None; DELAYS];
    }

    /// Falls if an act has just asked for the end of its life, in the middle of what has led to that, and once more with each further one.
    fn fall_by_act(&mut self, now: f64) {
        let most = self.role.bot.character.health;
        let deaths = self.acts.deaths(self.is_mortal(), self.run.health, most);
        if deaths <= self.falls {
            return;
        }
        let (waits, last) = (self.delayed(), self.acts.last());
        self.end_all(last, now);
        let waits = from_fn(|place| {
            waits[place].is_some() && last.is_none_or(|last| DELAYED[place] != Delay::Touch(last))
        });
        self.fallen = self.fallen.or(Some(waits));
        self.falls = deaths;
    }

    /// Ends all of its delays and timers, its blink and its pushes, because it dies, maybe by the act with a number (`Disable Bot` 516 to 1431 in `AB_M_BOT`, 0x140b710a0,
    /// 0x142d5a7e0, 0x143071250).
    fn end_all(&mut self, last: Option<usize>, now: f64) {
        let Chances {
            walk,
            flight,
            tries: dice,
            ..
        } = &mut self.chances;
        self.legs.iter_mut().for_each(|legs| legs.die(now, walk));
        self.wings
            .iter_mut()
            .for_each(|wings| wings.die(now, flight));
        self.tries.iter_mut().for_each(|tries| tries.die(now, dice));
        self.bursts.iter_mut().for_each(Bursts::die);
        self.take
            .iter_mut()
            .for_each(|take| take.halt([true; LISTS]));
        self.squat.iter_mut().for_each(Squat::die);
        self.hopper = Hopper::default();
        self.burner = self.burner.take().map(Burner::cleared);
        self.goal.stop();
        self.stays = true;
        (self.blink, self.run.pending, self.turned) = (None, None, [None; 2]);
        self.acts.fall(last, now);
    }

    /// Tells which of its delays waited as it died, with those of its life and of its last hit. Its weapon knows its own.
    pub(crate) fn waiting(&mut self, [life, hurt]: [Since; 2]) -> [bool; DELAYS] {
        self.others = [None, None, None, life, hurt];
        let (now, then) = (self.delayed().map(|since| since.is_some()), self.fallen);
        from_fn(|place| {
            if matches!(DELAYED[place], Delay::Other(_)) {
                now[place]
            } else {
                then.map_or(now[place], |then| then[place])
            }
        })
    }

    /// Forgets some of its delays, as if they had never begun, because those of its last life were still in the list (0x142a14d55).
    pub(crate) fn lose_delays(&mut self, which: [bool; DELAYS]) {
        let told = Told::apart(which);
        if let Some(legs) = &mut self.legs {
            legs.halt(told.legs);
        }
        if let Some(wings) = &mut self.wings {
            wings.halt(told.wings);
        }
        if let Some(bursts) = &mut self.bursts {
            bursts.halt(told.bursts);
        }
        if let Some(tries) = &mut self.tries {
            tries.halt(told.tries);
        }
        if let Some(take) = &mut self.take {
            take.halt(told.take);
        }
        if let Some(burner) = self.burner.as_mut().filter(|_| told.jet) {
            burner.halt();
        }
        self.hopper.halt(told.hops);
        self.acts.halt(told.acts);
    }

    /// Notes which delays of others wait now, and returns the next one of all that are over in this frame.
    pub(crate) fn next_delay(&mut self, others: [Since; OTHERS]) -> Option<Delay> {
        self.others = others;
        self.queue.note(self.delayed());
        self.ended.iter_mut().find_map(Option::take)
    }

    /// Does everything for which it has waited with its own delays that are over.
    fn end_delays(&mut self, now: f64) {
        while let Some(delay) = self.next_delay([None; OTHERS]) {
            self.go_on_after(delay, now);
        }
    }

    /// Does what it has waited for with a delay of its own.
    pub(crate) fn go_on_after(&mut self, delay: Delay, now: f64) {
        match delay {
            Delay::Other(_) | Delay::Touch(_) => {}
            Delay::Hop(_) => self.prepare(now),
            Delay::Spawn(number) => {
                self.acts.begin(number, now);
                self.finish_acts(now, self.stood);
            }
            Delay::Wing(number) => {
                self.fly_by(|wings, dice| wings.go_on(number, now, dice));
                self.turn_upright(now);
                self.hurry();
            }
            Delay::Burst(number) => self.burst(Moment::Delay(number), self.front(), now),
            Delay::Take(list) => self.replay_list(list),
            Delay::Leg(number) => {
                if let Some(legs) = &mut self.legs {
                    legs.go_on(number, now, &mut self.chances.walk);
                }
                self.cool(now);
                self.tread();
            }
            Delay::Try(number) => {
                let tried = self
                    .tries
                    .as_mut()
                    .map(|tries| tries.go_on(number, now, &mut self.chances.tries));
                self.answer_try(tried.unwrap_or_default(), now);
            }
            Delay::Act(number) => {
                self.acts.go_on(number);
                self.hurry();
            }
            Delay::Jet => {
                if let (Height::Lifted(jet), Some(burner)) = (self.manner.height, &mut self.burner)
                {
                    burner.follow(&jet, now, &mut self.chances.height);
                }
            }
        }
    }

    /// Returns when each of its timers ends, in the order in which a new bot sets them.
    pub(crate) fn ends(&self) -> [f64; TIMERS] {
        let never = f64::INFINITY;
        if self.role.path.is_some() || self.role.bot.approach.is_some() {
            return [never; TIMERS];
        }
        let acts = self.acts.ends();
        let legs = self.legs.as_ref().map_or([never; 4], Legs::ends);
        let tries = self.tries.as_ref().map_or([never; 4], Tries::ends);
        let bursts = self.bursts.as_ref().map_or([never; 2], Bursts::ends);
        let [start, stop] = self.burner.as_ref().map_or([never; 2], Burner::ends);
        TIMED.map(|timer| match timer {
            Timer::Act(number) => acts[number],
            Timer::Start => start,
            Timer::Stop => stop,
            Timer::Goal => self.manner.gait.as_ref().map_or(never, |_| self.goal.due()),
            Timer::Leg(number) => legs[number],
            Timer::Try(number) => tries[number],
            Timer::Hop => self
                .manner
                .hops
                .as_ref()
                .map_or(never, |_| self.hopper.due()),
            Timer::Wing => self.wings.as_ref().map_or(never, Wings::end),
            Timer::Burst(number) => bursts[number],
            Timer::Profile => self
                .manner
                .gait
                .as_ref()
                .filter(|_| !self.stays)
                .map_or(never, |_| self.run.until),
        })
    }

    /// Lets its timers come that are over at a moment, if it is alone. In a run, they are in the heap of all timers (`core/simulation/src/stage/alarms.rs`).
    fn run_timers(&mut self, now: f64) {
        let mut has_come = [false; TIMERS];
        let first = |ends: [f64; TIMERS], has_come: &[bool; TIMERS]| {
            let due = ends
                .into_iter()
                .enumerate()
                .filter(|(number, end)| *end < before(now) && !has_come[*number]);
            due.min_by(|(_, one), (_, other)| one.total_cmp(other))
                .map(|(number, _)| number)
        };
        while let Some(number) = first(self.ends(), &has_come) {
            self.ring(number, now);
            has_come[number] = !TIMED[number].repeats();
        }
    }

    /// Lets the timer with a number come at the end of a frame (0x143078ec0), and tells whether that goes on by itself.
    pub(crate) fn ring(&mut self, number: usize, now: f64) -> bool {
        let timer = TIMED[number];
        self.run_timer(timer, self.front(), now);
        if matches!(timer, Timer::Leg(_)) && self.frame > 0 {
            self.listen(now, self.stood);
        }
        timer.repeats()
    }

    /// Does what one of its timers wants.
    fn run_timer(&mut self, timer: Timer, front: [[f64; 2]; 2], now: f64) {
        match timer {
            Timer::Act(number) => self.ring_act(number, now),
            Timer::Start | Timer::Stop => self.end_blaze(timer == Timer::Start, now),
            Timer::Goal if self.goal.is_over() => self.choose_goal(now),
            Timer::Goal => {}
            Timer::Leg(number) => {
                if let Some(legs) = &mut self.legs {
                    legs.end_timer(number, now, &mut self.chances.walk);
                }
                self.cool(now);
                if let Some(legs) = &mut self.legs {
                    legs.end_time(number);
                }
                self.tread();
            }
            Timer::Try(number) => {
                let tried = self
                    .tries
                    .as_mut()
                    .map(|tries| tries.end_timer(number, now, &mut self.chances.tries));
                self.answer_try(tried.unwrap_or_default(), now);
            }
            Timer::Hop => self.hop(now),
            Timer::Wing => {
                self.fly_by(|wings, dice| wings.end_timer(now, dice));
                self.turn_upright(now);
                self.wings.iter_mut().for_each(Wings::end_time);
                self.hurry();
            }
            Timer::Burst(number) => self.burst(Moment::Timer(number), front, now),
            Timer::Profile => {
                self.choose(now);
                self.stays = false;
            }
        }
    }

    /// Returns what it does with its keys.
    fn grip(&self) -> Keys {
        let climb = &self.run.climb;
        Keys {
            jump: climb.key,
            crouch: self.stoop,
            upward: climb.upward,
        }
    }

    /// Does something else with its keys.
    fn hold(&mut self, keys: Keys) {
        self.stoop = keys.crouch;
        self.run.climb.key = keys.jump;
        self.run.climb.upward = keys.upward;
    }

    /// Goes on with its keys in another pattern. It only lets them go if its patterns come by chance.
    fn regrip(&mut self, now: f64) {
        let Some(pattern) = self.run.pattern else {
            return;
        };
        let mut keys = self.grip();
        if !self.role.bot.patterns_in_order {
            let pair = [&mut self.chances.height, &mut self.chances.stoops];
            keys.restart(pattern, now, pair);
        } else if pattern.upright().is_none() {
            keys.upward.change(pattern.steady_upward(), None);
        }
        self.hold(keys);
    }

    /// Returns its way through its distance from now on, in the direction in which it moves.
    fn crossing(&mut self, (sweep, swing): (Sweep, Swing), now: f64) -> Crossing {
        let dice = Dice(self.chances.ahead.fine().to_bits());
        let mut crossing = Crossing::new(sweep, swing, dice);
        crossing.returns = self.crossing.as_ref().and_then(|before| before.returns);
        crossing.go(now, side_of(&self.run.ahead));
        crossing
    }

    /// Lets it move from one end of its distance to the other, if it does that. A wall may have turned it around.
    fn cross(&mut self, now: f64) {
        let away = self.away();
        let Some(crossing) = &mut self.crossing else {
            return;
        };
        let own = &mut self.run.ahead;
        if self.run.tape.is_some() {
            crossing.lead(now, away, own);
            return;
        }
        if own.rests <= now && own.until < f64::INFINITY {
            crossing.go(now, side_of(own));
        }
        let way = distances::Rule::way(crossing, self.frame, now, away);
        own.is_back = match way {
            Way::Level => own.is_back,
            _ => way == Way::Back,
        };
        own.rests = if way == Way::Level {
            f64::INFINITY
        } else {
            now
        };
        own.until = f64::INFINITY;
    }

    /// Returns how far the middle of its body is from that of the player.
    pub fn away(&self) -> f64 {
        (self.player - self.run.middle()).length()
    }

    /// Returns how high the middle of its body is above that of the player, and whether it stands.
    pub fn stand(&self) -> Rise {
        Rise {
            above: (self.run.middle().z - self.player.z) as f32,
            stands: self.run.climb.stands,
        }
    }

    /// Returns how far the middle of its target is from the middle of the player's body.
    pub fn target_away(&self) -> f64 {
        (self.player - self.middle()).length()
    }

    /// Gets a body with the size that the last life left to it, before it does anything (`LoadBotModel` 5477 and 5498 in `AB_M_BOT`).
    fn dress(&mut self, build: Option<[f64; 2]>, scale: f64) {
        self.build();
        if let Some(build) = build {
            self.build = build;
            self.square();
        }
        self.put_on(scale);
    }

    /// Takes the first one of its own changes of its size. Those by its health begin at its own size (`InitializeBot` 72674 and `Reset Bot Variables` 707 in
    /// `AB_M_BOT`). A time line that begins them sends an update at once, when the frames of the bot last 0.05 s (5800, 58112, 0x143073010). It takes its first step in the frame in which the bot
    /// appears: before the bot itself if that has read its settings anew, whose frames still last 0.05 s until then (5489), and else after it (5509).
    fn take_size(&mut self) {
        self.scale = 1.0;
        if let Some(growth) = &self.manner.growth {
            let first = self.sizes.begin(growth);
            self.wear(first);
        }
        let first = SIMULATION.zones_glide.first;
        self.shrink(first);
        self.shrink(if self.is_again {
            self.run.beat * self.haste()
        } else {
            first
        });
        self.measure();
        self.fit(0.0);
    }

    /// Takes the size of its body without any change, which chance can decide.
    fn build(&mut self) {
        if let Some(gait) = &self.manner.gait {
            self.build = gait.build.draw(&mut self.chances.build);
            self.heads = gait.build.heads(&mut self.chances.build);
        }
        self.square();
    }

    /// Decides how wide it is from its left to its right side.
    fn square(&mut self) {
        let gait = self.manner.gait.as_ref();
        self.aside = gait.map_or(1.0, |gait| {
            gait.build.aside(self.build[0], &mut self.chances.build)
        });
    }

    /// Returns half of the height of its body with its size now, as a part of its usual one.
    fn tall(&self) -> f64 {
        let round = self
            .manner
            .gait
            .as_ref()
            .map_or(0.0, |gait| gait.build.round);
        self.trunk[1] + round * self.ends
    }

    /// Returns from where on its body it looks around, with its size now. Its head is the highest part, if it has one.
    fn marks(&self) -> Marks {
        let hitbox = self.hitbox();
        let [radius, half] = self.block();
        let (wide, low) = (radius * self.trunk[0], half * self.tall());
        let size = if hitbox.shape == Shape::Cylinder {
            wide
        } else {
            low
        };
        let (top, highest) = hitbox.head.map_or((low, size), |head| {
            let size = 2.0 * head.radius * self.heads[0] * self.scale;
            (
                low + (head.offset - head.radius) * self.raised() + size,
                size,
            )
        });
        Marks {
            reach: [wide * self.aside, wide],
            ends: [low, top],
            sizes: [size, highest],
        }
    }

    /// Takes a multiple of its own size in all its parts, also while it crouches (`Update Bot Size By Multiplier` in `AB_M_BOT`).
    fn wear(&mut self, scale: f64) {
        if self
            .manner
            .gait
            .as_ref()
            .is_some_and(|gait| gait.build.is_restless)
        {
            self.build();
        }
        self.heads[0] = self.heads[1];
        self.put_on(scale);
        self.settle_down();
        self.run.is_sized = true;
    }

    /// Returns how much lower the place is that the game keeps of its target (`RelativeLocation`) than what [`Perch::raised`] says. That of a model is where its feet are, and these are at the
    /// lower end of the capsule that moves it if the model is not raised (`Update Bot Size By Multiplier` 3839 to 4089 in `AB_M_BOT`). That of all others is their middle.
    fn sole(&self) -> f64 {
        let gait = self.manner.gait.as_ref();
        let capsule = gait.and_then(|gait| gait.build.capsule);
        capsule.map_or(0.0, |[_, half]| half * self.tall())
    }

    /// Puts its target back to where it was at first, because a model gets its place anew with each change of its size. A way of `V1` puts it somewhere else later in the frame
    /// (`Update Bot Size By Multiplier` 3839 to 4089 and 74886 to 74968 in `AB_M_BOT`).
    fn settle_down(&mut self) {
        let gait = self.manner.gait.as_ref();
        let is_model = gait.is_some_and(|gait| gait.build.capsule.is_some());
        if let Some(perch) = self.perch.as_mut().filter(|_| is_model) {
            perch.settle();
        }
    }

    /// Takes a multiple of the size that it has drawn last. One below 0 mirrors its shape, which is as large then as with the same one above 0 (0x142eb4d50).
    fn put_on(&mut self, scale: f64) {
        self.scale = scale;
        self.trunk = self.build.map(|part| part * scale.abs());
        self.ends = self.trunk[0];
    }

    /// Notes the middle part of its body when it first tries to crouch in a life, which is what it goes down from (`CrouchATimer` in
    /// `AB_M_BOT`).
    fn measure(&mut self) {
        let crouches = self.tries.as_ref().is_some_and(Tries::crouches);
        if let Some(squat) = self.squat.as_mut().filter(|_| crouches) {
            squat.measure(self.trunk);
        }
    }

    /// Tells it which share of the time of the run is left. A new bot takes the size for that at once.
    pub fn hurry_up(&mut self, left: f64) {
        self.left = left;
        if self.is_hollow {
            return;
        }
        let shrinking = self.manner.gait.as_ref().and_then(|gait| gait.shrinking);
        if let Some(shrinking) = shrinking.filter(|it| self.frame == 0 && it.leader == Leader::Time)
        {
            self.wear(shrinking.goal(left));
            if let Some(squat) = &mut self.squat {
                squat.renew(self.trunk);
            }
            self.fit(0.0);
        }
    }

    /// Returns how fast its time goes.
    fn haste(&self) -> f64 {
        self.manner.gait.as_ref().map_or(1.0, |gait| gait.haste)
    }

    /// Lets its size follow its health or the time for a frame, if it does that. A whole health below 0 is a share of 1 of itself, and one of 0 is none (`Divide_FloatFloat`, 58265 in
    /// `AB_M_BOT`).
    fn shrink(&mut self, frame: f64) {
        if self.is_hollow {
            return;
        }
        let whole = self.role.bot.character.health;
        let shrinking = self.manner.gait.as_ref().and_then(|gait| gait.shrinking);
        let Some(shrinking) = shrinking else {
            return;
        };
        let left = match shrinking.leader {
            Leader::Time => self.left,
            Leader::Health if whole != 0.0 => f64::from(self.run.health as f32 / whole as f32),
            Leader::Health => 0.0,
        };
        self.wear(shrinking.size(self.scale, left, frame));
    }

    /// Lets the time lines of its size run for a frame.
    fn grow(&mut self, frame: f64) {
        self.shrink(frame);
        let Some(growth) = self.manner.growth else {
            return;
        };
        let mut sizes = mem::take(&mut self.sizes);
        let asked = sizes.step(&growth, frame, |scale| self.wear(scale));
        self.sizes = sizes;
        if let Some((ask, power)) = asked {
            self.acts.ask(ask, power);
        }
    }

    /// Lets the time line of its crouch run for a frame if it has not done so yet. Whoever changes its speed or the middle part of its
    /// body last counts, so this undoes what else has changed them on its way (`CrouchTL__UpdateFunc` 102305 in `AB_M_BOT`).
    fn squat(&mut self, frame: f64) {
        let (Some(squat), Some(gait)) = (&mut self.squat, &self.manner.gait) else {
            return;
        };
        let Some(share) = squat.step(frame) else {
            return;
        };
        let [height, speed] = gait
            .squat
            .counting(self.low)
            .map(|part| 1.0 + (part - 1.0) * share);
        self.acts.go_at(speed);
        if let Some([wide, long]) = squat.from.filter(|_| gait.build.bends) {
            self.trunk = [wide, long * height];
            self.run.is_sized = true;
        }
    }

    /// Lets the time line of its crouch run if its looping timers have just begun it, and ends its frame.
    fn end_squat(&mut self, frame: f64) {
        self.squat(frame);
        if let Some(squat) = &mut self.squat {
            squat.rest();
        }
    }

    /// Takes the size that it has after a time, also with the body that moves. That keeps its middle in games with looping timers, and has no size at all if that is below 0
    /// (`SetCapsuleSize` 0x142b6a0f0).
    fn fit(&mut self, now: f64) {
        let [wide, tall] = [self.trunk[0], self.tall()];
        self.size = [
            wide * f64::midpoint(1.0, self.aside),
            tall * self.stance.height(now),
        ];
        if self.manner.gait.is_some() {
            let ([_, own], [radius, half]) = (self.block(), self.walker());
            self.run.fit(2.0 * own * (1.0 - self.size[1]));
            let is_mirrored = self.scale < 0.0;
            if let Some(feet) = &mut self.run.feet {
                let size = [radius * wide, half * self.size[1]];
                let size = size.map(|side| if is_mirrored { -side } else { side });
                let way = feet.fit(size, (half - own) * self.size[1]);
                if way != Point::default() {
                    self.run.shift(self.run.middle() + way);
                }
            }
        }
    }

    /// Presses its crouch key or lets it go if it is time for that.
    fn stoop(&mut self, now: f64) {
        let pattern = self.run.pattern;
        let crouching = pattern.and_then(|pattern| pattern.crouching);
        let [_, how] = pattern.map_or([None; 2], Pattern::keys);
        let in_air = crouching.filter(|_| !self.run.climb.stands);
        let in_air = in_air.and_then(|it| it.held_in_air);
        let how = how.map(|(interval, held)| (interval, in_air.unwrap_or(held)));
        if let Some(tries) = &self.tries {
            self.stoop.is_down = tries.is_low();
        } else if let Some(how) = how {
            let dice = &mut self.chances.stoops;
            let was_down = self.stoop.is_down;
            self.stoop.step(Place::Second, how, now, dice);
            if self.stoop.is_down != was_down {
                self.acts.recover();
            }
        }
        self.press_lifts(now);
        self.run.climb.stoops = self.stoop.is_down;
    }

    /// Goes down or up for a frame, after its jump key and the ground have decided whether it crouches.
    fn bow(&mut self, now: f64) {
        let crouching = self.run.pattern.and_then(|pattern| pattern.crouching);
        let low = crouching.map(|crouching| crouching.low());
        let low = low.filter(|_| self.tries.is_none());
        self.stance.step(low, self.run.climb.is_low, now);
        if self.role.bot.character.movement.crouch.shrinks_body {
            self.run.shrink(self.stance.height(now));
        }
        self.hurry();
    }

    /// Takes the speed and the acceleration that it has now, which depend on whether it crouches and on what it did by itself. If its flight takes a part of
    /// its speed, it loses at once what it has too much (`Update Movement Speed` in `AB_M_BOT`).
    fn hurry(&mut self) {
        let own = &self.role.bot.character.movement;
        let usual = own.speed + self.stance.own_speed();
        let whole = usual * self.acts.speed(self.stance.speed());
        let wings = self.wings.as_ref();
        let speed = wings.map_or(whole, |wings| wings.level(whole));
        let speed = speed.max(0.0);
        let is_new = speed != mem::replace(&mut self.movement.speed, speed);
        if is_new && wings.is_some_and(Wings::normalizes) {
            self.run.limit(speed);
        }
        self.movement.acceleration = own.acceleration * self.stance.acceleration();
    }

    /// Lets a flying bot use its keys for up and down (docs/porting-followup.md, C-100). The one for down is that for crouching.
    fn press_lifts(&mut self, now: f64) {
        let pattern = self.run.pattern;
        let lifts = pattern.map_or([None; 2], |pattern| pattern.lifts);
        let climb = &mut self.run.climb;
        climb.lifts = None;
        if pattern.is_some_and(Pattern::flies_in_turns) {
            climb.upward.pass(now, &mut self.chances.height);
            self.stoop.is_down = climb.upward.way(now) < 0.0;
            return;
        }
        if let Some(up) = lifts[0] {
            let how = (up.interval, up.held);
            climb
                .key
                .step(Place::First, how, now, &mut self.chances.height);
        }
        let [up, down] = lifts.map(|key| key.is_some());
        let both_lead_up = self.role.bot.character.movement.crouch.both_lead_up;
        let is_up = up && climb.key.is_down;
        let held = [
            is_up,
            down && self.stoop.is_down && !(is_up && both_lead_up),
        ];
        climb.lifts = (up || down).then_some(held);
    }

    /// Lives for a frame of the simulation, and tells whether it is dead then.
    pub fn step(&mut self, now: f64) -> bool {
        let beat = self.run.beat;
        let count = (PHYSICS.clock.frame / beat).round() as usize;
        (0..count).any(|part| self.live(now + part as f64 * beat))
    }

    /// Returns the length of a frame of its game in seconds.
    pub fn beat(&self) -> f64 {
        self.run.beat
    }

    /// Returns what the rules for its walk, its flight, its looping timers and its leaps and blinks remember. All of their timers have the same clock.
    fn memories(&mut self) -> impl Iterator<Item = &mut Memory> {
        let legs = self.legs.as_mut().map(Legs::memory);
        let wings = self.wings.as_mut().map(Wings::memory);
        let tries = self.tries.as_mut().map(Tries::memory);
        let bursts = self.bursts.as_mut().map(Bursts::memory);
        [legs, wings, tries, bursts].into_iter().flatten()
    }

    /// Notices that a frame begins that ends at a moment, from which on all timers count that begin in it (0x143079612).
    pub(crate) fn begin_frame(&mut self, end: f64) {
        self.memories().for_each(|memory| memory.begin_frame(end));
    }

    /// Notices that the timers of the frame begin to run (0x143078f43 to 0x143078f58).
    pub(crate) fn move_clock(&mut self) {
        self.memories().for_each(Memory::move_clock);
        self.leave_list();
    }

    /// Forgets the list of its delays if none waits, as the world does before the timers of a frame run (0x142d57a77 to 0x142d57a86).
    fn leave_list(&mut self) {
        if self.queue.is_left() && self.delayed().iter().all(Option::is_none) {
            self.queue = Queue::default();
        }
    }

    /// Lives for a frame of its game, and tells whether it is dead then.
    fn live(&mut self, now: f64) -> bool {
        self.begin_frame(now + self.run.beat);
        self.change_ahead(now);
        let is_dead = self.live_until_moved(&[], now);
        self.touch(now);
        self.live_on(now, Others::default());
        let end = now + self.run.beat;
        self.end_delays(end);
        self.end_delayed();
        self.move_clock();
        self.run_timers(end);
        self.end_frame(end);
        is_dead
    }

    /// Lives for a frame of its game until the end of its movement, and tells whether it is dead then. Things that carry it stop at the bodies of some
    /// others.
    pub(crate) fn live_until_moved(&mut self, others: &[Capsule], now: f64) -> bool {
        if let Some(is_dead) = self.go_along(now) {
            return is_dead;
        }
        self.run.wake(&self.movement);
        let middle = self.run.middle();
        if let Some(feet) = &mut self.run.feet {
            feet.begin_frame(middle);
        } else if let Some(speed) = self.run.pending.take() {
            self.run.throw(speed);
        }
        self.run.look();
        let axes = self.axes();
        if let Some(perch) = &mut self.perch {
            let Run {
                traveler, reach, ..
            } = self.run;
            perch.look(traveler, (self.run.middle(), axes), reach);
        }
        let is_mortal = self.role.bot.character.health > 0.0;
        let is_dead = self.run.suffer(now, &mut self.fate) && is_mortal;
        self.feel(now);
        if self.manner.gait.is_none() {
            self.choose(now);
        }
        self.replay(now);
        self.turn_over(now);
        self.stoop(now);
        self.cross(now);
        self.turn(now);
        self.listen(now, self.run.climb.stands);
        if self.run.feet.is_some() {
            self.march(others, now);
        } else {
            self.carrier = self.run.ride(others);
            self.go_ticks(now);
        }
        self.run.rest();
        self.settled = Some(self.run.speed());
        is_dead
    }

    /// Moves for a frame if it follows a path or comes to the player, and tells whether it is dead then.
    fn go_along(&mut self, now: f64) -> Option<bool> {
        let from = self.run.middle();
        let is_dead = if let Some(path) = self.role.path {
            self.follow(path, now);
            false
        } else {
            self.approach(self.role.bot.approach.as_ref()?, now)
        };
        self.run.ways.clear();
        self.run.note(from);
        Some(is_dead)
    }

    /// Lives on in a frame of its game after its movement, and after what the things have done that it touched on that, until the timers of the frame.
    pub(crate) fn live_on(&mut self, now: f64, others: Others) {
        self.has_acted = self.role.path.is_none() && self.role.bot.approach.is_none();
        if self.has_acted {
            self.act(now, others);
        } else {
            self.pass_delays(others);
        }
    }

    /// Moves in its own frames that are over in one of its game.
    fn go_ticks(&mut self, now: f64) {
        for _ in 0..self.run.begin_ticks() {
            let from = self.run.middle();
            self.run.begin_tick();
            self.climb(now);
            self.bow(now);
            self.answer(now);
            self.go(now);
            self.run.note(from);
        }
        self.run.end_ticks();
    }

    /// Does what it does in its own step of a frame, after its movement: it looks around, and its delays end. The game moves the body before that,
    /// so all this only changes how the body moves in the next frame. Others tell which of their delays wait and are over.
    fn act(&mut self, now: f64, others: Others) {
        let end = now + self.run.beat;
        if !self.decides() {
            self.tick(now);
            return self.pass_delays(others);
        }
        let frame = self.run.beat * self.haste();
        if self.run.feet.is_none() {
            self.stood = self.run.climb.stands;
            self.grow(frame);
        }
        self.goal.begin_frame(self.run.beat);
        self.squat(frame);
        if !self.is_ahead() {
            self.flap_anew(end);
        }
        let middle = self.middle();
        self.look_upright(end);
        self.walk(middle, end);
        self.tick(now);
        self.pass_delays(others);
    }

    /// Lets its path follower and its behavior tree go on after its delays.
    pub(crate) fn end_delayed(&mut self) {
        if self.has_acted && self.decides() {
            self.follow_goal();
            self.look_out();
            self.goal.end_frame();
        }
    }

    /// Tells whether it decides anything by the rules of its game.
    fn decides(&self) -> bool {
        let has_rules = self.manner.gait.is_some()
            || self.wings.is_some()
            || self.legs.is_some()
            || self.bursts.is_some()
            || self.tries.is_some()
            || self.manner.growth.is_some();
        has_rules || !self.acts.is_empty() || self.acts.is_slowed() || self.manner.hops.is_some()
    }

    /// Does what it still does in a frame after all timers, until the end of that at a moment. What they have switched on runs in the same frame.
    pub(crate) fn end_frame(&mut self, now: f64) {
        if !mem::take(&mut self.has_acted) {
            return;
        }
        if self.decides() {
            self.flap(now);
            self.end_squat(self.run.beat * self.haste());
            self.finish_acts(now, self.stood);
            if self.legs.is_some() && self.frame > 0 {
                self.listen(now, self.stood);
            }
            self.warm();
            self.is_adrift = self.blink.is_some();
        }
        self.fit(now);
        self.frame += 1;
    }

    /// Jumps if it is time for that.
    fn hop(&mut self, now: f64) {
        let Some(hops) = self
            .manner
            .hops
            .as_ref()
            .filter(|_| self.hopper.is_due(now))
        else {
            return;
        };
        let above = self.headroom();
        let dice = &mut self.chances.height;
        let (hops, count) = (*hops, self.run.spring.count);
        if self.hopper.wants(
            &hops,
            (count, self.stood),
            above,
            (now, self.run.beat),
            dice,
        ) {
            self.run.press(hops.speed);
            self.acts.hear(Cue::Jump, now);
            self.finish_acts(now, self.stood);
            self.hopper.jump();
        }
    }

    /// Jumps, leaps or blinks if its game lets it do that at a moment, or ends a blink.
    fn burst(&mut self, moment: Moment, front: [[f64; 2]; 2], now: f64) {
        let [aside, along, _] = self.leads(now);
        let [ahead, right] = self.goal.ways;
        let ways = if self.manner.gait.is_some() {
            [right, ahead]
        } else {
            [-aside, along]
        };
        let sense = Sense {
            ways: ways.map(|way| if way == 0.0 { 0.0 } else { way.signum() }),
            close: self.legs.as_ref().map_or([false; 4], Legs::close),
        };
        let Some(bursts) = &mut self.bursts else {
            return;
        };
        let speed = bursts.jump;
        let burst = bursts.step(moment, sense, now, &mut self.chances.bursts);
        if burst.arrives {
            self.blink = None;
            self.acts.hear(Cue::Dash, now);
            self.finish_acts(now, self.stood);
        }
        if let (Some(ways), Some(legs)) = (burst.steer, &mut self.legs) {
            legs.aim(ways);
            self.do_steps(Part::Steer, now);
            self.choose_goal(now);
        }
        if let Some(aim) = burst.aim {
            self.aim(aim, front, now);
        }
        if burst.jumps {
            self.run.press(speed);
        }
        if let Some(leap) = burst.leap {
            self.leap(leap, front, now);
        }
    }

    /// Begins a blink, which ends before anything that its body meets, or without any way a bit along the first axis of the map (84466 to 84646 in `AB_M_BOT`, 0x1431961c0).
    fn aim(&mut self, aim: Aim, [front, right]: [[f64; 2]; 2], now: f64) {
        let (start, close) = (self.run.middle(), self.surfaces());
        let Some(bursts) = &mut self.bursts else {
            return;
        };
        let [aside, along] = aim.level;
        let way = self.run.lean.ahead(front) * along + Point::new(right[0], right[1], 0.0) * aside;
        let mut way = aim.turned(way);
        let obstacles = self.run.traveler.obstacles;
        let dice = &mut self.chances.bursts;
        way.z = bursts.turn(way.z, close, dice);
        let usual = || capsule(&self.role.bot.character, start);
        let body = self
            .run
            .feet
            .as_ref()
            .map_or_else(usual, |feet| feet.capsule(start).stood_up());
        let far = way.length();
        let ways = self.targets.iter().map(|target| target.stops(&body, way));
        let nearest = ways.flatten().fold(f64::INFINITY, f64::min);
        let part = obstacles.free_part(&body, way);
        let part = if nearest < far {
            part.min(nearest / far)
        } else {
            part
        };
        let reach = bursts.blink(part, far, now, dice);
        let ahead = if far > 0.0 {
            way.unit()
        } else {
            Point::new(-1.0, 0.0, 0.0)
        };
        self.blink = Some([start, start + ahead * reach]);
    }

    /// Tells whether it has found a floor and a ceiling too close when it last looked for them (`TooCloseToGround?` 54370 and `TooCloseToTop?` 53240 in `AB_M_BOT`).
    fn surfaces(&self) -> [bool; 2] {
        let wings = self.wings.as_ref().map(Wings::close);
        wings.unwrap_or_else(|| self.glide.close())
    }

    /// Moves its body to a part of the way of its blink, whatever else moved it meanwhile. It stays on its feet as long as the
    /// floor is not further below it than a step.
    fn travel(&mut self, part: f64) {
        let Some([start, end]) = self.blink else {
            return;
        };
        let [x, y, z] = lerp(start, end, part);
        let run = &mut self.run;
        run.body.place = [x, y];
        run.climb.height = z - run.base;
        run.stay();
    }

    /// Gets the speed of a leap instead of its own: to the right, ahead and up. A push by one of its acts at the same moment takes
    /// the place of the leap. A leap waits for a delay (`AB_M_BOT` 62624), and these end before all timers of a frame (0x142d604c9).
    fn leap(&mut self, [aside, along, up]: [f64; 3], [front, right]: [[f64; 2]; 2], now: f64) {
        let along = along * self.run.lean.level();
        let level = moved(front.map(|part| part * along), right, aside);
        if self.run.feet.is_some() {
            self.run.send(Point::new(level[0], level[1], up));
            self.acts.hear(Cue::Leap, now);
            return self.finish_acts(now, self.stood);
        }
        self.thrown = Some((level, up));
        self.acts.hear(Cue::Leap, now);
        self.finish_acts(now, self.stood);
        if let Some((level, up)) = self.thrown.take() {
            self.perform(Done::Push(up), now);
            self.run.body.speed = level;
            self.land_again();
        }
    }

    /// Returns how much room there is above it. Aimbeast looks for that anew each time that it asks, from the top of the head or of the target instead of
    /// the body, and along that (`Check Ceiling Clearance` 94 to 466 in `AB_M_BOT`).
    fn headroom(&self) -> f64 {
        if self.manner.gait.is_none() {
            return self.run.above();
        }
        self.room_along(self.marks().ends[1], self.up())
    }

    /// Returns how far it is in a direction to the next wall or to the player, from a point that is some way that way from the middle of its target. What this
    /// point is already in does not count.
    fn room_along(&self, far: f64, way: Point) -> f64 {
        let start = self.middle() + way * far;
        let wall = self.run.traveler.obstacles.way(start, way);
        wall.unwrap_or(SIMULATION.zones.endless)
            .min(self.guest_way(far, way))
    }

    /// Takes the next thing that its events let it do until a moment at which it stands or not. Only then it looks how much room there is above it.
    pub(super) fn next_act(&mut self, now: f64, stands: bool) -> Option<Done> {
        if !self.acts.is_called(now) {
            return None;
        }
        self.acts.next(now, stands, self.headroom())
    }

    /// Does what the timer of one of its acts wants, and then what that has led to.
    fn ring_act(&mut self, number: usize, now: f64) {
        if let Some(done) = self.acts.ring(number, now, self.stood, self.headroom()) {
            self.fall_by_act(now);
            self.perform(done, now);
        }
        self.finish_acts(now, self.stood);
    }

    /// Does what it is time for at a moment at which it stands or not. It only notices then that it lands again, so each of its
    /// acts answers each time that it lands.
    fn finish_acts(&mut self, now: f64, stands: bool) {
        while let Some(done) = self.next_act(now, stands) {
            self.fall_by_act(now);
            self.perform(done, now);
        }
        self.land_again();
    }

    /// Notices that it lands a frame of the game after it was pushed down on the floor.
    fn land_again(&mut self) {
        if let Some(lands) = self.lands.take() {
            self.land(lands);
        }
    }

    /// Does at once what something in this frame let it do.
    fn answer(&mut self, now: f64) {
        if !self.acts.is_empty() {
            self.finish_acts(now, self.run.climb.stands);
            self.hurry();
        }
    }

    /// Notices that it is about to move in other directions than before, and does what it does then. So if that takes it back
    /// to its old direction, there is no change. A bot that keeps its direction in the air only takes new ones on the ground. It
    /// may stand at that moment, also if it has just begun to jump.
    fn listen(&mut self, now: f64, stands: bool) {
        let keeps = self.movement.keeps_direction && !stands;
        if keeps || self.acts.is_empty() {
            return;
        }
        let cues = [Cue::Aside, Cue::Along, Cue::Upright];
        for ((cue, way), last) in cues.into_iter().zip(self.leads(now)).zip(self.ways) {
            let is_told = cue != Cue::Upright && self.manner.gait.is_some();
            if way != last && self.frame > 0 && !is_told {
                self.acts.hear(cue, now);
            }
        }
        let later = mem::take(&mut self.turned);
        self.finish_acts(now, stands);
        self.hurry();
        self.turn_over(now);
        self.turned = later;
        self.ways = self.leads(now);
    }

    /// Returns where its movements lead: to the sides, ahead and up. The rules of a flight tell by themselves when it turns.
    fn leads(&self, now: f64) -> [f64; 3] {
        if self.sleeps {
            return [0.0; 3];
        }
        let run = &self.run;
        let [aside, along, up] =
            [&run.sides, &run.ahead, &run.climb.upward].map(|own| own.way(now));
        [aside, along, if self.wings.is_some() { 0.0 } else { up }]
    }

    /// Does something that one of its acts wants.
    fn perform(&mut self, done: Done, now: f64) {
        if matches!(done, Done::Push(_)) {
            (self.thrown, self.lands, self.run.pending) = (None, None, None);
        }
        let walks = self.run.climb.stands;
        let climb = &mut self.run.climb;
        match done {
            Done::Push(speed) if self.run.feet.is_some() => {
                let Point { x, y, .. } = self.run.speed();
                self.run.send(Point::new(x, y, speed));
            }
            Done::Push(speed) if speed > 0.0 || !walks => {
                climb.speed = speed;
                climb.stands = false;
            }
            Done::Push(_) => self.lands = Some(now + self.run.beat),
            Done::Glide(way) => {
                if let Some(wings) = &mut self.wings {
                    if wings.send(way, now, &mut self.chances.flight) {
                        self.turn_by_act(now);
                    } else {
                        self.cool(now);
                    }
                } else if let Some(glider) = &self.manner.glider {
                    let from = self.perch.as_ref().map_or(0.0, |perch| perch.raised);
                    let speed = self.movement.speed;
                    let feet = self.sole();
                    if let Some(place) = self.glide.begin(glider, way, from - feet, speed) {
                        self.perch
                            .iter_mut()
                            .for_each(|perch| perch.raised = place + feet);
                    }
                }
            }
            Done::Turn(axis) => {
                if let Some(legs) = &mut self.legs {
                    legs.switch(axis, now, &mut self.chances.walk);
                    self.cool_and_tread(now);
                } else {
                    self.turned[axis as usize] = Some(now);
                }
            }
            _ => {}
        }
    }

    /// Takes the opposite directions that its acts wanted since the last frame, as all other directions begin with a frame.
    fn turn_over(&mut self, now: f64) {
        for axis in [Axis::Aside, Axis::Along] {
            if let Some(time) = self.turned[axis as usize].take() {
                self.reverse(axis, time.min(now));
            }
        }
    }

    /// Takes the opposite direction at a moment if it moves. A recorded movement only changes until its next step, and any other
    /// one does nothing if it has just turned away from the same direction.
    fn reverse(&mut self, axis: Axis, now: f64) {
        let Run {
            sides, ahead, tape, ..
        } = &mut self.run;
        let (own, dice) = match axis {
            Axis::Aside => (sides, &mut self.chances.sides),
            Axis::Along => (ahead, &mut self.chances.ahead),
        };
        if own.way(now) == 0.0 {
            return;
        }
        let locked = &mut self.locked[axis as usize][usize::from(own.is_back)];
        if tape.is_some() {
            own.is_back = !own.is_back;
        } else if now >= *locked {
            *locked = now + SIMULATION.zones_acts.turn_pause;
            own.go(now, !own.is_back, false, dice);
        }
    }

    /// Follows a closed way.
    fn follow(&mut self, path: &Path, now: f64) {
        let ends = path.points.iter().skip(1).chain(path.points.first());
        let mut legs = path.points.iter().zip(ends);
        let round: f64 = legs.clone().map(|(from, to)| (*to - *from).length()).sum();
        let mut left = (now * path.speed) % round.max(f64::EPSILON);
        let leg = legs.find(|(from, to)| {
            let way = (**to - **from).length();
            let is_here = left <= way;
            left -= if is_here { 0.0 } else { way };
            is_here
        });
        if let Some((from, to)) = leg {
            self.put(*from + (*to - *from).unit() * left);
        }
    }

    /// Flies at the player until it dies.
    fn approach(&mut self, approach: &Approach, now: f64) -> bool {
        let mut left = now;
        let leg = approach.legs.iter().find(|leg| {
            left -= leg.time;
            left < 0.0
        });
        if let Some(leg) = leg {
            let middle = self.middle();
            let way = self.player - middle;
            self.put(middle + way.unit() * (leg.speed * self.run.beat));
        }
        leg.is_none()
    }

    /// Puts it somewhere.
    fn put(&mut self, place: Point) {
        self.run.body.place = [place.x, place.y];
        self.run.base = place.z;
        self.run.climb.height = 0.0;
    }

    /// Turns around for each time that was over before a moment.
    fn finish(&mut self, moment: f64) {
        if self.legs.is_some() {
            return;
        }
        let Self { run, chances, .. } = self;
        let [at_sides, at_ends] = &mut self.manner.turns;
        let before = moment - PHYSICS.heights.soon;
        end_time(&mut run.sides, at_sides, before, &mut chances.sides);
        end_time(&mut run.ahead, at_ends, before, &mut chances.ahead);
    }

    /// Takes another pattern when it is time for that. In Aimbeast, only a timer does that, which counts from the end of a frame (AB_M_BOT 97116, 0x143079612).
    fn choose(&mut self, now: f64) {
        let is_walking = self.manner.gait.is_some();
        let soon = if is_walking {
            PHYSICS.heights.soon
        } else {
            0.0
        };
        if now + soon < self.run.until {
            return;
        }
        let since = if is_walking {
            now
        } else {
            self.run.until.max(now - self.run.beat)
        };
        self.finish(since);
        let Self { run, chances, .. } = self;
        let traveler = &self.role.traveler;
        let last = self.turn;
        let gait = self.manner.gait.as_ref();
        self.turn = match gait.map(|gait| &gait.profiles) {
            Some(profiles) => profiles.next(last, &mut self.found, &mut chances.patterns),
            None => self.role.next(last, &mut run.came, &mut chances.patterns),
        };
        run.pattern = traveler.patterns.get(self.turn).map(|it| &it.value);
        let pattern = run.pattern;
        let time = traveler.pattern_end(0.0, pattern, &mut chances.patterns);
        let gait = self.manner.gait.as_deref();
        run.until = swap_end(gait, run.beat, since, time);
        swap_again(gait, self.is_again, run, since, &mut chances.patterns);
        let draws = pattern.map_or([None; 2], |it| it.draws);
        run.sides
            .change(pattern.and_then(|it| it.sideways), draws[0]);
        run.ahead
            .change(pattern.and_then(|it| it.forward), draws[1]);
        if let Some(renewal) = pattern.and_then(|it| it.renewal) {
            let [aside, along] = renewal.returns;
            let first = pattern.map(|it| it.first).unwrap_or_default();
            renew(
                &mut run.sides,
                first.sideways,
                aside,
                true,
                since,
                &mut chances.sides,
            );
            renew(
                &mut run.ahead,
                first.forward,
                along,
                false,
                since,
                &mut chances.ahead,
            );
            if let Some(pattern) = pattern {
                renew_upright(&mut run.climb.upward, pattern, since, &mut chances.sides);
            }
            if self.turn == last {
                return;
            }
            self.regrip(since);
        } else if pattern.is_some_and(|it| it.turns) && self.legs.is_none() {
            let both = [
                (&mut run.sides, &mut chances.sides),
                (&mut run.ahead, &mut chances.ahead),
            ];
            for ((own, dice), draws) in both.into_iter().zip(draws) {
                if draws.is_some() {
                    own.next(now, dice);
                } else {
                    let is_back = dice.roll() < 0.5;
                    own.go(now, is_back, false, dice);
                }
            }
        }
        self.adapt(now);
        self.prepare(since);
    }

    /// Takes the directions of its recorded movement, if it repeats some of another game, or the first ones of a recording of Aimbeast. It only knows now which
    /// keys the player holds.
    fn replay(&mut self, now: f64) {
        if self.frame == 0 {
            self.record();
        }
        let run = &mut self.run;
        if let Some(tape) = run.tape.as_mut().filter(|_| self.take.is_none()) {
            let both = [&mut run.sides, &mut run.ahead];
            tape.steer(now, both, &mut self.chances.sides);
        }
    }

    /// Returns its directions ahead and to the right. A bot of Aimbeast has only turned before its last movement (its controller turns
    /// it at the begin of a frame, and AB_M_BOT `ReceiveTick` comes after the movement).
    fn front(&self) -> [[f64; 2]; 2] {
        self.faced.unwrap_or_else(|| self.facing())
    }

    /// Returns its directions ahead and to the right if it turned now. If the player is gone, its controller has no goal and leaves it as it is
    /// (0x14337df40), which is at first as it appeared.
    fn facing(&self) -> [[f64; 2]; 2] {
        if let Some(gait) = &self.manner.gait {
            return self.gazing(&gait.markers);
        }
        if self.is_alone {
            return self.faced.unwrap_or_else(|| facing(self.run.area.rotation));
        }
        let player = [self.player.x, self.player.y];
        let place = self.run.body.place;
        self.run.view.unwrap_or_else(|| directions(player, place))
    }

    /// Lets its rule hear about the wall that it touches, or the floor or ceiling that stops a bot on a slope.
    fn feel(&mut self, now: f64) {
        let front = self.front();
        let Run {
            sides,
            ahead,
            body,
            climb,
            pattern,
            heights,
            ..
        } = &self.run;
        let is_stopped =
            pattern.is_some_and(|it| it.slope.is_some()) && climb.is_stopped(*heights, now);
        let before = now - self.run.beat;
        let away = leads_away(body, [sides, ahead], front, before);
        let away = if is_stopped { Some(-1.0) } else { away };
        self.manner.turns[0].feel(away, now - body.ago, &mut self.chances.sides);
    }

    /// Turns around by its own times and at walls.
    fn turn(&mut self, now: f64) {
        if self.legs.is_some() {
            return;
        }
        let front = self.front();
        let radius = self.hitbox().radius;
        let Run {
            sides,
            ahead,
            body,
            climb,
            near,
            pattern,
            ..
        } = &mut self.run;
        let chances = &mut self.chances;
        let [at_sides, at_ends] = &mut self.manner.turns;
        let slope = pattern.and_then(|it| it.slope);
        let is_upright = slope.is_some() && sides.swing.is_none() && ahead.swing.is_none();
        end_time(sides, at_sides, now, &mut chances.sides);
        end_time(ahead, at_ends, now, &mut chances.ahead);
        let speed = body.speed[0]
            .hypotenuse(body.speed[1])
            .hypotenuse(climb.speed);
        let seen = self.perch.as_ref().map_or(&*near, |perch| &perch.near);
        let seen = seen.all();
        let view = |own: &Own, right| View {
            now,
            rests: own.rests,
            side: Side::of(own),
            speed,
            pace: self.stance.speed(),
            body,
            right,
            radius,
            near: seen,
        };
        if sides.swing.is_some() {
            obey(sides, at_sides, &view(sides, front[1]), &mut chances.sides);
        }
        if ahead.swing.is_some() {
            let back = front[0].map(|part| -part);
            obey(ahead, at_ends, &view(ahead, back), &mut chances.ahead);
        }
        if is_upright {
            end_time(&mut climb.upward, at_sides, now, &mut chances.sides);
            let seen = view(&climb.upward, front[1]);
            obey(&mut climb.upward, at_sides, &seen, &mut chances.sides);
        } else if let Some(half) = slope {
            let level = if sides.swing.is_some() { sides } else { ahead };
            climb.upward.join(level, half);
        }
    }

    /// Moves up or down, and notices that it jumps, lands or touches the ceiling.
    fn climb(&mut self, now: f64) {
        let Climb {
            jumped,
            stands,
            height,
            speed,
            ..
        } = self.run.climb;
        self.rise(now);
        let climb = &self.run.climb;
        let ceiling = self.run.heights[1];
        if climb.height >= ceiling && (height < ceiling || speed > 0.0) {
            self.acts.hear(Cue::Touch, now);
        }
        if climb.jumped > jumped {
            self.acts.hear(Cue::Jump, now);
        }
        if climb.stands && !stands && self.frame > 0 {
            self.land(now);
        }
    }

    /// Notices at a moment that it has landed, from when on it waits for its next jump.
    fn land(&mut self, now: f64) {
        self.hopper.land(self.manner.hops.as_ref());
        self.acts.hear(Cue::Land, now);
    }

    /// Moves up or down. A dash that only sets its place keeps its height, but its speed goes on changing
    /// (docs/porting-followup.md, C-031).
    fn rise(&mut self, now: f64) {
        self.boost(now);
        if !self.role.pushers.is_empty() && self.frame.is_multiple_of(SIMULATION.zones_actor.push) {
            let radius = self.hitbox().radius;
            let place = self.middle();
            self.push = self.role.pushers.push(place, radius, R::IS_PUSHED);
        }
        match self.rush {
            Some(Rush {
                up: Some(up),
                kept: Some(_),
                ..
            }) => {
                self.run.climb.speed = up;
                self.run.climb.stands &= up <= 0.0;
                self.run.drift();
            }
            Some(Rush { up: Some(_), .. }) => {
                let height = self.run.climb.height;
                self.fall(now);
                self.run.climb.height = height;
            }
            _ => self.fall(now),
        }
    }

    /// Moves up or down by its own speed and its gravity.
    fn fall(&mut self, now: f64) {
        if self.soars() {
            let stood = self.run.climb.stands;
            self.run.climb.bow(&self.movement, stood);
            if self.rush.is_some() {
                self.run.drift();
            }
            return;
        }
        match (self.manner.height, self.movement.flight) {
            (Height::Kept, flight) if flight.is_some() || self.is_pushed() => {
                return self.run.drift();
            }
            _ => {}
        }
        let keys = self.run.pattern.and_then(|it| it.jumps);
        let mut jumps = keys.filter(|_| self.manner.hops.is_none());
        if self.sleeps {
            self.doze(jumps.take(), now);
        }
        let run = &mut self.run;
        let lift = (!self.role.pushers.is_empty()).then_some(self.push.z);
        let fall = run.climb.speed - self.movement.gravity * run.frame;
        run.climb.step(
            &self.movement,
            jumps,
            lift,
            run.heights,
            now,
            &mut self.chances.height,
        );
        run.slip(fall);
    }

    /// Tells whether it flies with one speed for all directions together.
    fn soars(&self) -> bool {
        self.movement
            .flight
            .is_some_and(|flight| flight.whole.is_some())
    }

    /// Returns the directions ahead, to the right and up of its view, which leads from its eyes to those of the player. Without a player, it is level
    /// (0x14337e1e4 to 0x14337e221).
    fn sight(&self) -> [[f64; 3]; 3] {
        let alone = self.is_alone.then(|| self.front());
        if let Some([ahead, _]) = self.run.view.or(alone) {
            return sight([ahead[0], ahead[1], 0.0]);
        }
        let eyes = self.role.player_eyes - self.role.bot.character.eye_height;
        let way = self.player - self.run.middle();
        sight([way.x, way.y, way.z + eyes])
    }

    /// Tells whether nothing but its own acts moves it up or down.
    fn is_pushed(&self) -> bool {
        self.movement.gravity == 0.0 && !self.acts.is_empty()
    }

    /// Goes on with the times of its jump key without pressing it, because it waits for the first hit.
    fn doze(&mut self, jumps: Option<Jumps>, now: f64) {
        let key = &mut self.run.climb.key;
        if let Some(jumps) = jumps {
            let how = (jumps.interval, jumps.held);
            key.step(Place::First, how, now, &mut self.chances.height);
        }
        key.is_down = false;
        self.run.climb.lifts = Some([false; 2]);
    }

    /// Pushes itself up when it is time for that.
    fn boost(&mut self, now: f64) {
        let Some(boost) = self.role.bot.boost.as_ref().map(|boost| boost.value) else {
            return;
        };
        let front = self.front();
        let along = boost
            .along
            .map(|it| (self.heading(it.heading, front, now), it.speed));
        let run = &mut self.run;
        if !run.climb.stands {
            self.boosts.until = f64::INFINITY;
        } else if self.boosts.until == f64::INFINITY {
            self.boosts.until = now + draw(boost.delay, &mut self.chances.moves);
        }
        let is_ready = boost.in_air || (run.climb.stands && now >= self.boosts.until);
        if now < self.boosts.next || !(is_ready || boost.beat.is_some()) {
            return;
        }
        let is_lucky = boost
            .beat
            .is_none_or(|chance| self.chances.moves.roll() < chance);
        self.boosts.next = now + draw(boost.pause, &mut self.chances.moves).max(run.beat);
        if is_ready && is_lucky {
            let own = if run.climb.stands {
                0.0
            } else {
                run.climb.speed
            };
            run.climb.speed = boost.speed_after(own);
            run.climb.stands = false;
            if let Some((way, speed)) = along {
                run.body.speed = moved(run.body.speed, way, speed);
            }
        }
    }

    /// Returns the direction of a dash or a push.
    fn heading(&self, heading: Heading, [front, right]: [[f64; 2]; 2], now: f64) -> [f64; 2] {
        let opposite = |way: [f64; 2]| way.map(|part| -part);
        match heading {
            Heading::Moving => {
                let [ahead, aside] = self.keys(now);
                let way = moved(front.map(|part| part * ahead), right, aside);
                let length = way[0].hypotenuse(way[1]);
                if length > 0.0 {
                    way.map(|part| part / length)
                } else {
                    front
                }
            }
            Heading::Ahead => front,
            Heading::Back => opposite(front),
            Heading::Left => opposite(right),
            Heading::Right => right,
        }
    }

    /// Returns how far it is from the player, and the distance that it keeps, if it keeps any now.
    fn kept(&self) -> Option<(f64, Range)> {
        Some((self.away(), self.run.pattern?.distance?))
    }

    /// Returns where its keys lead: ahead and to the right.
    fn keys(&self, now: f64) -> [f64; 2] {
        if now < self.stops.until || self.is_adrift || self.sleeps {
            return [0.0; 2];
        }
        self.wishes(now)
    }

    /// Returns where it wants to go by its pattern and its distance: ahead and to the right.
    fn wishes(&self, now: f64) -> [f64; 2] {
        let run = &self.run;
        let keeps = self.crossing.is_none() && self.legs.is_none();
        let ahead = match self.kept().filter(|_| keeps) {
            Some((far, kept)) if far < kept.min => -1.0,
            Some((far, kept)) if far > kept.max => 1.0,
            _ => run.ahead.way(now),
        };
        [ahead, -run.sides.way(now)]
    }

    /// Returns its keys with the directions ahead and to the right in which they lead. One that walks to a place goes straight there,
    /// and has no keys where that is (`MoveToWithTime` of the game).
    fn steer(&self, now: f64) -> ([f64; 2], [[f64; 2]; 2]) {
        let front = self.facing();
        if self.manner.gait.is_none() {
            return (self.keys(now), front);
        }
        let rests = now < self.stops.until || self.sleeps;
        let way = self.goal.input().filter(|_| !rests);
        way.map_or(([0.0; 2], front), |[x, y]| ([1.0, 0.0], [[x, y], [-y, x]]))
    }

    /// Moves level.
    fn go(&mut self, now: f64) {
        self.stop(now);
        self.dash(now);
        let (keys, front) = self.steer(now);
        let turns = self.legs.is_some() || self.is_alone;
        self.faced = turns
            .then(|| self.facing())
            .map(|front| self.facing_along(front));
        let view = self.soars().then(|| self.sight());
        let radius = self.hitbox().radius;
        let run = &mut self.run;
        let walls = Walls {
            near: run.near.all(),
            others: &self.crowd,
            radius,
            reach: run.reach,
        };
        let body = &mut run.body;
        let slides = self.movement.keeps_direction;
        if self.rush.is_some() || (slides && !run.climb.stands) {
            body.slide(walls);
            return;
        }
        body.push([self.push.x, self.push.y]);
        if let Some(view) = view {
            let climb = &mut run.climb;
            climb.speed += self.push.z * run.frame;
            let up = climb.lead(now, &mut self.chances.height);
            let keys = ([keys[0], keys[1], up], view);
            body.soar(&self.movement, climb, keys, (walls, run.heights));
        } else {
            body.go(&self.movement, keys, front, &run.climb, walls);
        }
        if body.touches[0].is_some() {
            self.acts.hear(Cue::Touch, now);
        }
        brake(&self.movement, body, &mut run.climb);
    }

    /// Stops moving by itself for a while when it is time for that.
    fn stop(&mut self, now: f64) {
        let freeze = self.role.bot.freeze.as_ref().map(|freeze| freeze.value);
        if let Some(freeze) = freeze.filter(|_| now >= self.stops.next) {
            let dice = &mut self.chances.moves;
            self.stops.until = now + draw(freeze.time, dice);
            self.stops.next = now + draw(freeze.pause, dice).max(self.run.beat);
        }
    }

    /// Begins and ends its dashes.
    fn dash(&mut self, now: f64) {
        if let Some(rush) = self.rush.filter(|rush| now >= rush.until) {
            self.end(rush);
            self.acts.hear(Cue::Dash, now);
        }
        let dash = self.role.bot.dash.as_ref().map(|dash| dash.value);
        let dash = dash.filter(|_| self.bursts.is_none());
        if let Some(dash) = dash.filter(|_| now >= self.dashes.next) {
            self.dashes.next = now + draw(dash.pause, &mut self.chances.moves).max(dash.time);
            let way = self.heading(dash.heading, self.front(), now);
            let speed = way.map(|part| part * dash.way / dash.time);
            self.rush = Some(Rush {
                until: now + dash.time,
                speed,
                up: dash.up,
                kept: dash.kept,
                before: self.run.body.speed,
            });
        }
        if let Some(rush) = self.rush {
            self.run.body.speed = rush.speed;
        }
    }

    /// Ends a dash. A part of the speed that it has by then may be left.
    fn end(&mut self, rush: Rush) {
        self.rush = None;
        let run = &mut self.run;
        let Some(kept) = rush.kept else {
            run.body.speed = rush.before;
            return;
        };
        run.body.speed = run.body.speed.map(|part| part * kept);
        run.climb.speed *= kept;
    }
}

/// Begins the time after which a bot takes its only pattern anew, if it is the same one again and its game does that.
fn swap_again(gait: Option<&Gait>, is_again: bool, run: &mut Run, now: f64, dice: &mut Dice) {
    let again = gait
        .and_then(|gait| gait.profiles.again)
        .filter(|_| is_again);
    let time = again
        .map(|range| draw(range, dice))
        .filter(|time| *time > 0.0);
    run.until = time.map_or(run.until, |time| swap_end(gait, run.beat, now, time));
}

/// Returns when a bot takes its next pattern that takes one now for some time. In the game that has gaits, this is a timer (AB_M_BOT 97116).
fn swap_end(gait: Option<&Gait>, beat: f64, now: f64, time: f64) -> f64 {
    now + gait.map_or(time, |_| lasting(time, beat))
}

/// Returns the place after a part of the way from one place to another, in numbers of 32 bits. The whole way leads to its very end (`MoveComponentTo`, 0x142a1ccd1 to 0x142a1cd2e in the program of Aimbeast).
fn lerp(start: Point, end: Point, part: f64) -> [f64; 3] {
    let ([start, end], part) = ([start, end].map(Point::axes), part as f32);
    from_fn(|axis| {
        let [start, end] = [start[axis] as f32, end[axis] as f32];
        f64::from(if part < 1.0 {
            (end - start) * part + start
        } else {
            end
        })
    })
}

/// Returns where a movement ahead and back leads.
fn side_of(own: &Own) -> Way {
    if own.is_back { Way::Back } else { Way::Ahead }
}

#[cfg(test)]
pub(crate) mod tests;
