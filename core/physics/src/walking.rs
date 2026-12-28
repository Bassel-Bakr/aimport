//! How a bot walks, jumps and flies: the physics that all simulations in a room share.
//!
//! Everything is played frame by frame, with the same rules for speed, friction and gravity that every game
//! of the Unreal Engine has.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::PHYSICS;
use std::borrow::Borrow;
use std::slice;

use crate::distances::draw;

use crate::heights::dice::Dice;
use crate::keys::{Key, Place};
use crate::obstacles::{Line, Outline};

use contracts::scenario::profiles::{
    Directions, Draws, Fuel, Half, Jumps, Movement, Range, Start, Swing,
};
use geometry::space::{Point, Rotation};

/// A movement to and fro with its times.
#[derive(Debug, Clone, Copy)]
pub struct Own {
    /// The times, if it moves there.
    pub swing: Option<Swing>,
    /// Whether it moves back.
    pub is_back: bool,
    /// When its pause is over.
    pub rests: f64,
    /// When the time for its way is over.
    pub until: f64,
    /// How it draws each next direction, if it does not take both in turns.
    draws: Option<Draws>,
    /// When the time for the way is over that something else has ended, which goes on in the pause after that.
    last: f64,
    /// When a pause ends that began before it turned around without one, after which it turns around once more.
    again: f64,
    /// When its pause would be over if it did not begin anew later in it.
    ends: f64,
}

impl Own {
    /// Begins a run in the first direction, or in one of the two by chance.
    pub fn new(swing: Option<Swing>, first: Option<Start>, dice: &mut Dice) -> Self {
        let is_back = first.map_or_else(|| dice.roll() >= 0.5, |first| first.half == Half::Back);
        let time = swing.map(|swing| swing.first.unwrap_or(time_of(&swing, is_back)));
        let until = time.map_or(f64::INFINITY, |time| draw(time, dice));
        Self {
            swing,
            is_back,
            rests: 0.0,
            until,
            draws: None,
            last: f64::NEG_INFINITY,
            again: f64::NEG_INFINITY,
            ends: f64::NEG_INFINITY,
        }
    }

    /// Returns one that does not move, but would do that in one of the two directions.
    pub fn still(is_back: bool) -> Self {
        Self {
            swing: None,
            is_back,
            rests: f64::NEG_INFINITY,
            until: f64::INFINITY,
            last: f64::NEG_INFINITY,
            again: f64::NEG_INFINITY,
            ends: f64::NEG_INFINITY,
            draws: None,
        }
    }

    /// Draws its first direction, and each later one, if it does not take both in turns.
    pub fn begin(&mut self, draws: Option<Draws>, dice: &mut Dice) {
        self.draws = draws;
        if draws.is_some() {
            self.until = self.rests;
            self.pass(self.rests, dice);
        }
    }

    /// Takes another movement, which begins when the time for its way is over.
    pub fn change(&mut self, swing: Option<Swing>, draws: Option<Draws>) {
        (self.swing, self.draws) = (swing, draws);
    }

    /// Lets it go in the opposite direction for some time before its first one.
    pub fn detour(&mut self, time: Range, dice: &mut Dice) {
        self.is_back = !self.is_back;
        self.until = draw(time, dice);
    }

    /// Takes a direction, after a pause if one is wanted. If that takes no time, a pause that it makes now still ends later.
    pub fn go(&mut self, now: f64, is_back: bool, with_pause: bool, dice: &mut Dice) {
        let Some(swing) = self.swing else { return };
        let ends = self.again.max(self.rests);
        self.is_back = is_back;
        self.last = f64::NEG_INFINITY;
        self.again = f64::NEG_INFINITY;
        self.ends = f64::NEG_INFINITY;
        self.rests = now;
        if with_pause {
            self.rests += draw(swing.pause, dice);
        }
        self.until = self.rests + draw(time_of(&swing, is_back), dice);
        if with_pause && self.rests <= now && now < ends {
            self.again = ends;
            self.until = self.until.min(ends);
        }
    }

    /// Takes one of the two directions at once, or after the pause that it makes now, which leads to the opposite one.
    pub fn face(&mut self, now: f64, is_back: bool) {
        self.is_back = is_back != (now < self.rests);
    }

    /// Lets it take another movement at once, and go in the direction that comes after its last one.
    pub fn restart(&mut self, swing: Option<Swing>, now: f64, dice: &mut Dice) {
        self.swing = swing;
        self.go(now, self.is_back == (now < self.rests), false, dice);
    }

    /// Turns around until a time without anybody who moves.
    pub fn idle(&mut self, time: f64, dice: &mut Dice) {
        while self.until < time {
            let since = self.until;
            self.next(since, dice);
            self.until = self.until.max(since + PHYSICS.keys.shortest);
        }
    }

    /// Returns it with times that count from another moment on.
    pub fn since(self, now: f64) -> Self {
        Self {
            rests: self.rests - now,
            until: self.until - now,
            last: self.last - now,
            again: self.again - now,
            ends: self.ends - now,
            ..self
        }
    }

    /// Begins the time for its way anew, like that of a first way. A pause goes on, and begins anew if that time ends in
    /// it. Without a pause it moves then, and turns around again when the old pause is over.
    pub fn renew(&mut self, now: f64, dice: &mut Dice) {
        let Some(swing) = self.swing else { return };
        self.rewind(now);
        let rests = now < self.rests;
        let own = time_of(&swing, self.is_back != rests);
        let until = now + draw(swing.first.unwrap_or(own), dice);
        if !rests {
            self.until = if now < self.again {
                until.min(self.again)
            } else {
                until
            };
            return;
        }
        if until < self.rests {
            self.pause_anew(until, dice);
        } else {
            self.until = self.rests + draw(time_of(&swing, self.is_back), dice);
            self.last = until;
        }
    }

    /// Lets its pause begin anew at a later time in it.
    fn pause_anew(&mut self, time: f64, dice: &mut Dice) {
        let ends = self.rests;
        self.go(time, self.is_back, true, dice);
        (self.last, self.ends) = (time, ends);
    }

    /// Forgets that its pause will begin anew if that is still to come.
    fn rewind(&mut self, now: f64) {
        if now < self.last && self.ends > f64::NEG_INFINITY {
            self.rests = self.ends;
        }
        self.ends = f64::NEG_INFINITY;
    }

    /// Takes a direction after a pause, which begins anew if the time for its last way ends in it.
    pub fn stop(&mut self, now: f64, is_back: bool, dice: &mut Dice) {
        self.rewind(now);
        let last = if now < self.rests {
            self.last
        } else {
            self.until
        };
        self.go(now, is_back, true, dice);
        if (now..self.rests).contains(&last) {
            self.pause_anew(last, dice);
        } else {
            self.last = last;
        }
    }

    /// Takes a direction or none, whatever its own times are, until something else ends that.
    pub fn hold(&mut self, half: Option<Half>, now: f64) {
        self.swing.get_or_insert_default();
        self.is_back = half == Some(Half::Back);
        self.rests = half.map_or(f64::INFINITY, |_| now);
        self.until = f64::INFINITY;
    }

    /// Moves by its own times again, and turns around for that.
    pub fn release(&mut self, now: f64) {
        self.rests = now;
        self.until = now;
    }

    /// Goes with another movement, whose first half comes with one of its own halves.
    pub fn join(&mut self, other: &Self, half: Half) {
        self.is_back = other.is_back != (half == Half::Back);
        self.rests = other.rests;
        self.until = other.until;
    }

    /// Turns around if it is time for that.
    pub fn pass(&mut self, now: f64, dice: &mut Dice) {
        if now >= self.until {
            self.next(now, dice);
        }
    }

    /// Takes its next direction, whatever the time is.
    pub fn next(&mut self, now: f64, dice: &mut Dice) {
        match self.draws {
            Some(draws) => self.draw(now, &draws, dice),
            None => self.go(now, !self.is_back, now != self.again, dice),
        }
    }

    /// Takes a direction by chance, with a pause if it comes right after the other one, or rests.
    fn draw(&mut self, now: f64, draws: &Draws, dice: &mut Dice) {
        let half = if self.is_back {
            Half::Back
        } else {
            Half::There
        };
        let last = (self.rests < self.until).then_some(half);
        let [there, back] = draws.after(last);
        let roll = dice.roll();
        if roll >= there + back {
            self.rests = now + draw(draws.rest, dice);
            self.until = self.rests;
            return;
        }
        let is_back = roll >= there;
        let pause = self
            .swing
            .filter(|_| last.is_some() && is_back != self.is_back);
        self.is_back = is_back;
        self.rests = now + pause.map_or(0.0, |swing| draw(swing.pause, dice));
        self.until = self.rests + draw(draws.times[usize::from(is_back)], dice);
    }

    /// Returns the half of its way on which it is, or nothing during a pause.
    pub fn half(&self, now: f64) -> Option<Half> {
        let way = self.way(now);
        let half = if way < 0.0 { Half::Back } else { Half::There };
        (way != 0.0).then_some(half)
    }

    /// Returns where it moves: 1 there, -1 back, and 0 during a pause.
    pub fn way(&self, now: f64) -> f64 {
        match self.is_back {
            _ if self.swing.is_none() || now < self.rests => 0.0,
            false => 1.0,
            true => -1.0,
        }
    }
}

/// Returns how long a bot moves there or back.
pub fn time_of(swing: &Swing, is_back: bool) -> Range {
    if is_back { swing.back } else { swing.there }
}

/// What a jump key was used for since it was last up. The key of a new body counts as used on the ground.
#[derive(Debug, Clone, Copy)]
pub struct Used {
    /// Whether it does nothing on the ground.
    pub ground: bool,
    /// Whether it does nothing in the air.
    pub air: bool,
    /// Whether the time is over after which it counts in any case.
    pub counts: bool,
    /// Whether it is the first life of the body, as 0, or a later one, as 1.
    pub life: usize,
}

impl Default for Used {
    fn default() -> Self {
        Self {
            ground: true,
            air: false,
            counts: false,
            life: 0,
        }
    }
}

impl Used {
    /// Tells whether the key makes a character jump, if it can jump where it is. The key may just have been pressed, or
    /// be held. The time is that since the character appeared.
    pub fn works(
        &mut self,
        movement: &Movement,
        [is_pressed, is_held]: [bool; 2],
        stands: bool,
        now: f64,
    ) -> bool {
        let Some(key) = movement.jump_key else {
            return is_pressed || (stands && is_held && movement.keeps_jumping);
        };
        if !self.counts && now >= key.counts {
            (self.counts, self.ground) = (true, false);
        }
        if now < key.blocked[self.life] {
            return false;
        }
        if !is_held {
            self.release(movement, stands);
        }
        is_held && !(if stands { self.ground } else { self.air })
    }

    /// Notes that the key is up.
    pub fn release(&mut self, movement: &Movement, stands: bool) {
        self.air = false;
        self.ground &= !(stands || movement.jump_key.is_some_and(|key| key.remembers));
    }

    /// Uses the key for a jump.
    pub fn jump(&mut self, movement: &Movement) {
        self.ground |= !movement.keeps_jumping;
        self.air = true;
    }

    /// Returns the time until the key counts, if that is still to come.
    pub fn time_left(&self, movement: &Movement, now: f64) -> f64 {
        let times = movement
            .jump_key
            .map(|key| [key.blocked[self.life], key.counts]);
        let left = times.unwrap_or_default().map(|time| time - now);
        left.into_iter()
            .filter(|left| *left > PHYSICS.heights.soon)
            .fold(f64::INFINITY, f64::min)
    }
}

/// How high a bot is, and how it moves up and down.
#[derive(Debug)]
pub struct Climb {
    /// Its height above its start.
    pub height: f64,
    /// Its speed upwards.
    pub speed: f64,
    /// What drove it up or down in the last frame.
    pub drive: Drive<f64>,
    /// Whether it stands.
    pub stands: bool,
    /// How many jumps it has left in the air. It has none before it first lands.
    left: u32,
    /// Its jump key.
    pub key: Key,
    /// What its jump key was used for.
    used: Used,
    /// When it last jumped.
    pub jumped: f64,
    /// The fuel of its jetpack.
    tank: Tank,
    /// Its own movement up and down.
    pub upward: Own,
    /// Whether it holds its keys for up and for down, if each of them goes by chance.
    pub lifts: Option<[bool; 2]>,
    /// Where its keys last led while it flew, and for how long they have done that.
    led: (f64, f64),
}

impl Climb {
    /// Begins a run.
    pub fn new(upward: Option<Swing>, dice: &mut Dice) -> Self {
        Self {
            height: 0.0,
            speed: 0.0,
            drive: Drive::default(),
            stands: false,
            left: 0,
            key: Key::default(),
            used: Used::default(),
            jumped: f64::NEG_INFINITY,
            tank: Tank::default(),
            upward: Own::new(upward, None, dice),
            lifts: None,
            led: (0.0, 0.0),
        }
    }

    /// Tells it that it has lived before.
    pub fn come_back(&mut self) {
        self.used.life = 1;
    }

    /// Moves it for a frame, as far down and up as it can get. Others may push it up or down, with a mean
    /// acceleration.
    pub fn step(
        &mut self,
        movement: &Movement,
        jumps: Option<Jumps>,
        pushes: Option<f64>,
        [low, high]: [f64; 2],
        now: f64,
        dice: &mut Dice,
    ) {
        let frame = PHYSICS.clock.frame;
        let lift = pushes.unwrap_or_default();
        let mut before = None;
        self.drive = Drive::none(self.speed);
        if movement.flight.is_some() {
            self.speed += lift * frame;
            self.fly(movement, now, dice);
        } else if movement.gravity != 0.0 || pushes.is_some() {
            let is_pressed = self.press(movement, jumps, now, dice);
            self.jump(movement, is_pressed, now, dice);
            before = Some(self.speed);
            self.fall(movement, lift, now);
        }
        let speed = before.map_or(self.speed, |before| before.midpoint(self.speed));
        let height = self.height + speed * frame;
        self.height = height.clamp(low, high);
        if height <= low {
            self.speed = 0.0;
            self.drive = Drive::none(self.speed);
            self.stands = movement
                .flight
                .map_or(!movement.floats(), |flight| flight.lands);
            self.left = movement.air_jumps.map_or(0, |jumps| jumps.count);
        } else if height >= high {
            let back = if movement.bounces { -self.speed } else { 0.0 };
            self.speed = self.speed.min(back);
            self.drive = Drive::none(self.speed);
        }
    }

    /// Returns where it flies, as 1 for up, -1 for down and 0 for neither. Both keys at once cancel each other out.
    fn way(&self, now: f64) -> f64 {
        self.lifts.map_or_else(
            || self.upward.way(now),
            |[up, down]| f64::from(up) - f64::from(down),
        )
    }

    /// Tells whether it holds its keys for up and for down. Who flies moves there, and others only jump.
    pub fn holds(&self, movement: &Movement, now: f64) -> [bool; 2] {
        let way = self.way(now);
        if movement.flight.is_some() {
            [way > 0.0, way < 0.0]
        } else {
            [self.key.is_down, false]
        }
    }

    /// Tells whether a floor or a ceiling stops its own way up or down.
    pub fn is_stopped(&self, [low, high]: [f64; 2], now: f64) -> bool {
        let way = self.way(now);
        (way > 0.0 && self.height >= high) || (way < 0.0 && self.height <= low)
    }

    /// Changes its speed while it flies.
    fn fly(&mut self, movement: &Movement, now: f64, dice: &mut Dice) {
        let Some(flight) = movement.flight else {
            return;
        };
        self.upward.pass(now, dice);
        let way = self.way(now);
        self.stands &= way <= 0.0;
        let [most, gain] = if way >= 0.0 {
            [flight.up_speed, flight.up_acceleration]
        } else {
            [flight.down_speed, flight.down_acceleration]
        };
        let friction = match flight.stopping {
            Some(stopping) if way == 0.0 => stopping,
            _ if way * self.speed < 0.0 => flight.turning,
            _ => 0.0,
        };
        let frame = PHYSICS.clock.frame;
        self.led = (way, self.led_for(way) + frame);
        self.speed *= 1.0 - (friction * frame).min(1.0);
        self.drive = Drive::none(self.speed);
        if way == 0.0 && flight.stopping.is_some() {
            self.sink(flight.pull);
        } else if flight.restarts {
            self.speed = way * (gain * self.led.1).min(most);
            self.drive = Drive::none(self.speed);
        } else if flight.is_cut {
            self.drive.gain = way * gain * frame;
            self.drive.most = most;
            self.speed = way * (way * self.speed + gain * frame).min(most);
        } else {
            let step = gain.abs() * frame;
            let missing = way * most - self.speed;
            self.drive.gain = step * missing.signum();
            self.drive.most = most.max(self.speed.abs());
            self.speed += missing.clamp(-step, step);
        }
    }

    /// Returns for how long its keys have led this way without a break.
    fn led_for(&self, way: f64) -> f64 {
        if way == self.led.0 { self.led.1 } else { 0.0 }
    }

    /// Lets it fall for a frame while it flies without a key.
    fn sink(&mut self, pull: f64) {
        let most = PHYSICS.heights.fastest_fall;
        self.drive.gain = -pull * PHYSICS.clock.frame;
        self.drive.most = most.max(self.speed.abs());
        self.speed = (self.speed + self.drive.gain).max(-self.drive.most);
    }

    /// Lets a player hold the jump key or not.
    pub fn hold(&mut self, movement: &Movement, is_held: bool, now: f64, dice: &mut Dice) {
        let is_pressed = is_held && !self.key.is_down;
        self.key.is_down = is_held;
        self.jump(movement, is_pressed, now, dice);
    }

    /// Lets it decide about its jump key, and tells whether it presses the key now.
    fn press(
        &mut self,
        movement: &Movement,
        jumps: Option<Jumps>,
        now: f64,
        dice: &mut Dice,
    ) -> bool {
        let Some(jumps) = jumps else {
            return false;
        };
        let how = (jumps.interval, jumps.held);
        let was_up = self.key.step(Place::First, how, now, dice);
        if was_up {
            self.used.release(movement, self.stands);
        }
        self.key.is_down && was_up
    }

    /// Gives it a speed up from something that lifts it. It stays on the floor if gravity is stronger.
    pub fn lift(&mut self, movement: &Movement, speed: f64) {
        self.stands &= speed <= movement.gravity * PHYSICS.clock.frame;
        self.speed = if self.stands { 0.0 } else { speed };
    }

    /// Lets it jump from the ground or in the air.
    fn jump(&mut self, movement: &Movement, is_pressed: bool, now: f64, dice: &mut Dice) {
        let key = [is_pressed, self.key.is_down];
        if !self.used.works(movement, key, self.stands, now) {
            return;
        }
        if self.stands {
            self.speed = dice.within(movement.jump_speed);
            self.stands = false;
        } else if let Some(jumps) = movement.air_jumps
            && self.left > 0
        {
            self.speed = jumps.speed;
            self.left -= 1;
        } else {
            return;
        }
        self.jumped = now;
        self.used.jump(movement);
    }

    /// Lets it fall. The pushes of others and its own jetpack can lift it.
    fn fall(&mut self, movement: &Movement, lift: f64, now: f64) {
        let jetpack = movement.jetpack.filter(|jetpack| {
            let is_wanted = self.key.is_down && now - self.jumped >= jetpack.delay;
            let is_on = self.tank.pass(jetpack.fuel, [is_wanted, self.stands], now);
            is_on && self.speed < jetpack.speed
        });
        let up = lift + jetpack.map_or(0.0, |jetpack| jetpack.acceleration);
        let pull = movement.gravity;
        self.stands &= up <= pull;
        if !self.stands {
            let most = PHYSICS.heights.fastest_fall;
            let fastest = movement.fall_speed.unwrap_or(most);
            self.drive = Drive {
                from: self.speed,
                gain: (up - pull) * PHYSICS.clock.frame,
                most: fastest.min(most).max(self.speed),
            };
            let speed = self.speed + self.drive.gain;
            self.speed = speed.max(-fastest.min(most));
        }
    }
}

/// What a jetpack has used of its fuel.
#[derive(Debug, Default, Clone, Copy)]
struct Tank {
    /// How much of it is missing.
    missing: f64,
    /// When the jetpack works again after it ran dry.
    ready: f64,
}

impl Tank {
    /// Lets a frame pass in which a body wants to use its jetpack or not, and stands or not. Tells whether the jetpack is on.
    fn pass(&mut self, fuel: Option<Fuel>, [is_wanted, stands]: [bool; 2], now: f64) -> bool {
        let Some(fuel) = fuel else {
            return is_wanted;
        };
        let frame = PHYSICS.clock.frame;
        let is_on = is_wanted && now >= self.ready && self.missing <= fuel.size;
        if is_on {
            self.missing += frame;
        } else if stands {
            self.missing = (self.missing - fuel.refill * frame).max(0.0);
        }
        if is_on && self.missing >= fuel.size {
            (self.missing, self.ready) = (fuel.size + fuel.debt, now + fuel.block);
        }
        is_on
    }
}

/// What made something faster over a frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Drive<T> {
    /// The speed before that.
    pub from: T,
    /// The speed that it would gain over the whole frame if nothing stopped that.
    pub gain: T,
    /// The highest speed that it gains.
    pub most: f64,
}

impl<T: Default> Drive<T> {
    /// Returns what does not change a speed.
    pub fn none(from: T) -> Self {
        Self {
            from,
            gain: T::default(),
            most: f64::INFINITY,
        }
    }
}

/// What changes the speed of a body that uses its keys, or none.
struct Grip {
    /// Share of its speed that friction turns to the way of its keys in a second.
    friction: f64,
    /// Share of its speed that it loses in a second while it brakes.
    braking: f64,
    /// Speed that it loses in a second besides that.
    deceleration: f64,
    /// Speed that it gains in a second by its keys.
    acceleration: f64,
    /// Highest speed that it gains by them.
    most: f64,
}

impl Grip {
    /// Tells whether a speed is so high that a body brakes although it uses its keys.
    fn is_too_fast(&self, speed: f64) -> bool {
        speed * speed > self.most * self.most * PHYSICS.walking.too_fast
    }
}

/// What a body can hit.
#[derive(Debug)]
pub struct Walls<'a, O> {
    /// The outlines that are near.
    pub near: &'a [O],
    /// What others are that nobody can pass, each on the far side of a line.
    pub others: &'a [Line],
    /// The radius of the body.
    pub radius: f64,
    /// How far from its surface it has to know the walls.
    pub reach: f64,
}

/// The body of a bot in its room.
#[derive(Debug)]
pub struct Body {
    /// Where it is.
    pub place: [f64; 2],
    /// Its speed.
    pub speed: [f64; 2],
    /// What its keys did to its speed in the last frame.
    pub drive: Drive<[f64; 2]>,
    /// The directions away from the last two walls that it has just moved against, which are two in a corner.
    pub touches: [Option<[f64; 2]>; 2],
    /// How long ago it began to touch the last one, up to a frame.
    pub ago: f64,
    /// Which share of its highest speed its last keys allow.
    pub share: f64,
    /// Shortest way that its surface can have to anything solid. It is never longer than what is known
    /// about what is near.
    pub free: f64,
}

impl Body {
    /// Puts a body somewhere, where it stands still.
    pub fn new(place: [f64; 2]) -> Self {
        Self {
            place,
            speed: [0.0; 2],
            drive: Drive::default(),
            touches: [None; 2],
            ago: 0.0,
            share: 1.0,
            free: 0.0,
        }
    }

    /// Lets others push it for a frame, with a mean acceleration.
    pub fn push(&mut self, acceleration: [f64; 2]) {
        self.speed = moved(self.speed, acceleration, PHYSICS.clock.frame);
    }

    /// Moves it for a frame by its keys, which are parts of the directions ahead and to the right. What is
    /// solid stops it, or throws it back if it does not stand and bounces.
    pub fn go(
        &mut self,
        movement: &Movement,
        keys: [f64; 2],
        directions: [[f64; 2]; 2],
        stands: bool,
        walls: Walls<impl Borrow<Outline>>,
    ) {
        self.share = lead(&movement.directions, keys).1;
        let before = self.speed;
        self.drive = Drive::none(before);
        if !movement.is_mobile() && before == [0.0; 2] {
            return;
        }
        if stands {
            self.drive(movement, keys, directions);
        } else {
            self.glide(movement, keys, directions);
        }
        let mirrored = (movement.bounces && !stands).then_some(before);
        self.step(walls, mirrored);
    }

    /// Moves it for a frame without friction and keys. What is solid takes the speed away that leads into
    /// it.
    pub fn slide(&mut self, walls: Walls<impl Borrow<Outline>>) {
        self.step(walls, None);
    }

    /// Changes its speed by its keys on the ground.
    fn drive(&mut self, movement: &Movement, keys: [f64; 2], directions: [[f64; 2]; 2]) {
        let (keys, most) = lead(&movement.directions, keys);
        let grip = Grip {
            friction: movement.friction,
            braking: movement.friction * movement.braking_friction,
            deceleration: movement.braking_deceleration,
            acceleration: movement.acceleration,
            most: most * movement.speed,
        };
        self.accelerate(&grip, way_of(keys, directions));
    }

    /// Changes its speed by its keys in the air, where only its own control and friction of the air count. The
    /// friction does nothing to a body that falls, unless it is faster than its keys make it.
    fn glide(&mut self, movement: &Movement, keys: [f64; 2], directions: [[f64; 2]; 2]) {
        let (keys, most) = lead(&movement.directions, keys);
        let most = most * movement.speed;
        let speed = self.speed[0].hypot(self.speed[1]);
        let is_braked = movement.floats() || speed > most;
        let friction = if is_braked {
            movement.air_friction
        } else {
            0.0
        };
        let own = movement.air_control;
        let control = if speed < PHYSICS.walking.slow {
            (own * PHYSICS.walking.boost).clamp(own, 1.0_f64.max(own))
        } else {
            own
        };
        let grip = Grip {
            friction,
            braking: friction * movement.braking_friction,
            deceleration: movement.flight.map_or(0.0, |flight| flight.level_braking),
            acceleration: movement.acceleration * control,
            most,
        };
        self.accelerate(&grip, way_of(keys, directions));
    }

    /// Changes its speed for a frame by the way of its keys, if it uses some. One that is too fast brakes
    /// instead of turning, but not below its highest speed as long as its keys do not lead back.
    fn accelerate(&mut self, grip: &Grip, way: Option<[f64; 2]>) {
        let speed = self.speed[0].hypot(self.speed[1]);
        let is_too_fast = grip.is_too_fast(speed);
        let Some(way) = way else {
            self.brake(grip, speed, 0.0);
            self.drive = Drive::none(self.speed);
            return;
        };
        let frame = PHYSICS.clock.frame;
        if is_too_fast {
            let leads_on = dot(way, self.speed) > 0.0;
            self.brake(grip, speed, if leads_on { grip.most } else { 0.0 });
        } else {
            let turned = (grip.friction * frame).min(1.0);
            for (own, way) in self.speed.iter_mut().zip(way) {
                *own += (way * speed - *own) * turned;
            }
        }
        let speed = self.speed[0].hypot(self.speed[1]);
        let most = if grip.is_too_fast(speed) {
            speed
        } else {
            grip.most
        };
        self.drive = Drive {
            from: self.speed,
            gain: way.map(|part| part * grip.acceleration * frame),
            most,
        };
        self.speed = moved(self.speed, way, grip.acceleration * frame);
        let total = self.speed[0].hypot(self.speed[1]);
        if total > most {
            self.speed = self.speed.map(|part| part * most / total);
        }
    }

    /// Brakes it for a frame from a speed, but not below another one.
    fn brake(&mut self, grip: &Grip, speed: f64, least: f64) {
        let frame = PHYSICS.clock.frame;
        let left = speed * (1.0 - grip.braking * frame) - grip.deceleration * frame;
        let factor = if speed > 0.0 {
            left.max(least) / speed
        } else {
            0.0
        };
        self.speed = self.speed.map(|part| part * factor);
    }

    /// Moves it for a frame. The games look for what is solid along the whole way, so a fast body takes several steps
    /// that are no longer than its radius, and cannot get to the other side of a thin wall between two of them.
    fn step(&mut self, walls: Walls<impl Borrow<Outline>>, mut mirrored: Option<[f64; 2]>) {
        let frame = PHYSICS.clock.frame;
        let way = self.speed[0].hypot(self.speed[1]) * frame;
        let steps = (way / walls.radius.max(PHYSICS.walking.smallest))
            .ceil()
            .max(1.0);
        self.touches = [None; 2];
        for _ in 0..steps as usize {
            self.advance(&walls, mirrored, frame / steps);
            if self.touches[0].is_some() {
                mirrored = mirrored.and(Some(self.speed));
            }
        }
    }

    /// Moves it for some time. What is solid stops the part of its speed that leads there. If there is a
    /// speed to be mirrored, the last wall that it hits gives it that one, seen in a mirror.
    fn advance(
        &mut self,
        walls: &Walls<impl Borrow<Outline>>,
        mirrored: Option<[f64; 2]>,
        time: f64,
    ) {
        let Walls {
            near,
            others,
            radius,
            reach,
        } = *walls;
        let way = self.speed[0].hypot(self.speed[1]) * time;
        self.place = moved(self.place, self.speed, time);
        self.free -= way;
        self.ago += time;
        if self.free > reach {
            return;
        }
        self.free = PHYSICS.walking.stride / 2.0;
        let near = near.iter().map(|outline| outline.borrow().as_slice());
        let all = near.chain(others.iter().map(slice::from_ref));
        for outline in all.clone().chain(all) {
            let (far, normal) = distance(outline, self.place);
            self.free = self.free.min((far - radius).max(0.0));
            if far < radius {
                let (far, normal) = round_corner(outline, self.place, (far, normal));
                let into = dot(self.speed, normal);
                if far >= radius {
                    continue;
                }
                self.place = moved(self.place, normal, radius - far);
                if into < 0.0 {
                    self.speed = match mirrored {
                        Some(speed) => moved(speed, normal, -2.0 * dot(speed, normal)),
                        None => moved(self.speed, normal, -into),
                    };
                    if self.touches[0] != Some(normal) {
                        self.touches = [Some(normal), self.touches[0]];
                    }
                    self.ago = ((radius - far) / -into).min(time);
                }
            }
        }
    }
}

/// Returns the keys ahead and to the right as parts of the way that they lead to, and the share of its highest speed that
/// a character has there. This is the same on the ground and in the air (docs/porting-followup.md, C-008).
fn lead(factors: &Directions, [ahead, right]: [f64; 2]) -> ([f64; 2], f64) {
    let (part, most) = if ahead > 0.0 {
        (factors.ahead_part, 1.0)
    } else if ahead < 0.0 && right != 0.0 {
        (factors.back_part, factors.back_sideways)
    } else if ahead < 0.0 {
        (1.0, factors.back)
    } else if right != 0.0 {
        (1.0, factors.sideways)
    } else {
        (1.0, 1.0)
    };
    let ahead = if right == 0.0 { ahead } else { ahead * part };
    ([ahead, right], most)
}

/// Returns the direction of some keys ahead and to the right, if any is used.
fn way_of([ahead, right]: [f64; 2], directions: [[f64; 2]; 2]) -> Option<[f64; 2]> {
    let length = ahead.hypot(right);
    let way = |axis| (directions[0][axis] * ahead + directions[1][axis] * right) / length;
    (length > 0.0).then(|| [0, 1].map(way))
}

/// Returns a point after a way in a direction.
pub fn moved(point: [f64; 2], direction: [f64; 2], way: f64) -> [f64; 2] {
    [0, 1].map(|axis| point[axis] + direction[axis] * way)
}

/// Returns how far a point is at least from an outline, and the side of it that says so. It is less
/// than 0 inside.
pub fn distance(outline: &[Line], point: [f64; 2]) -> (f64, [f64; 2]) {
    let sides = outline.iter();
    let far = sides.map(|(normal, distance)| (dot(point, *normal) - distance, *normal));
    let farthest = |one: (f64, _), other: (f64, _)| if other.0 > one.0 { other } else { one };
    far.fold((f64::NEG_INFINITY, [0.0; 2]), farthest)
}

/// Returns how far a point is from an outline, and the direction away from it, if it is that far from the line
/// of its farthest side. Next to a corner, the corner is nearer than any side. So a body can slide along a wall
/// that has several parts.
fn round_corner(
    outline: &[Line],
    point: [f64; 2],
    (far, normal): (f64, [f64; 2]),
) -> (f64, [f64; 2]) {
    let foot = moved(point, normal, -far);
    let (beyond, other) = distance(outline, foot);
    let turn = dot(normal, other);
    let along = moved(other, normal, -turn);
    let length = dot(along, along);
    if far <= 0.0 || beyond <= PHYSICS.walking.edge || length <= PHYSICS.walking.edge {
        return (far, normal);
    }
    let corner = moved(foot, along, -beyond / length);
    let way = moved(point, corner, -1.0);
    let far = way[0].hypot(way[1]);
    (far, way.map(|part| part / far))
}

/// Returns how far an outline is from a point in a direction. It is infinite if the way misses it.
pub fn way_to(outline: &[Line], from: [f64; 2], way: [f64; 2]) -> f64 {
    let (mut start, mut end) = (0.0_f64, f64::INFINITY);
    for (normal, distance) in outline {
        let left = distance - dot(from, *normal);
        let speed = dot(way, *normal);
        if speed == 0.0 {
            end = if left < 0.0 { f64::NEG_INFINITY } else { end };
        } else if speed < 0.0 {
            start = start.max(left / speed);
        } else {
            end = end.min(left / speed);
        }
    }
    if start <= end { start } else { f64::INFINITY }
}

/// Returns how far a way leads in a direction of length 1.
pub fn dot(way: [f64; 2], direction: [f64; 2]) -> f64 {
    way[0] * direction[0] + way[1] * direction[1]
}

/// Returns the level directions ahead and to the right of somebody who is turned like this.
pub fn facing(rotation: Rotation) -> [[f64; 2]; 2] {
    let ahead = rotation.apply(Point::new(1.0, 0.0, 0.0));
    directions(
        [ahead.x, ahead.y].map(|part| part * PHYSICS.walking.stride),
        [0.0; 2],
    )
}

/// Returns where the player is, seen from a place, and where the right is then.
pub fn directions(player: [f64; 2], place: [f64; 2]) -> [[f64; 2]; 2] {
    let way = [player[0] - place[0], player[1] - place[1]];
    let length = way[0].hypot(way[1]).max(1.0);
    let [x, y] = way.map(|part| part / length);
    [[x, y], [-y, x]]
}

#[cfg(test)]
mod tests;
