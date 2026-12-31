//! How a bot walks, jumps and flies: the physics that all simulations in a room share.
//!
//! Everything is played frame by frame, with the same rules for speed, friction and gravity that every game
//! of the Unreal Engine has.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::PHYSICS;
use geometry::maths::Maths;
use std::array;
use std::borrow::Borrow;
use std::slice;

use crate::distances::draw;
use crate::ground::Soaring;

use crate::heights::dice::Dice;
use crate::keys::{Key, Place};
use crate::obstacles::{Line, Outline};

use contracts::scenario::profiles::{
    Directions, Draws, Flight, Fuel, Half, Jumps, Movement, Range, Start, Swing, Terrain,
};
use geometry::space::{Point, Rotation};

/// A movement to and fro with its times.
#[derive(Debug, Clone, Copy, PartialEq)]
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

/// Lets a movement go on with a pattern that a bot takes now and that begins its times anew, and in its first direction
/// if that comes back. A pattern that does not move there leads to one of the two halves.
pub fn renew(
    own: &mut Own,
    first: Option<Start>,
    returns: bool,
    usual: bool,
    now: f64,
    dice: &mut Dice,
) {
    if returns {
        own.face(now, begins_back(own, first, usual, dice));
    }
    own.renew(now, dice);
}

/// Tells whether the first direction of a movement is its second half. It is by chance if the pattern has none, and one
/// of the two halves if it does not move there.
pub fn begins_back(own: &Own, first: Option<Start>, usual: bool, dice: &mut Dice) -> bool {
    match first {
        _ if own.swing.is_none() => usual,
        Some(first) => first.half == Half::Back,
        None => dice.roll() < 0.5,
    }
}

/// Returns how long a bot moves there or back.
pub fn time_of(swing: &Swing, is_back: bool) -> Range {
    if is_back { swing.back } else { swing.there }
}

/// What a jump key was used for since it was last up. The key of a new body counts as used on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Used {
    /// Whether it does nothing on the ground.
    pub ground: bool,
    /// Whether it does nothing in the air.
    pub air: bool,
    /// Whether the time is over after which it counts in any case.
    pub counts: bool,
    /// When that time began.
    pub since: f64,
    /// Whether it is the first life of the body, as 0, or a later one, as 1.
    pub life: usize,
}

impl Default for Used {
    fn default() -> Self {
        Self {
            ground: true,
            air: false,
            counts: false,
            since: 0.0,
            life: 0,
        }
    }
}

impl Used {
    /// Tells whether the key makes a character jump, if it can jump where it is. The key may just have been pressed, or
    /// be held.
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
        if now < key.blocked[self.life] {
            return false;
        }
        if !is_held {
            self.release(movement, stands);
        }
        is_held && !(if stands { self.ground } else { self.air })
    }

    /// Counts in any case from a time on, whether it was let go of or not.
    fn count(&mut self, movement: &Movement, now: f64) {
        let is_over = movement
            .jump_key
            .is_some_and(|key| now >= self.since + single(key.counts));
        if is_over && !self.counts {
            (self.counts, self.ground) = (true, false);
        }
    }

    /// Counts as used on the ground in a new life. The time after which it counts in any case only begins anew if that of the last one is over
    /// (0x141073910 in KovaaKs).
    fn begin_again(&mut self, movement: &Movement, now: f64) {
        if self.counts || movement.jump_key.is_none() {
            self.since = now;
        }
        (self.ground, self.counts) = (true, false);
    }

    /// Tells whether the character notices the key now.
    fn listens(&self, movement: &Movement, now: f64) -> bool {
        movement
            .jump_key
            .is_none_or(|key| now >= key.blocked[self.life])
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
            .map(|key| [key.blocked[self.life], self.since + key.counts]);
        let left = times.unwrap_or_default().map(|time| time - now);
        left.into_iter()
            .filter(|left| *left > PHYSICS.heights.soon)
            .fold(f64::INFINITY, f64::min)
    }
}

/// How high a bot is, and how it moves up and down.
#[derive(Debug, Clone, PartialEq)]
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
    /// The speed of its next jump from the ground, once that is known.
    ahead: Option<f64>,
    /// Its jump key.
    pub key: Key,
    /// Whether a player has just pressed it.
    pressed: bool,
    /// What its jump key was used for.
    used: Used,
    /// Whether it holds its crouch key.
    pub stoops: bool,
    /// Whether that key has stopped its jump key, which it still holds.
    refused: bool,
    /// Whether it crouches.
    pub is_low: bool,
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
    /// Time in the last frame after which a jump was at its highest point, if it got there in it.
    pub peak: Option<f64>,
    /// Time in the last frame after which it reached the floor, if it fell on it.
    pub landed: Option<f64>,
    /// The direction out of the floor below it.
    pub out: [f64; 3],
    /// Its speed up when it last reached a floor.
    met: f64,
    /// Its speed up in the last frame before a floor or a ceiling stopped it.
    pub wanted: f64,
    /// Share of its acceleration that it had in the air in the last frame, if its jetpack was on.
    pub control: Option<f64>,
    /// How much a jump in the air turned its speed to the way of its keys in the last frame, if it made one.
    pub turn: Option<f64>,
    /// The speed up that something gives it in its next frame, and how much of that speed leads away from the floor.
    pub thrown: Option<[f64; 2]>,
    /// The speed up that pushes add to its own in its next frame.
    pub urged: f64,
    /// The same of its jetpack, which lifts it off the ground as soon as it is stronger than gravity (0x14106c440 and 0x142b2dc20 in KovaaKs).
    pub thrust: f64,
    /// Time of a frame in seconds.
    pub frame: f64,
}

/// How a body moves in the air or on the ground during a frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stance {
    /// Whether it stands.
    pub stands: bool,
    /// Time after which a jump was at its highest point, if it got there in the frame.
    pub peak: Option<f64>,
    /// Time after which it reached the floor, if it fell on it in the frame.
    pub landed: Option<f64>,
    /// The direction out of the floor that it reached, and its speed up then.
    pub met: ([f64; 3], f64),
    /// Share of its acceleration that it has in the air, if its jetpack is on.
    pub control: Option<f64>,
    /// How much a jump in the air turns its speed to the way of its keys, if it makes one.
    pub turn: Option<f64>,
}

impl From<bool> for Stance {
    /// Returns that of a body that stands or not.
    fn from(stands: bool) -> Self {
        Self {
            stands,
            ..Self::default()
        }
    }
}

impl From<&Climb> for Stance {
    /// Returns that of a body that has just moved up or down.
    fn from(climb: &Climb) -> Self {
        Self {
            stands: climb.stands,
            peak: climb.peak,
            landed: climb.landed,
            met: (climb.out, climb.met),
            control: climb.control,
            turn: climb.turn,
        }
    }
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
            ahead: None,
            key: Key::default(),
            pressed: false,
            used: Used::default(),
            stoops: false,
            refused: false,
            is_low: false,
            jumped: f64::NEG_INFINITY,
            tank: Tank::default(),
            upward: Own::new(upward, None, dice),
            lifts: None,
            led: (0.0, 0.0),
            peak: None,
            landed: None,
            out: [0.0, 0.0, 1.0],
            met: 0.0,
            wanted: 0.0,
            control: None,
            turn: None,
            thrown: None,
            urged: 0.0,
            thrust: 0.0,
            frame: PHYSICS.clock.frame,
        }
    }

    /// Gives it frames of another length.
    pub fn with_frame(self, frame: f64) -> Self {
        Self { frame, ..self }
    }

    /// Tells it that it has lived before.
    pub fn come_back(&mut self) {
        self.used.life = 1;
    }

    /// Begins its first life at a time, from which on the time goes after which its jump key counts in any case.
    pub fn begin_first(&mut self, now: f64) {
        self.used = Used {
            since: now,
            ..Used::default()
        };
    }

    /// Lets its jump key count in any case if the time for that is over, which a timer after its keys tells in KovaaKs (0x141073910).
    pub fn count(&mut self, movement: &Movement, now: f64) {
        self.used.count(movement, now);
    }

    /// Draws the speed of its next jump from the ground, which KovaaKs does as it jumps and as it becomes another character. That always uses up
    /// one number, also if there is only one speed (0x141045c40, called by 0x14106e900 and 0x1410717e0).
    pub fn draw_jump(&mut self, movement: &Movement, dice: &mut Dice) {
        let Range { min, max } = movement.jump_speed;
        self.ahead = Some(dice.span([min, max]));
    }

    /// Has this speed for its next jump from the ground, before it has drawn any.
    pub fn begin_jumps(&mut self, speed: f64) {
        self.ahead = Some(speed);
    }

    /// Begins another life of the same character. It keeps the jumps that it had left in the air, the speed of its next jump, and for how long
    /// its keys have led it up or down. Its jetpack has all of its fuel again but does not work any sooner (docs/porting-followup.md, C-107).
    pub fn begin_again(&mut self, movement: &Movement, now: f64) {
        self.come_back();
        self.used.begin_again(movement, now);
        (self.height, self.speed, self.wanted) = (0.0, 0.0, 0.0);
        (self.stands, self.refused) = (false, false);
        self.drive = Drive::default();
        self.tank.missing = 0.0;
    }

    /// Lets it press its jump key between two frames, and returns the speed up with which it jumps by that in its next one.
    pub fn leap(&mut self, movement: &Movement, now: f64, dice: &mut Dice) -> Option<f64> {
        self.key.is_down = true;
        self.spring(movement, now, dice)
    }

    /// Lets it use its jump key after a frame, and returns the speed up with which it jumps by that in its next one. Until then, it stays
    /// as it is. A jump in the air also says how much it turns its speed (0x14106c810 in KovaaKs).
    pub fn spring(&mut self, movement: &Movement, now: f64, dice: &mut Dice) -> Option<f64> {
        let is_pressed = std::mem::take(&mut self.pressed);
        let (speed, stands) = (self.speed, self.stands);
        self.jump(movement, is_pressed, now, dice).then(|| {
            self.stands = stands;
            std::mem::replace(&mut self.speed, speed)
        })
    }

    /// Lets its jetpack push it in its next frame, after its keys have done what they do in one of its game with this length, begin and end
    /// (0x14106c440 in KovaaKs).
    pub fn jet(&mut self, movement: &Movement, frame: f64, [begin, now]: [f64; 2]) {
        let Some(jetpack) = movement.jetpack else {
            return;
        };
        let is_stopped = self.stoops && movement.crouch.stops_jumps;
        let is_wanted = self.key.is_down && !is_stopped && movement.flight.is_none();
        let is_wanted = is_wanted && begin >= self.tank.ready;
        let is_on = self
            .tank
            .pass(jetpack.fuel, [is_wanted, self.stands], now, frame);
        self.control = is_on.then_some(jetpack.air_control);
        if is_on && self.speed < jetpack.speed {
            self.thrust += jetpack.acceleration * frame;
        }
    }

    /// Notices that its jump key is up in a frame in which it does not move.
    pub fn release(&mut self, movement: &Movement) {
        self.key.is_down = false;
        self.used.release(movement, self.stands);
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
        let lift = pushes.unwrap_or_default();
        (self.control, self.turn) = (None, None);
        let stood = self.stands;
        let mut has_jumped = false;
        if movement.flight.is_none() {
            self.count(movement, now);
            let is_pressed = self.press(movement, jumps, now, dice);
            has_jumped = self.jump(movement, is_pressed, now, dice);
        }
        self.bow(movement, stood);
        let lifted = |climb: &mut Self, is_thrown: bool| {
            if movement.flight.is_some() {
                return lift;
            }
            let burnt = climb.burn(movement, stood, now);
            if has_jumped || is_thrown {
                0.0
            } else {
                lift + burnt
            }
        };
        self.rise(movement, stood, lifted, [low, high], now, dice);
    }

    /// Moves it for a frame, as far down and up as it can get, after its keys have done what they do. It may have stood before that.
    /// Something may lift it with an acceleration, once it is known whether something has thrown it.
    pub fn rise(
        &mut self,
        movement: &Movement,
        stood: bool,
        lifted: impl FnOnce(&mut Self, bool) -> f64,
        [low, high]: [f64; 2],
        now: f64,
        dice: &mut Dice,
    ) {
        let frame = self.frame;
        self.drive = Drive::none(self.speed);
        (self.peak, self.landed) = (None, None);
        self.heave(movement);
        let is_thrown = self.take_off();
        let lift = lifted(self, is_thrown);
        let before = if let Some(flight) = movement.flight {
            self.stands &= lift <= flight.pull;
            self.speed += lift * frame;
            self.fly(&flight, now, dice)
        } else {
            let before = self.fall(movement, lift);
            self.peak = self.peak_after(Some(before));
            if stood {
                self.left = movement.air_jumps.map_or(0, |jumps| jumps.count);
            }
            Some(before)
        };
        let speed = before.map_or(self.speed, |before| before.midpoint(self.speed));
        self.landed = before.and_then(|before| self.time_to_land(before, speed * frame, low));
        self.travel(movement, speed * frame, [low, high]);
    }

    /// Returns the time after which it reaches a floor in a frame in which it falls some way, if it does. The highest point of a
    /// jump divides the way in two.
    fn time_to_land(&self, before: f64, way: f64, low: f64) -> Option<f64> {
        let since = self.peak.unwrap_or_default();
        let risen = before * since / 2.0;
        let (left, down) = (self.height + risen - low, risen - way);
        let is_down = !self.stands && left <= down && down > 0.0;
        is_down.then(|| since + (left / down).max(0.0) * (self.frame - since))
    }

    /// Returns the time after which a jump that began the frame with a speed was at its highest point, if that is in it.
    fn peak_after(&self, before: Option<f64>) -> Option<f64> {
        let before = before.filter(|before| *before > 0.0 && self.speed <= 0.0)?;
        let time = before / (before - self.speed) * self.frame;
        (PHYSICS.walking.soonest_peak..self.frame)
            .contains(&time)
            .then_some(time)
    }

    /// Moves it some way up or down, until a floor or a ceiling stops it.
    pub fn travel(&mut self, movement: &Movement, way: f64, [low, high]: [f64; 2]) {
        self.wanted = self.speed;
        let height = self.height + way;
        self.height = height.clamp(low, high);
        if height <= low {
            self.met = self.speed;
            self.speed = 0.0;
            self.drive = Drive::none(self.speed);
            self.stands = movement.flight.is_none_or(|flight| flight.falls());
            self.stand([low, high]);
            self.left = movement.air_jumps.map_or(0, |jumps| jumps.count);
        } else if height >= high {
            let back = if movement.bounces { -self.speed } else { 0.0 };
            self.speed = self.speed.min(back);
            self.drive = Drive::none(self.speed);
        }
    }

    /// Lifts it as far above the floor as it walks there, if it stands and has the room.
    pub fn stand(&mut self, [low, high]: [f64; 2]) {
        let [least, most] = PHYSICS.walking.above_floor;
        if self.stands && !(least..=most).contains(&(self.height - low)) {
            self.height = (low + least.midpoint(most)).min(high.max(low));
        }
    }

    /// Lets it decide about its keys for up and down, and returns where they lead: 1 for up, -1 for down and 0 for neither.
    pub fn lead(&mut self, now: f64, dice: &mut Dice) -> f64 {
        self.upward.pass(now, dice);
        self.way(now)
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

    /// Gets the jumps in the air back that it has on the ground.
    pub fn refill(&mut self, movement: &Movement) {
        self.left = movement.air_jumps.map_or(0, |jumps| jumps.count);
    }

    /// Changes its speed for some time while it flies by its keys for up and down, and tells whether gravity pulls it down after that, and whether
    /// it leaves the ground (0x14106c810, 0x141060b10 and 0x1410620e0 in KovaaKs).
    pub fn wing(&mut self, flight: &Flight, time: f64, now: f64, dice: &mut Dice) -> [bool; 2] {
        let way = self.lead(now, dice);
        let leaves = self.stands && way > 0.0;
        self.stands &= way <= 0.0;
        self.led = (way, self.led_for(way) + time);
        self.steer(flight, way, time);
        [way == 0.0 || flight.restarts, leaves]
    }

    /// Changes its speed while it flies. Returns the one from which gravity changed it, if it falls by the rules of the engine.
    fn fly(&mut self, flight: &Flight, now: f64, dice: &mut Dice) -> Option<f64> {
        let [is_pulled, leaves] = self.wing(flight, self.frame, now, dice);
        if leaves && flight.restarts {
            self.speed = flight.start;
        }
        if self.stands {
            self.speed = 0.0;
            self.drive = Drive::none(self.speed);
            return None;
        }
        let before = flight.falls().then_some(self.speed);
        if is_pulled {
            self.sink(flight.pull);
        }
        before.inspect(|_| self.peak = self.peak_after(before))
    }

    /// Changes its speed by its keys for up and down for some time.
    fn steer(&mut self, flight: &Flight, way: f64, frame: f64) {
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
        self.speed *= 1.0 - (friction * frame).min(1.0);
        self.drive = Drive::none(self.speed);
        if way == 0.0 && flight.stopping.is_some() {
            return;
        }
        if flight.restarts {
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

    /// Lets it fall for a frame while it flies.
    fn sink(&mut self, pull: f64) {
        if pull == 0.0 {
            return;
        }
        let most = PHYSICS.heights.fastest_fall;
        self.drive.gain = -pull * self.frame;
        self.drive.most = most.max(self.speed.abs());
        self.speed = (self.speed + self.drive.gain).max(-self.drive.most);
    }

    /// Lets a player hold the jump key or not.
    pub fn hold(&mut self, is_held: bool) {
        let is_pressed = is_held && !self.key.is_down;
        (self.key.is_down, self.pressed) = (is_held, is_pressed);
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
            return std::mem::take(&mut self.pressed);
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
        self.stands &= speed <= movement.gravity * self.frame;
        self.speed = if self.stands { 0.0 } else { speed };
    }

    /// Gets the speed that pushes and its jetpack have added since the last frame. Pushes only lift it off a floor if those of this frame together
    /// are stronger than gravity is in a certain time, and its jetpack does if it is stronger than gravity in this frame. Nothing of a push that
    /// is weaker is left for the next frame (0x1410410f0, 0x142b2dc20 and 0x1410422a0 in KovaaKs, docs/porting-followup.md, C-009).
    pub fn heave(&mut self, movement: &Movement) {
        let (push, thrust) = (
            std::mem::take(&mut self.urged),
            std::mem::take(&mut self.thrust),
        );
        if !self.stands {
            self.speed += push + thrust;
            return;
        }
        let up = push.max(0.0);
        let rest = push - up + thrust;
        let [time, least] = PHYSICS.walking.lifts;
        let is_lifted = rest != 0.0 && rest - movement.gravity * self.frame > least;
        if is_lifted || movement.gravity.max(0.0) * self.frame.max(time) + least < up {
            self.stands = false;
            self.speed += push + thrust;
        }
    }

    /// Gets the speed that something gives it, after it has jumped with its own (0x142b3c470 and 0x141042fa0 in KovaaKs), and tells
    /// whether there is one.
    pub fn take_off(&mut self) -> bool {
        let thrown = self.thrown.take();
        if let Some([speed, away]) = thrown {
            self.launch(speed, away);
        }
        thrown.is_some()
    }

    /// Gives it a speed up instead of its own, of which some leads away from the floor. It stays there if none does.
    pub fn launch(&mut self, speed: f64, away: f64) {
        self.stands &= away < PHYSICS.walking.leaves;
        self.speed = if self.stands { 0.0 } else { speed };
    }

    /// Lets it jump from the ground or in the air, and tells whether it does.
    fn jump(&mut self, movement: &Movement, is_pressed: bool, now: f64, dice: &mut Dice) -> bool {
        if !movement.can_jump {
            return false;
        }
        let key = [is_pressed, self.key.is_down];
        let works = self.used.works(movement, key, self.stands, now);
        if self.used.listens(movement, now) && self.is_refused(movement) || !works {
            return false;
        }
        if self.stands {
            self.speed = self.next_jump(movement, dice);
            (self.stands, self.ahead) = (false, None);
        } else if let Some(jumps) = movement.air_jumps
            && self.left > 0
        {
            self.speed = jumps.speed;
            self.left -= 1;
            self.turn = Some(jumps.turn);
        } else {
            return false;
        }
        self.jumped = now;
        if let Some(jetpack) = movement.jetpack {
            self.tank.ready = now + jetpack.delay;
        }
        self.used.jump(movement);
        true
    }

    /// Returns the speed of its next jump from the ground, which is known ever since the last one (0x141045c40 in KovaaKs).
    pub fn next_jump(&mut self, movement: &Movement, dice: &mut Dice) -> f64 {
        *self
            .ahead
            .get_or_insert_with(|| dice.within(movement.jump_speed))
    }

    /// Tells whether its crouch key stops its jump key now. After that, it stands until it lets its jump key go, or has no jump
    /// left.
    fn is_refused(&mut self, movement: &Movement) -> bool {
        let can_jump = self.stands || self.left > 0;
        let is_stopped = self.stoops && movement.crouch.stops_jumps;
        self.refused = self.key.is_down && can_jump && (is_stopped || self.refused);
        self.refused && is_stopped
    }

    /// Lets it crouch or stand up. It may have stood before it jumped now.
    pub fn bow(&mut self, movement: &Movement, stood: bool) {
        let can_crouch = stood || !movement.crouch.only_on_ground;
        self.is_low = self.stoops && can_crouch && !self.refused && !movement.crouch.is_idle;
    }

    /// Lets it use its jetpack, and returns the acceleration upwards that this gives it. It may have stood before it jumped now.
    fn burn(&mut self, movement: &Movement, stood: bool, now: f64) -> f64 {
        let Some(jetpack) = movement.jetpack else {
            return 0.0;
        };
        let is_stopped = self.stoops && movement.crouch.stops_jumps;
        let is_wanted = self.key.is_down && !is_stopped && now >= self.tank.ready;
        let is_on = self
            .tank
            .pass(jetpack.fuel, [is_wanted, stood], now, self.frame);
        self.control = is_on.then_some(jetpack.air_control);
        if is_on && self.speed < jetpack.speed {
            jetpack.acceleration
        } else {
            0.0
        }
    }

    /// Lets it fall, after something has lifted it with an acceleration. Returns the speed from which gravity changed it.
    fn fall(&mut self, movement: &Movement, up: f64) -> f64 {
        let pull = movement.gravity;
        self.stands &= up <= pull;
        if self.stands {
            return self.speed;
        }
        let most = PHYSICS.heights.fastest_fall;
        let fastest = movement.fall_speed.unwrap_or(most).min(most);
        let lifted = self.speed + up * self.frame;
        self.drive = Drive {
            from: self.speed,
            gain: (up - pull) * self.frame,
            most: fastest.max(self.speed),
        };
        self.speed = (lifted - pull * self.frame).max(-fastest);
        lifted
    }
}

/// What a jetpack has used of its fuel.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tank {
    /// How much of it is missing.
    missing: f64,
    /// When the jetpack works again after a jump, or after it ran dry. Only what happened last counts.
    ready: f64,
}

impl Default for Tank {
    /// Returns a full one that works at once.
    fn default() -> Self {
        Self {
            missing: 0.0,
            ready: f64::NEG_INFINITY,
        }
    }
}

/// Returns the nearest number of 32 bits, as KovaaKs has after each step.
fn single(value: f64) -> f64 {
    f64::from(value as f32)
}

impl Tank {
    /// Lets a frame pass in which a body wants to use its jetpack or not, and stands or not. Tells whether the jetpack is on.
    fn pass(
        &mut self,
        fuel: Option<Fuel>,
        [is_wanted, stands]: [bool; 2],
        now: f64,
        frame: f64,
    ) -> bool {
        let Some(fuel) = fuel else {
            return is_wanted;
        };
        let (is_on, size) = (is_wanted && self.missing <= fuel.size, single(fuel.size));
        let left = size - self.missing;
        if is_on {
            self.missing = size - single(left - frame);
        } else if stands || fuel.refills_in_air {
            let most = fuel.size + fuel.deepest;
            let more = single(single(fuel.refill) * frame);
            self.missing = (size - single(left + more)).min(most).max(0.0);
        }
        if is_on && self.missing >= fuel.size {
            (self.missing, self.ready) = (fuel.size + fuel.debt, now + fuel.block);
        }
        is_on
    }
}

/// What made something faster over a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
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

/// What changes the speed of a body that uses its keys, or none (docs/porting-followup.md, C-104).
#[derive(Debug, Clone, Copy, Default)]
pub struct Grip {
    /// Share of its speed that friction turns to the way of its keys in a second.
    pub friction: f64,
    /// Share of its speed that it loses in a second while it brakes.
    pub braking: f64,
    /// Speed that it loses in a second besides that.
    pub deceleration: f64,
    /// Speed that it gains in a second by its keys.
    pub acceleration: f64,
    /// Highest speed that it gains by them.
    pub most: f64,
    /// The same for keys that lead all along the way that counts, by which older games let it gain some.
    pub full: f64,
    /// Whether what is around it takes as much of its speed as friction turns, whatever its keys do.
    pub is_fluid: bool,
    /// What the rules of older games add.
    pub terrain: Terrain,
    /// Speed below which these rules take the loss of another speed, and that speed.
    pub slow: [f64; 2],
    /// Whether its keys can make it faster than the highest speed.
    pub is_free: bool,
}

impl Grip {
    /// Tells whether a speed is so high that a body brakes although it uses its keys.
    fn is_too_fast(&self, speed: f64) -> bool {
        speed * speed > self.most * self.most * PHYSICS.walking.too_fast
    }

    /// Returns a speed after a frame in which keys lead some way, or none, and what they did to it. The way is shorter than 1 if only a part of
    /// them counts (0x141041340).
    pub fn change<const N: usize>(
        &self,
        old: [f64; N],
        way: Option<[f64; N]>,
        frame: f64,
    ) -> ([f64; N], Drive<[f64; N]>)
    where
        [f64; N]: Default,
    {
        let old = Speed::new(old);
        let is_too_fast = self.is_too_fast(old.length);
        let slowed = self.slowed(old, way.is_none() || is_too_fast, frame);
        let turned = match way {
            Some(way) if is_too_fast => self.back_to_most(old, self.rested(slowed), way),
            Some(way) => self.turned(slowed, way, frame),
            None => self.rested(slowed),
        };
        let share = if self.is_fluid {
            1.0 - (self.friction * frame).min(1.0)
        } else {
            1.0
        };
        let from = turned.map(|part| part * share);
        way.map_or_else(
            || (from, Drive::none(from)),
            |way| self.sped(slowed.or(from), way, frame),
        )
    }

    /// Returns a speed after what takes it away for a frame, which only brakes if that is wanted.
    fn slowed<const N: usize>(&self, old: Speed<N>, brakes: bool, frame: f64) -> Speed<N> {
        let has_any = self.braking != 0.0 || self.deceleration != 0.0 || self.terrain.loss != 0.0;
        let (mut speed, mut left) = (old, frame);
        while has_any && left >= PHYSICS.walking.shortest && old.length > 0.0 {
            let time = self.part_of(left);
            left -= time;
            let own = speed.length;
            let like = if own < self.slow[0] {
                self.slow[1]
            } else {
                own
            };
            let braked = if brakes {
                own * self.braking + self.deceleration
            } else {
                0.0
            };
            speed = speed.or(without(speed, (braked + like * self.terrain.loss) * time));
        }
        speed
    }

    /// Returns how much of a time the next step of a body that brakes takes.
    fn part_of(&self, left: f64) -> f64 {
        let step = PHYSICS.walking.braking_step;
        if left > step && self.braking != 0.0 {
            step.min(left / 2.0)
        } else {
            left
        }
    }

    /// Returns a speed of a body that brakes, which is none at all if it is slow enough.
    fn rested<const N: usize>(&self, speed: Speed<N>) -> [f64; N] {
        let least = if self.deceleration != 0.0 {
            PHYSICS.walking.stops
        } else {
            PHYSICS.walking.nothing
        };
        if speed.length <= least {
            [0.0; N]
        } else {
            speed.parts
        }
    }

    /// Returns a speed that has braked, but not below the highest one if the keys lead on.
    fn back_to_most<const N: usize>(
        &self,
        old: Speed<N>,
        speed: [f64; N],
        way: [f64; N],
    ) -> [f64; N] {
        if old.or(speed).length < self.most && self.acceleration * along(old.parts, way) > 0.0 {
            let factor = self.most / old.length;
            old.parts.map(|part| part * factor)
        } else {
            speed
        }
    }

    /// Returns a speed that friction has turned to a way for a frame.
    fn turned<const N: usize>(&self, speed: Speed<N>, way: [f64; N], frame: f64) -> [f64; N] {
        let share = (self.friction * frame).min(1.0);
        let Speed {
            parts: speed,
            length: whole,
        } = speed;
        array::from_fn(|axis| speed[axis] - (speed[axis] - way[axis] * whole) * share)
    }

    /// Returns a speed that keys have made faster along a way for a frame, and what they did to it.
    fn sped<const N: usize>(
        &self,
        from: Speed<N>,
        way: [f64; N],
        frame: f64,
    ) -> ([f64; N], Drive<[f64; N]>) {
        let Speed {
            parts: from,
            length: whole,
        } = from;
        let most = match (self.is_free, self.is_too_fast(whole)) {
            (true, _) => f64::INFINITY,
            (false, true) => whole,
            (false, false) => self.most,
        };
        let missing = (self.full - along(from, way)).max(0.0);
        let extra = missing.min(self.full * self.terrain.gain * frame);
        let gain = way.map(|part| part * (self.acceleration * frame + extra));
        let sped: [f64; N] = array::from_fn(|axis| from[axis] + gain[axis]);
        let total = if self.is_free { 0.0 } else { length(sped) };
        let speed = if total > most {
            sped.map(|part| part * most / total)
        } else {
            sped
        };
        (speed, Drive { from, gain, most })
    }
}

/// A speed with its length, which takes longer to find out than most of what is done with it.
#[derive(Debug, Clone, Copy)]
struct Speed<const N: usize> {
    /// Its parts along the axes.
    parts: [f64; N],
    /// Its length.
    length: f64,
}

impl<const N: usize> Speed<N> {
    /// Returns one with some parts.
    fn new(parts: [f64; N]) -> Self {
        Self {
            parts,
            length: length(parts),
        }
    }

    /// Returns one with other parts, whose length is only new if they are.
    fn or(self, parts: [f64; N]) -> Self {
        if parts == self.parts {
            Self { parts, ..self }
        } else {
            Self::new(parts)
        }
    }
}

/// Returns a speed that has lost something, but not more than it was.
fn without<const N: usize>(speed: Speed<N>, lost: f64) -> [f64; N] {
    let Speed {
        parts: speed,
        length: whole,
    } = speed;
    let share = if whole > 0.0 {
        (whole - lost).max(0.0) / whole
    } else {
        0.0
    };
    speed.map(|part| part * share)
}

/// Returns how far a way leads in a direction of length 1.
fn along<const N: usize>(way: [f64; N], direction: [f64; N]) -> f64 {
    way.iter()
        .zip(direction)
        .map(|(way, direction)| way * direction)
        .sum()
}

/// Returns into how many steps a body divides its way in a frame, so that none is longer than this. Nearly always, its way is shorter even around a corner, and then
/// nobody has to know how long it is.
fn steps(speed: [f64; 2], frame: f64, longest: f64) -> f64 {
    let around = (speed[0].abs() + speed[1].abs()) * frame;
    if around < longest / 2.0 {
        return 1.0;
    }
    let way = speed[0].hypotenuse(speed[1]) * frame;
    (way / longest).ceil().max(1.0)
}

/// Returns the length of a speed.
fn length<const N: usize>(speed: [f64; N]) -> f64 {
    speed.into_iter().fold(0.0, f64::hypotenuse)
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
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    /// Where it is.
    pub place: [f64; 2],
    /// Its speed.
    pub speed: [f64; 2],
    /// Its speed in the last frame before walls changed it.
    pub wanted: [f64; 2],
    /// What its keys did to its speed in the last frame.
    pub drive: Drive<[f64; 2]>,
    /// The directions away from the last two walls that it has just moved against, which are two in a corner.
    pub touches: [Option<[f64; 2]>; 2],
    /// How long ago it began to touch the last one, up to a frame.
    pub ago: f64,
    /// Which share of its highest speed its last keys allow.
    pub share: f64,
    /// Which share of its acceleration and of its highest speed its keys have because they do not all lead along the ground (0x1429f80e0, 0x142a065a0
    /// and 0x1429f7220 of Aimbeast).
    pub press: f64,
    /// How long the way of its keys is, if a part of that does not count (+0xb98 of KovaaKs).
    pub part: f64,
    /// How many times its highest speed it may have, whatever its keys are.
    pub haste: f64,
    /// Shortest way that its surface can have to anything solid. It is never longer than what is known
    /// about what is near.
    pub free: f64,
    /// The highest speed that it has taken for its keys, and whether it was faster then, if it only takes that from time to time.
    most: Option<(f64, bool)>,
    /// Time until it takes that again.
    left: f64,
    /// Whether it stood at the end of the last frame.
    stood: bool,
    /// Share of its speed that a landing has left, and for how long that lasts.
    stumbles: Option<(f64, f64)>,
    /// Time of a frame in seconds.
    pub frame: f64,
}

impl Body {
    /// Puts a body somewhere, where it stands still.
    pub fn new(place: [f64; 2]) -> Self {
        Self {
            place,
            speed: [0.0; 2],
            wanted: [0.0; 2],
            drive: Drive::default(),
            touches: [None; 2],
            ago: 0.0,
            share: 1.0,
            press: 1.0,
            part: 1.0,
            haste: 1.0,
            free: 0.0,
            most: None,
            left: 0.0,
            stood: false,
            stumbles: None,
            frame: PHYSICS.clock.frame,
        }
    }

    /// Gives it frames of another length.
    pub fn with_frame(self, frame: f64) -> Self {
        Self { frame, ..self }
    }

    /// Returns which part of its highest speed the keys reach, if a part of their way does not count. Almost nothing is nothing (0x1410423e0 of KovaaKs).
    fn pressed(&self) -> f64 {
        let least = PHYSICS.walking.whole;
        if (self.part - 1.0).abs() <= least {
            1.0
        } else if self.part > least {
            self.part
        } else {
            0.0
        }
    }

    /// Lets others push it for a frame, with a mean acceleration.
    pub fn push(&mut self, acceleration: [f64; 2]) {
        self.speed = moved(self.speed, acceleration, self.frame);
    }

    /// Moves it for a frame by its keys, which are parts of the directions ahead and to the right. What is
    /// solid stops it, or throws it back if it does not stand and bounces.
    pub fn go(
        &mut self,
        movement: &Movement,
        keys: [f64; 2],
        directions: [[f64; 2]; 2],
        stance: impl Into<Stance>,
        walls: Walls<impl Borrow<Outline>>,
    ) {
        let stance = stance.into();
        self.share = lead(&movement.directions, keys).1 * self.haste;
        if let Some(turn) = stance.turn {
            self.redirect(movement, way_of(keys, directions), turn);
        }
        let before = self.speed;
        self.drive = Drive::none(before);
        if !movement.is_mobile() && before == [0.0; 2] {
            self.stood = stance.stands;
            return;
        }
        let is_falling = !stance.stands || stance.landed.is_some();
        let mirrored = (movement.bounces && is_falling).then_some(before);
        let frame = self.frame;
        if !is_falling {
            self.drive(movement, keys, directions, frame);
            self.step(&walls, mirrored, self.speed, frame);
        } else if movement.flight.is_some_and(|flight| !flight.falls()) {
            self.glide(movement, keys, directions, frame);
            self.step(&walls, mirrored, self.speed, frame);
        } else {
            let led = lead(&movement.directions, keys).0;
            let mean = self.falls(movement, led, directions, stance);
            self.step(&walls, mirrored, mean, stance.landed.unwrap_or(frame));
            if self.speed[0].hypotenuse(self.speed[1]).whole_power(2) <= PHYSICS.walking.at_rest {
                self.speed = [0.0; 2];
            }
            if stance.landed.is_some() && movement.rules.keeps_fall {
                self.graze(stance.met);
            }
            let left = stance.landed.map_or(0.0, |landed| frame - landed);
            if left >= PHYSICS.walking.shortest && !movement.rules.skips_landing {
                let touches = self.touches;
                self.drive(movement, keys, directions, left);
                self.step(&walls, None, self.speed, left);
                if self.touches[0].is_none() {
                    self.touches = touches;
                }
            }
        }
        self.stumble(movement, stance);
        self.choose(movement);
    }

    /// Turns its speed to the way of its keys by a part, as a jump in the air does. The keys are parts of the directions ahead and to
    /// the right.
    pub fn turn_to(
        &mut self,
        movement: &Movement,
        keys: [f64; 2],
        directions: [[f64; 2]; 2],
        part: f64,
    ) {
        self.redirect(movement, way_of(keys, directions), part);
    }

    /// Turns its speed to the way of its keys by a part, as a jump in the air does. Without a key, that slows it down.
    fn redirect(&mut self, movement: &Movement, way: Option<[f64; 2]>, part: f64) {
        let most = self.most(movement);
        let wanted = way.unwrap_or_default().map(|axis| axis * most);
        self.speed = [0, 1].map(|axis| self.speed[axis] + (wanted[axis] - self.speed[axis]) * part);
    }

    /// Returns the highest speed that it has now, and whether it is faster.
    fn chosen(&self, movement: &Movement) -> (f64, bool) {
        let most = self.share * movement.speed;
        if movement.pace > 0.0 {
            self.most.unwrap_or((movement.speed, false))
        } else {
            (most, self.speed[0].hypotenuse(self.speed[1]) > most)
        }
    }

    /// Returns the highest speed that it has now.
    pub fn most(&self, movement: &Movement) -> f64 {
        self.chosen(movement).0
    }

    /// Tells whether the friction of the air counts, which it only does above its highest speed if it does not count always.
    fn is_dragged(&self, movement: &Movement) -> bool {
        let is_always = movement.rules.drags.unwrap_or_else(|| movement.floats());
        is_always || self.chosen(movement).1
    }

    /// Tells whether it takes the highest speed for its keys at the end of the next frame.
    pub fn is_choosing(&self, movement: &Movement) -> bool {
        movement.pace <= 0.0 || self.left < self.frame
    }

    /// Lets it take the highest speed for its keys when it is time for that.
    fn choose(&mut self, movement: &Movement) {
        if movement.pace <= 0.0 {
            return;
        }
        self.left -= self.frame;
        if self.left < 0.0 {
            self.left = self.left.rem_euclid(movement.pace);
            self.take_most(movement);
        }
    }

    /// Lets somebody else tell it when it takes the highest speed for its keys.
    pub fn wait_for_most(&mut self) {
        self.left = f64::INFINITY;
    }

    /// Takes the highest speed for these keys now, which are parts of the directions ahead and to the right (0x141072160 in KovaaKs).
    pub fn take_most_for(&mut self, movement: &Movement, keys: [f64; 2]) {
        self.share = lead(&movement.directions, keys).1 * self.haste;
        self.take_most(movement);
    }

    /// Takes the highest speed for its last keys. The game compares the squares, so one below 0 counts like one above it.
    fn take_most(&mut self, movement: &Movement) {
        let slow = self.stumbles.map_or(1.0, |(share, _)| share);
        let most = self.share * movement.speed * slow;
        let speed = self.speed[0].hypotenuse(self.speed[1]);
        self.most = Some((most, speed > most.abs()));
    }

    /// Makes it slower for a time if it hits something in a frame in which it gets on the ground or leaves it.
    fn stumble(&mut self, movement: &Movement, stance: Stance) {
        let hits = stance.landed.is_some() || self.touches[0].is_some();
        self.trip(movement, hits, stance.stands);
    }

    /// Makes it slower for a time if it hits something in a frame in which that changes whether it stands.
    fn trip(&mut self, movement: &Movement, hits: bool, stands: bool) {
        let has_turned = std::mem::replace(&mut self.stood, stands) != stands;
        self.recover(movement, hits && has_turned);
    }

    /// Lets the time of a frame pass in which it is slower, and makes it slower anew if a hit does that now.
    fn recover(&mut self, movement: &Movement, is_shaken: bool) {
        let stumbles = self
            .stumbles
            .map(|(share, left)| (share, left - self.frame));
        self.stumbles = stumbles.filter(|(_, left)| *left >= 0.0);
        if is_shaken {
            self.be_hit(movement);
        }
    }

    /// Gets slower for a time because of a hit with which it got on the ground or left it (0x14106fd70 in KovaaKs).
    pub fn be_hit(&mut self, movement: &Movement) {
        let stumble = movement.stumble.filter(|stumble| stumble.time >= 0.0);
        if let Some(stumble) = stumble {
            self.stumbles = Some((stumble.share, stumble.time));
        }
    }

    /// Changes its speed for a frame in which it falls, and returns the mean one with which it gets on. That is the mean of the
    /// one before and the one after, and the highest point of a jump divides the frame in two.
    fn falls(
        &mut self,
        movement: &Movement,
        keys: [f64; 2],
        directions: [[f64; 2]; 2],
        stance: Stance,
    ) -> [f64; 2] {
        let before = self.speed;
        let control = stance.control.unwrap_or(movement.air_control);
        self.sway(movement, control, way_of(keys, directions), self.frame);
        let Some(peak) = stance.peak else {
            return self.mean(movement, before);
        };
        let share = peak / self.frame;
        let drive = self.drive;
        self.speed = [0, 1].map(|axis| before[axis] + (self.speed[axis] - before[axis]) * share);
        let there = self.mean(movement, before);
        let middle = self.speed;
        self.sway(
            movement,
            control,
            way_of(keys, directions),
            self.frame - peak,
        );
        let back = self.mean(movement, middle);
        self.drive = drive;
        [0, 1].map(|axis| there[axis] * share + back[axis] * (1.0 - share))
    }

    /// Returns the speed with which it gets on while it falls and its speed changes from another one.
    fn mean(&self, movement: &Movement, before: [f64; 2]) -> [f64; 2] {
        if movement.rules.keeps_fall {
            self.speed
        } else {
            [0, 1].map(|axis| before[axis].midpoint(self.speed[axis]))
        }
    }

    /// Takes only the part of its speed away that leads into the floor that it reaches with a speed up. So a slope turns a fall into
    /// a level speed.
    fn graze(&mut self, (out, up): ([f64; 3], f64)) {
        let into = self.speed[0] * out[0] + self.speed[1] * out[1] + up * out[2];
        self.speed = moved(self.speed, [out[0], out[1]], -into);
    }

    /// Flies for a frame with one speed for all directions together, by keys that lead ahead, to the right and up as seen from
    /// its view.
    pub fn soar(
        &mut self,
        movement: &Movement,
        climb: &mut Climb,
        (keys, view): ([f64; 3], [[f64; 3]; 3]),
        (walls, heights): (Walls<impl Borrow<Outline>>, [f64; 2]),
    ) {
        let Some(whole) = movement.flight.and_then(|flight| flight.whole) else {
            return;
        };
        self.share = lead(&movement.directions, [keys[0], keys[1]]).1 * self.haste;
        let before = [self.speed[0], self.speed[1], climb.speed];
        let soaring = Soaring { whole, keys, view };
        let (speed, drive) = self.thrust(movement, &soaring, before, self.frame);
        self.speed = [speed[0], speed[1]];
        climb.speed = speed[2];
        self.drive = Drive {
            from: [drive.from[0], drive.from[1]],
            gain: [drive.gain[0], drive.gain[1]],
            most: drive.most,
        };
        climb.drive = Drive {
            from: drive.from[2],
            gain: drive.gain[2],
            most: drive.most,
        };
        let mirrored = movement.bounces.then_some([before[0], before[1]]);
        self.step(&walls, mirrored, self.speed, self.frame);
        climb.travel(movement, climb.speed * self.frame, heights);
        self.choose(movement);
    }

    /// Returns a speed after some time in which it flies along its view, and what has changed it.
    pub(crate) fn thrust(
        &self,
        movement: &Movement,
        Soaring { whole, keys, view }: &Soaring,
        speed: [f64; 3],
        time: f64,
    ) -> ([f64; 3], Drive<[f64; 3]>) {
        let grip = Grip {
            friction: whole.friction,
            braking: whole.friction * movement.braking_friction,
            deceleration: whole.braking,
            acceleration: movement.acceleration,
            most: self.most(movement),
            full: self.most(movement),
            is_fluid: true,
            terrain: Terrain {
                loss: 0.0,
                gain: whole.gain,
            },
            is_free: movement.rules.is_free,
            ..Grip::default()
        };
        grip.change(
            speed,
            way_through(weighed(&movement.directions, *keys), *view),
            time,
        )
    }

    /// Notices what its keys want, which are parts of the directions ahead and to the right.
    pub fn follow(&mut self, movement: &Movement, keys: [f64; 2]) {
        self.share = lead(&movement.directions, keys).1 * self.haste * self.press;
    }

    /// Returns the direction of some keys, if any is used.
    pub(crate) fn way(
        &self,
        movement: &Movement,
        keys: [f64; 2],
        directions: [[f64; 2]; 2],
    ) -> Option<[f64; 2]> {
        way_of(lead(&movement.directions, keys).0, directions)
    }

    /// Ends a frame in which a hit may have made it slower.
    pub fn finish(&mut self, movement: &Movement, is_shaken: bool) {
        self.recover(movement, is_shaken);
        self.choose(movement);
    }

    /// Moves it for a frame without friction and keys. What is solid takes the speed away that leads into
    /// it.
    pub fn slide(&mut self, walls: Walls<impl Borrow<Outline>>) {
        self.step(&walls, None, self.speed, self.frame);
    }

    /// Changes its speed by its keys on the ground for some time.
    pub(crate) fn drive(
        &mut self,
        movement: &Movement,
        keys: [f64; 2],
        directions: [[f64; 2]; 2],
        time: f64,
    ) {
        let (keys, _) = lead(&movement.directions, keys);
        let (rules, most) = (&movement.rules, self.most(movement));
        let grip = Grip {
            friction: movement.friction,
            braking: movement.friction * movement.braking_friction,
            deceleration: movement.braking_deceleration,
            acceleration: movement.acceleration * self.press,
            most: most * self.pressed(),
            full: most,
            is_fluid: false,
            terrain: rules.ground,
            slow: [rules.slow, rules.slow_like],
            is_free: rules.is_free,
        };
        (self.speed, self.drive) = grip.change(self.speed, way_of(keys, directions), time);
    }

    /// Changes its speed for some time by its keys in the air.
    fn glide(&mut self, movement: &Movement, keys: [f64; 2], directions: [[f64; 2]; 2], time: f64) {
        let (keys, _) = lead(&movement.directions, keys);
        self.sway(
            movement,
            movement.air_control,
            way_of(keys, directions),
            time,
        );
    }

    /// Changes its speed for some time in the air, where only its control and the friction of the air count. The friction does
    /// nothing to a body that falls, unless it is faster than its keys make it.
    fn sway(&mut self, movement: &Movement, control: f64, way: Option<[f64; 2]>, time: f64) {
        let control = if movement.rules.keeps_control {
            control
        } else {
            Self::boosted(self.speed, control)
        };
        self.blow(movement, control, way, time);
    }

    /// Returns the share of its acceleration that somebody with a speed has in the air. If that is slow, it is higher, but never more than all of it, whatever
    /// part of their way the keys lead along the ground (0x142b2f820 in KovaaKs, 0x1429f2ae0 in Aimbeast).
    pub(crate) fn boosted(speed: [f64; 2], control: f64) -> f64 {
        if speed[0].hypotenuse(speed[1]) < PHYSICS.walking.slow {
            (control * PHYSICS.walking.boost).min(1.0)
        } else {
            control
        }
    }

    /// Changes its speed by its keys on the ground for some time if nothing is the highest speed for that. An acceleration below 0 has none, so it only turns a body
    /// around that already moves (0x1429f7264 to 0x1429f72a8 and 0x1429f3165 in Aimbeast).
    pub(crate) fn turn_back(
        &mut self,
        movement: &Movement,
        keys: [f64; 2],
        directions: [[f64; 2]; 2],
        time: f64,
    ) {
        let share = std::mem::take(&mut self.share);
        self.drive(movement, keys, directions, time);
        self.share = share;
    }

    /// Changes its speed for some time in the air with a share of its acceleration, whose length is cut to the whole one, also if it leads the other way
    /// (0x142b37db0, and 0x1429fb3c2 to 0x1429fb480 in Aimbeast).
    pub(crate) fn blow(
        &mut self,
        movement: &Movement,
        control: f64,
        way: Option<[f64; 2]>,
        time: f64,
    ) {
        let friction = if self.is_dragged(movement) {
            movement.air_friction
        } else {
            0.0
        };
        let rules = &movement.rules;
        let most = rules.air_speed.unwrap_or_else(|| self.most(movement));
        let grip = Grip {
            friction,
            braking: friction * movement.braking_friction,
            deceleration: 0.0,
            acceleration: movement.acceleration
                * (control * self.press * self.part).clamp(-1.0, 1.0)
                / self.part,
            most: most * self.pressed(),
            full: most,
            is_fluid: false,
            terrain: rules.air,
            slow: [0.0; 2],
            is_free: rules.is_free,
        };
        (self.speed, self.drive) = grip.change(self.speed, way, time);
    }

    /// Moves it for some time. The games look for what is solid along the whole way, so a fast body takes several steps
    /// that are no longer than its radius, and cannot get to the other side of a thin wall between two of them.
    /// They take a speed of their own, until something solid changes that of the body.
    fn step(
        &mut self,
        walls: &Walls<impl Borrow<Outline>>,
        mut mirrored: Option<[f64; 2]>,
        mut taken: [f64; 2],
        frame: f64,
    ) {
        let steps = steps(taken, frame, walls.radius.max(PHYSICS.walking.smallest));
        self.touches = [None; 2];
        self.wanted = self.speed;
        for _ in 0..steps as usize {
            let before = self.speed;
            self.advance(walls, mirrored, taken, frame / steps);
            if self.speed != before {
                taken = self.speed;
            }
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
        taken: [f64; 2],
        time: f64,
    ) {
        let Walls {
            near,
            others,
            radius,
            reach,
        } = *walls;
        let way = taken[0].hypotenuse(taken[1]) * time;
        self.place = moved(self.place, taken, time);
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
pub fn lead(factors: &Directions, [ahead, right]: [f64; 2]) -> ([f64; 2], f64) {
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
    let length = ahead.hypotenuse(right);
    let way = |axis| (directions[0][axis] * ahead + directions[1][axis] * right) / length;
    (length > 0.0).then(|| [0, 1].map(way))
}

/// Returns the directions ahead, to the right and up of a view that leads some way, or the level ones if it leads nowhere.
pub fn sight(way: [f64; 3]) -> [[f64; 3]; 3] {
    let level = way[0].hypotenuse(way[1]);
    let (yaw, pitch) = (
        way[1].arctangent_over(way[0]),
        way[2].arctangent_over(level),
    );
    let ((y, x), (up, out)) = (yaw.sine_cosine(), pitch.sine_cosine());
    [
        [out * x, out * y, up],
        [-y, x, 0.0],
        [-up * x, -up * y, out],
    ]
}

/// Returns the keys ahead, to the right and up of somebody who flies along its view or leans, as its game weighs them before it adds them up. If the way ahead
/// has the larger part, that key gets longer, and else the one to the side does (0x14106db20, 0x14106dc80 and 0x14106ce50 in KovaaKs).
pub fn weighed(factors: &Directions, [ahead, right, up]: [f64; 3]) -> [f64; 3] {
    let part = if ahead < 0.0 {
        factors.back_part
    } else {
        factors.ahead_part
    };
    if part > 1.0 {
        [ahead * part, right, up]
    } else {
        [ahead, right / part, up]
    }
}

/// Returns the direction of some keys ahead, to the right and up, as seen from a view, if any is used.
pub fn way_through(keys: [f64; 3], view: [[f64; 3]; 3]) -> Option<[f64; 3]> {
    let way: [f64; 3] = array::from_fn(|axis| along(view.map(|side| side[axis]), keys));
    let whole = length(way);
    (whole > PHYSICS.walking.nothing).then(|| way.map(|part| part / whole))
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
    let far = way[0].hypotenuse(way[1]);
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
    let length = way[0].hypotenuse(way[1]).max(1.0);
    let [x, y] = way.map(|part| part / length);
    [[x, y], [-y, x]]
}

#[cfg(test)]
mod tests;
