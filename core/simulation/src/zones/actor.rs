//! Lets a bot live in its room frame by frame, so that somebody can watch it or play against it.
//!
//! This is the run of a bot among the zones of a map with everything else that it does: it turns around at
//! walls by the rule of its game, others push it, and it dashes, stops and pushes itself up.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::acts::{Act, Acts, Axis, Cue, Done};
use super::bursts::{Aim, Bursts, Moment, Sense};
use super::crowd::Blocker;
use super::glide::{self, Glide, Glider};
use super::growth::Growth;
use super::hops::{Hopper, Hops};
use super::keys::Keys;
use super::legs::{Legs, Stand};
use super::perch::Perch;
use super::role::Role;
use super::stance::Stance;
use super::wings::Wings;
use super::{Fate, Run, begins_back, capsule, renew, renew_upright};
use crate::SIMULATION;
use contracts::scenario::Sourced;
use contracts::scenario::map::{Area, Path};
use contracts::scenario::profiles::{
    Approach, Bot, Heading, Jumps, Movement, Pattern, Range, Renewal, Swing,
};
use contracts::scene::Press;
use geometry::space::Point;
use physics::PHYSICS;
use physics::distances::crossing::{Crossing, Sweep};
use physics::distances::{self, Way, draw};
use physics::drag::brake;

use physics::heights::dice::Dice;
use physics::jet::{Burner, Jet};
use physics::keys::{Key, Place};
use physics::obstacles::Line;
use physics::walking::{Climb, Own, Walls, directions, moved, time_of};
use physics::walls::{Rule, Side, Timers, View, end_time, leads_away, obey};
use std::mem;
use std::ptr;
use std::sync::Arc;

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
}

impl Chances {
    /// Returns those of the bot with a number.
    fn new(seed: u64) -> Self {
        let mut all = Dice(seed.wrapping_mul(PHYSICS.distances.spread));
        let mut next = || Dice(all.roll().to_bits());
        Self {
            sides: next(),
            ahead: next(),
            height: next(),
            patterns: next(),
            moves: next(),
            stoops: next(),
            acts: next(),
            flight: next(),
            walk: next(),
            bursts: next(),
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

/// A bot during one of its lives.
pub struct Actor<'a, R> {
    /// Which bot it is.
    role: &'a Role<'a>,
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
    /// Whether it has not found the player yet, so that it keeps no distance.
    is_lost: bool,
    /// Where the middle of the bot of its team is to which it keeps its distance meanwhile, if there is one.
    mate: Option<Point>,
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
    /// What it takes from its last life, if it had one and does that.
    past: Option<Past>,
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
        Self::inside(role, seed, manners, can_wait, past, None)
    }

    /// Begins the life with a number like [`Actor::new`], in an area that it keeps or else draws.
    pub(crate) fn inside(
        role: &'a Role<'a>,
        seed: u64,
        manners: Manners<'a, R>,
        can_wait: bool,
        past: Option<Past>,
        area: Option<&'a Area>,
    ) -> Self {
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
        let manner = manners(bot, run.pattern);
        let acts = Acts::new(&manner.acts, &mut chances.acts);
        let mut wings = manner.wings.as_deref().cloned();
        if let Some(wings) = &mut wings {
            wings.begin(0.0, &mut chances.flight);
        }
        let mut actor = Self {
            role,
            manner,
            movement: bot.character.movement.clone(),
            run,
            manners,
            chances,
            player: role.traveler.map.player_spawns[0].position,
            is_lost: can_wait && role.bot.finds_late,
            mate: None,
            sleeps,
            fate: Fate::default(),
            turn: past.map_or(0, |past| past.turn),
            frame: 0,
            push: Point::default(),
            wings,
            legs: None,
            bursts: None,
            blink: None,
            is_adrift: false,
            thrown: None,
            lands: None,
            boosts,
            dashes,
            stops,
            rush: None,
            stoop: Key::default(),
            stance: Stance::default(),
            size: [1.0; 2],
            burner: None,
            crossing: None,
            acts,
            glide: Glide::default(),
            hopper: Hopper::default(),
            perch: None,
            ways: [0.0; 3],
            turned: [None; 2],
            locked: [[0.0; 2]; 2],
            crowd: Vec::new(),
            past,
        };
        actor.begin(0.0);
        actor.run.settle();
        actor.lower();
        actor.walk(actor.middle(), 0.0, 0.0);
        actor.bursts = actor.manner.bursts.as_deref().cloned();
        actor.burst(Moment::Spawn, actor.front(), 0.0);
        actor.resize(0.0);
        actor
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

    /// Returns the area in which it appeared.
    pub(crate) fn area(&self) -> &'a Area {
        self.run.area
    }

    /// Returns where the middle of its target is, which is that of its body for most bots.
    pub fn middle(&self) -> Point {
        let body = self.run.middle();
        match &self.perch {
            Some(perch) => perch.middle(body),
            None => body,
        }
    }

    /// Returns where the middle of its body is with its size now, and that size: how wide and how high it is, as
    /// multiples of what it is at first. The feet of a bot that crouches on the ground stay where they are.
    pub fn seen(&self) -> (Point, [f64; 2]) {
        let [wide, tall] = self.size;
        let half = self.role.bot.character.hitbox.height / 2.0;
        let stands = self.run.climb.stands;
        let drop = if stands { half * (wide - tall) } else { 0.0 };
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

    /// Returns the health that it has left.
    pub fn health(&self) -> f64 {
        self.run.health
    }

    /// Tells it where the middle of the player is.
    pub fn face(&mut self, player: Point) {
        self.player = player;
    }

    /// Tells whether it has not found the player yet.
    pub fn is_lost(&self) -> bool {
        self.is_lost
    }

    /// Tells it where the bot of its team is to which it keeps its distance while it has not found the player.
    pub fn keep_to(&mut self, mate: Option<Point>) {
        self.mate = mate;
    }

    /// Tells whether a hit lets it find the player, which it does not if it dies by that.
    fn finds(&self) -> bool {
        let pattern = self.run.pattern;
        pattern.is_none_or(|it| it.distance.is_some() || it.mate_distance.is_none())
    }

    /// Returns its body if others cannot move through it.
    pub fn blocker(&self) -> Option<Blocker> {
        let bot = self.role.bot;
        let body = || Blocker::new(&bot.character.hitbox, self.run.middle());
        bot.blocks.then(body)
    }

    /// Tells it about the others that it cannot move through.
    pub fn meet(&mut self, others: impl Iterator<Item = Blocker>) {
        self.crowd.clear();
        if let Some(own) = self.blocker() {
            self.crowd
                .extend(others.filter_map(|other| other.wall_for(&own)));
        }
        if !self.crowd.is_empty() {
            self.run.body.free = 0.0;
        }
    }

    /// Lets a shot hit it, and tells whether that kills it. The first hit wakes it. Its keys have gone on without any effect until
    /// then, so it may be in the middle of a direction (docs/porting-followup.md, C-016).
    pub fn hit(&mut self, damage: f64, now: f64) -> bool {
        self.is_lost &= !self.finds();
        self.acts.hear(Cue::Hit, now);
        self.sleeps = false;
        self.burst(Moment::Hit, self.front(), now);
        if self.role.bot.character.invincible {
            return false;
        }
        self.run.health -= damage;
        self.run.health <= 0.0
    }

    /// Takes its first directions.
    fn begin(&mut self, now: f64) {
        let Self { run, chances, .. } = self;
        let first = run.pattern.map(|it| it.first).unwrap_or_default();
        let swings = run.pattern.map_or([None; 3], |it| {
            [it.sideways, it.forward, it.steady_upward()]
        });
        run.until = self
            .role
            .traveler
            .pattern_end(now, run.pattern, &mut chances.patterns);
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
        self.hopper.begin(hops, now, &mut self.chances.height);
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
        if matches!(self.manner.height, Height::Lifted(_)) {
            self.movement.jetpack = None;
            self.movement.air_jumps = None;
        }
        self.change_legs(now);
        let sweep = self.manner.sweep.filter(|_| self.legs.is_none());
        self.crossing = sweep.map(|sweep| self.crossing(sweep, now));
        if self
            .run
            .pattern
            .is_none_or(|pattern| pattern.renewal.is_none())
        {
            self.stoop = Key::default();
            self.stoop.restart(now);
        }
        self.stoop(now);
    }

    /// Walks by the rules of its game with its pattern from now on, if it does that.
    fn change_legs(&mut self, now: f64) {
        let next = self.manner.legs.as_deref();
        if let (Some(legs), Some(next)) = (&mut self.legs, next) {
            legs.change(next, now, &mut self.chances.walk);
            self.tread();
        } else {
            self.legs = next.cloned();
        }
    }

    /// Goes at once where the rules of its game want it to.
    fn tread(&mut self) {
        let Some(legs) = &self.legs else { return };
        let [sides, ends] = legs.halves();
        self.run.sides.hold(sides, 0.0);
        self.run.ahead.hold(ends, 0.0);
    }

    /// Looks around at the end of a frame of the game, some time after a frame of the simulation began. Its body is already where
    /// it is at the end of that, but the game moves it in each of its own frames, so this goes back by its speed. The walls are
    /// looked for from where its target is at the end.
    fn walk(&mut self, middle: Point, now: f64, since: f64) {
        let left = PHYSICS.clock.frame - since;
        let moved = self.run.body.speed.map(|part| -part * left);
        let place = self.run.middle() + Point::new(moved[0], moved[1], 0.0);
        let stand = Stand {
            middle,
            moved,
            front: self.front(),
            player: (self.player - place).length(),
        };
        let Some(legs) = &mut self.legs else { return };
        let obstacles = self.run.traveler.obstacles;
        legs.step(stand, obstacles, now, &mut self.chances.walk);
        self.tread();
    }

    /// Turns away from the walls that it saw, and takes the directions that it is time for.
    fn turn_away(&mut self, now: f64) {
        if let Some(legs) = &mut self.legs {
            legs.turn(now, &mut self.chances.walk);
            self.tread();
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
        let dice = Dice(self.chances.ahead.roll().to_bits());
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

    /// Returns how far the middle of its target is from the middle of the player's body.
    pub fn target_away(&self) -> f64 {
        (self.player - self.middle()).length()
    }

    /// Takes the size that it has after a time.
    fn resize(&mut self, now: f64) {
        let wide = self.manner.growth.map_or(1.0, |growth| growth.size(now));
        self.size = [wide, wide * self.stance.height(now)];
    }

    /// Crouches or stands up if it is time for that, and changes its speed and its acceleration.
    fn stoop(&mut self, now: f64) {
        let pattern = self.run.pattern;
        let [_, how] = pattern.map_or([None; 2], Pattern::keys);
        if let Some(how) = how {
            let dice = &mut self.chances.stoops;
            let was_down = self.stoop.is_down;
            self.stoop.step(Place::Second, how, now, dice);
            if self.stoop.is_down != was_down {
                self.acts.recover();
            }
        }
        self.press_lifts(now);
        let crouching = pattern.and_then(|pattern| pattern.crouching);
        self.stance.step(crouching, self.stoop.is_down, now);
        self.hurry();
    }

    /// Takes the speed and the acceleration that it has now, which depend on whether it crouches and on what it did by itself.
    fn hurry(&mut self) {
        let own = &self.role.bot.character.movement;
        let whole = own.speed * self.acts.speed(self.stance.speed());
        let wings = self.wings.as_ref();
        self.movement.speed = wings.map_or(whole, |wings| wings.level(whole));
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
        let held = [up && climb.key.is_down, down && self.stoop.is_down];
        climb.lifts = (up || down).then_some(held);
    }

    /// Lives for a frame, and tells whether it is dead then.
    pub fn step(&mut self, now: f64) -> bool {
        if let Some(path) = self.role.path {
            self.follow(path, now);
            return false;
        }
        if let Some(approach) = &self.role.bot.approach {
            return self.approach(approach, now);
        }
        self.run.look();
        if let Some(perch) = &mut self.perch {
            let Run {
                traveler, reach, ..
            } = self.run;
            perch.look(traveler, self.run.middle(), reach);
        }
        let is_mortal = self.role.bot.character.health > 0.0;
        let is_dead = self.run.suffer(now, &mut self.fate) && is_mortal;
        self.feel(now);
        self.choose(now);
        self.replay(now);
        self.turn_over(now);
        self.stoop(now);
        self.cross(now);
        self.turn(now);
        self.listen(now, self.run.climb.stands);
        self.climb(now);
        self.answer(now);
        self.go(now);
        self.act(now);
        self.resize(now + PHYSICS.clock.frame);
        self.frame += 1;
        is_dead
    }

    /// Does what it is time for until the end of a frame, and lets its target fly meanwhile. The game moves the body before that,
    /// so all this only changes how the body moves in the next frame.
    fn act(&mut self, now: f64) {
        let has_rules = self.wings.is_some() || self.legs.is_some() || self.bursts.is_some();
        if self.acts.is_empty() && self.manner.hops.is_none() && !has_rules {
            return;
        }
        let [body, middle] = [self.run.middle(), self.middle()];
        for step in 1..=SIMULATION.zones_glide.steps {
            let since = step as f64 * glide::frame();
            let now = now + since;
            if let (Some(glider), Some(perch)) = (&self.manner.glider, &mut self.perch) {
                let dice = &mut self.chances.acts;
                let room = perch.room(body);
                perch.raised += self.glide.step(glider, room, self.movement.speed, dice);
            }
            self.fly(now);
            let (front, stands) = (self.front(), self.run.climb.stands);
            self.walk(middle, now, since);
            self.burst(Moment::Frame, front, now);
            self.turn_away(now);
            self.burst(Moment::Timers, front, now);
            self.hop(now);
            self.finish_acts(now, stands);
            if self.legs.is_some() && self.frame > 0 {
                self.listen(now, stands);
            }
        }
        self.is_adrift = self.blink.is_some();
    }

    /// Jumps if it is time for that.
    fn hop(&mut self, now: f64) {
        let Some(hops) = &self.manner.hops else {
            return;
        };
        let above = self.run.above();
        let climb = &mut self.run.climb;
        let dice = &mut self.chances.height;
        if self.hopper.step(hops, climb.stands, above, now, dice) {
            climb.speed = hops.speed;
            climb.stands = false;
            self.acts.hear(Cue::Jump, now);
        }
    }

    /// Jumps, leaps or blinks if its game lets it do that at a moment. Its game turns it before a blink moves it, so it still
    /// faces where it did before.
    fn burst(&mut self, moment: Moment, front: [[f64; 2]; 2], now: f64) {
        let [aside, along, _] = self.leads(now);
        let sense = Sense {
            ways: [-aside, along].map(|way| if way == 0.0 { 0.0 } else { way.signum() }),
            close: self.legs.as_ref().map_or([false; 4], Legs::close),
        };
        let Some(bursts) = &mut self.bursts else {
            return;
        };
        let speed = bursts.jump;
        let burst = bursts.step(moment, sense, now, &mut self.chances.bursts);
        if let Some(part) = burst.part {
            self.travel(part);
        }
        if burst.arrives {
            self.blink = None;
            self.acts.hear(Cue::Dash, now);
            self.finish_acts(now, self.run.climb.stands);
        }
        if let (Some(ways), Some(legs)) = (burst.steer, &mut self.legs) {
            legs.steer(ways, now, &mut self.chances.walk);
        }
        if let Some(aim) = burst.aim {
            self.aim(aim, front, now);
        }
        let most = self.manner.hops.map_or(1, |hops| hops.most);
        if burst.jumps && self.hopper.leap(most, self.run.climb.stands) {
            self.run.climb.speed = speed;
            self.run.climb.stands = false;
        }
        if let Some(leap) = burst.leap {
            self.leap(leap, front, now);
        }
    }

    /// Begins a blink, which ends before anything that its body meets.
    fn aim(&mut self, aim: Aim, [front, right]: [[f64; 2]; 2], now: f64) {
        let [start, target] = [self.run.middle(), self.middle()];
        let Some(bursts) = &mut self.bursts else {
            return;
        };
        let [aside, along] = aim.level;
        let mut way = aim.turned(moved(front.map(|part| part * along), right, aside));
        let obstacles = self.run.traveler.obstacles;
        let dice = &mut self.chances.bursts;
        way.z = bursts.turn(way.z, target, obstacles, dice);
        let part = obstacles.free_part(&capsule(&self.role.bot.character, start), way);
        if let Some(reach) = bursts.blink(part, way.length(), now, dice) {
            self.blink = Some([start, start + way.unit() * reach]);
        }
    }

    /// Moves its body to a part of the way of its blink, whatever else moved it meanwhile. It stays on its feet as long as the
    /// floor is not further below it than a step.
    fn travel(&mut self, part: f64) {
        let Some([start, end]) = self.blink else {
            return;
        };
        let place = start + (end - start) * part;
        let run = &mut self.run;
        run.body.place = [place.x, place.y];
        run.climb.height = place.z - run.base;
        run.stay();
    }

    /// Gets the speed of a leap instead of its own: to the right, ahead and up. A push by one of its acts at the same moment takes
    /// the place of the leap.
    fn leap(&mut self, [aside, along, up]: [f64; 3], [front, right]: [[f64; 2]; 2], now: f64) {
        let level = moved(front.map(|part| part * along), right, aside);
        self.thrown = Some((level, up));
        self.acts.hear(Cue::Leap, now);
        self.finish_acts(now, self.run.climb.stands);
        if let Some((level, up)) = self.thrown.take() {
            self.perform(Done::Push(up), now);
            self.run.body.speed = level;
            self.land_again();
        }
    }

    /// Does what it is time for at a moment at which it stands or not. It only notices then that it lands again, so each of its
    /// acts answers each time that it lands.
    fn finish_acts(&mut self, now: f64, stands: bool) {
        while let Some(done) = self.acts.next(now, stands, self.run.above()) {
            self.perform(done, now);
        }
        self.land_again();
    }

    /// Notices that it lands a frame of the game after it was pushed down on the floor.
    fn land_again(&mut self) {
        if let Some(lands) = self.lands.take() {
            self.land(lands, lands);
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
            if way != last && self.frame > 0 {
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
            (self.thrown, self.lands) = (None, None);
        }
        let climb = &mut self.run.climb;
        match done {
            Done::Push(speed) if speed > 0.0 || !climb.stands => {
                climb.speed = speed;
                climb.stands = false;
            }
            Done::Push(_) => self.lands = Some(now + glide::frame()),
            Done::Glide(way) => {
                if let Some(wings) = &mut self.wings {
                    if wings.send(way, now, &mut self.chances.flight) {
                        self.acts.hear(Cue::Upright, now);
                    }
                } else if let Some(glider) = &self.manner.glider {
                    let speed = self.movement.speed;
                    self.glide.begin(glider, way, speed);
                }
            }
            Done::Turn(axis) => {
                if let Some(legs) = &mut self.legs {
                    legs.switch(axis, now, &mut self.chances.walk);
                    self.tread();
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
            self.put(middle + way.unit() * (leg.speed * PHYSICS.clock.frame));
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

    /// Takes another pattern when it is time for that.
    fn choose(&mut self, now: f64) {
        if now < self.run.until {
            return;
        }
        let since = self.run.until.max(now - PHYSICS.clock.frame);
        self.finish(since);
        let Self { run, chances, .. } = self;
        let traveler = &self.role.traveler;
        let last = self.turn;
        self.turn = self.role.next(last, &mut run.came, &mut chances.patterns);
        run.pattern = traveler.patterns.get(self.turn).map(|it| &it.value);
        let pattern = run.pattern;
        run.until = traveler.pattern_end(since, pattern, &mut chances.patterns);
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

    /// Takes the directions of its recorded movement, if it repeats some.
    fn replay(&mut self, now: f64) {
        let run = &mut self.run;
        if let Some(tape) = &mut run.tape {
            let both = [&mut run.sides, &mut run.ahead];
            tape.steer(now, both, &mut self.chances.sides);
        }
    }

    /// Returns its directions ahead and to the right.
    fn front(&self) -> [[f64; 2]; 2] {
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
        let before = now - PHYSICS.clock.frame;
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
        let speed = body.speed[0].hypot(body.speed[1]).hypot(climb.speed);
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
            radius: self.role.bot.character.hitbox.radius,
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
            self.land(now, now + PHYSICS.clock.frame);
        }
    }

    /// Notices at a moment that it has landed, from when on it waits for its next jump.
    fn land(&mut self, now: f64, since: f64) {
        self.acts.hear(Cue::Land, now);
        let hops = self.manner.hops.as_ref();
        self.hopper.land(hops, since, &mut self.chances.height);
    }

    /// Moves up or down. A dash that only sets its place keeps its height, but its speed goes on changing
    /// (docs/porting-followup.md, C-031).
    fn rise(&mut self, now: f64) {
        self.boost(now);
        if !self.role.pushers.is_empty() && self.frame.is_multiple_of(SIMULATION.zones_actor.push) {
            let radius = self.role.bot.character.hitbox.radius;
            let place = self.middle();
            self.push = self.role.pushers.push(place, radius, R::IS_PUSHED);
        }
        if self.wings.is_some() {
            return self.run.drift();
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
        match (self.manner.height, self.movement.flight) {
            (Height::Kept, flight) if flight.is_some() || self.is_pushed() => {
                return self.run.drift();
            }
            _ => {}
        }
        let keys = self.run.pattern.and_then(|it| it.jumps);
        let mut jumps = keys.filter(|_| self.manner.hops.is_none());
        if let Height::Lifted(jet) = self.manner.height
            && self.run.pattern.is_some()
        {
            self.burn(&jet, now);
            jumps = jumps.filter(|_| jet.jump.is_none());
        } else if self.sleeps {
            self.doze(jumps.take(), now);
        }
        let run = &mut self.run;
        let lift = (!self.role.pushers.is_empty()).then_some(self.push.z);
        let fall = run.climb.speed - self.movement.gravity * PHYSICS.clock.frame;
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

    /// Lets its jetpack change its speed.
    fn burn(&mut self, jet: &Jet, now: f64) {
        let Run { climb, heights, .. } = &mut self.run;
        let dice = &mut self.chances.height;
        let burner = self
            .burner
            .get_or_insert_with(|| Burner::new(jet, now, dice));
        let room = [climb.height - heights[0], heights[1] - climb.height];
        let speed = burner.step(jet, room, climb.speed, now, dice);
        climb.lift(&self.movement, speed);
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
        self.boosts.next =
            now + draw(boost.pause, &mut self.chances.moves).max(PHYSICS.clock.frame);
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

    /// Lets its target fly for a frame of the game by the rules of that. Nothing solid holds it back.
    fn fly(&mut self, now: f64) {
        let (Some(wings), Some(perch)) = (&mut self.wings, &mut self.perch) else {
            return;
        };
        let middle = perch.middle(self.run.middle());
        wings.look(self.run.traveler.obstacles, middle);
        let flown = wings.step(middle.z, self.acts.lift, now, &mut self.chances.flight);
        perch.raised += flown.height - middle.z;
        self.level();
        if flown.has_turned {
            self.acts.hear(Cue::Upright, now);
        }
    }

    /// Takes the speed that its flight leaves it, and loses at once what it has too much.
    fn level(&mut self) {
        let last = self.movement.speed;
        self.hurry();
        let most = self.movement.speed;
        let speed = &mut self.run.body.speed;
        let length = speed[0].hypot(speed[1]);
        if most != last && length > most {
            *speed = speed.map(|part| part * most / length);
        }
    }

    /// Returns the direction of a dash or a push.
    fn heading(&self, heading: Heading, [front, right]: [[f64; 2]; 2], now: f64) -> [f64; 2] {
        let opposite = |way: [f64; 2]| way.map(|part| -part);
        match heading {
            Heading::Moving => {
                let [ahead, aside] = self.keys(now);
                let way = moved(front.map(|part| part * ahead), right, aside);
                let length = way[0].hypot(way[1]);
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

    /// Returns how far it is from the one to whom it keeps its distance, and that distance, if it keeps any now.
    fn kept(&self) -> Option<(f64, Range)> {
        let pattern = self.run.pattern?;
        if !self.is_lost {
            return Some((self.away(), pattern.distance?));
        }
        let far = (self.mate? - self.run.middle()).length();
        Some((far, pattern.mate_distance?))
    }

    /// Returns where its keys lead: ahead and to the right.
    fn keys(&self, now: f64) -> [f64; 2] {
        if now < self.stops.until || self.is_adrift || self.sleeps {
            return [0.0; 2];
        }
        let run = &self.run;
        let keeps = self.crossing.is_none() && self.legs.is_none();
        let ahead = match self.kept().filter(|_| keeps) {
            Some((far, kept)) if far < kept.min => -1.0,
            Some((far, kept)) if far > kept.max => 1.0,
            _ => run.ahead.way(now),
        };
        [ahead, -run.sides.way(now)]
    }

    /// Moves level.
    fn go(&mut self, now: f64) {
        self.stop(now);
        self.dash(now);
        let (keys, front) = (self.keys(now), self.front());
        let run = &mut self.run;
        let walls = Walls {
            near: run.near.all(),
            others: &self.crowd,
            radius: self.role.bot.character.hitbox.radius,
            reach: run.reach,
        };
        let body = &mut run.body;
        if self.rush.is_some() || (self.movement.keeps_direction && !run.climb.stands) {
            body.slide(walls);
            return;
        }
        body.push([self.push.x, self.push.y]);
        body.go(&self.movement, keys, front, run.climb.stands, walls);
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
            self.stops.next = now + draw(freeze.pause, dice).max(PHYSICS.clock.frame);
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

/// Returns where a movement ahead and back leads.
fn side_of(own: &Own) -> Way {
    if own.is_back { Way::Back } else { Way::Ahead }
}

#[cfg(test)]
mod tests;
