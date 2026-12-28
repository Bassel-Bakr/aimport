//! A jetpack that starts and stops by its own times, and minds the floor and the ceiling.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::PHYSICS;

use crate::distances::draw;
use crate::heights::dice::Dice;
use contracts::scenario::profiles::Range;

/// When a jetpack starts and stops, and what it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jet {
    /// Time until it may start.
    pub interval: Range,
    /// Time until it may stop.
    pub duration: Range,
    /// Chance to start after each time.
    pub starts: f64,
    /// Chance to stop after each time.
    pub stops: f64,
    /// Its acceleration, of which each start draws one.
    pub force: Range,
    /// Time after each start until that is there in full. It grows evenly.
    pub ramp: f64,
    /// Highest speed up while it is on, whatever led to it.
    pub speed: f64,
    /// How much of the speed of a fall it takes away in each second.
    pub braking: f64,
    /// How close the floor has to be so that it starts at once, and the ceiling so that it stops.
    pub clearances: [f64; 2],
    /// Whether it also starts at once when the bot stands on the ground.
    pub grounded: bool,
    /// The jump before each start, if there is one.
    pub jump: Option<Hop>,
}

/// A jump that comes before the start of a jetpack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hop {
    /// Its speed.
    pub speed: f64,
    /// Room above the bot that it needs. Without that, the jetpack still starts.
    pub room: f64,
    /// Whether it also comes in the air. If not, the jetpack does not start there and waits anew.
    pub in_air: bool,
    /// Time from the jump to the start.
    pub delay: Range,
}

/// Whether a jetpack is on. It has a timer for each, and the one for the next stop also goes on after the
/// ceiling has stopped it.
#[derive(Debug)]
pub struct Burner {
    /// Its full acceleration since its last start, if it is on.
    force: Option<f64>,
    /// When it has that.
    full: f64,
    /// When it tries to start.
    start: f64,
    /// When it tries to stop.
    stop: f64,
    /// When it starts after a jump.
    follows: f64,
}

impl Burner {
    /// Returns a jetpack that is off and waits for its first start.
    pub fn new(jet: &Jet, now: f64, dice: &mut Dice) -> Self {
        Self {
            force: None,
            full: now,
            start: now + ending(draw(jet.interval, dice)),
            stop: f64::INFINITY,
            follows: f64::INFINITY,
        }
    }

    /// Returns the speed up of a bot after a frame with its jetpack, before gravity changes it. The bot has
    /// some room below and above it, and stands on the ground without any below. A start close to the floor gives force from the next frame
    /// on, and the frame in which the ceiling stops the jetpack still brakes a fall (`Jetpack Apply Force`, `AB_M_BOT.txt` L4437-4526).
    pub fn step(
        &mut self,
        jet: &Jet,
        [below, above]: [f64; 2],
        speed: f64,
        now: f64,
        dice: &mut Dice,
    ) -> f64 {
        let stands = below <= 0.0;
        if now >= self.follows {
            self.turn_on(jet, now, dice);
        }
        let mut starts = self.switch(jet, now, dice);
        if starts {
            self.begin(jet, stands, now, dice);
        }
        let [floor, ceiling] = jet.clearances;
        let force = self.force;
        if force.is_none() && !starts && (below < floor || jet.grounded && stands) {
            starts = true;
            self.begin(jet, stands, now, dice);
        }
        let can_jump = |hop: &Hop| (hop.in_air || stands) && above >= hop.room;
        let hop = jet.jump.filter(|hop| starts && can_jump(hop));
        let speed = hop.map_or(speed, |hop| hop.speed);
        let Some(force) = force else {
            return speed;
        };
        let kept = 1.0 - (jet.braking * PHYSICS.clock.frame).min(1.0);
        let braked = if speed < 0.0 { speed * kept } else { speed };
        if above < ceiling {
            self.turn_off(jet, now, dice);
            return braked;
        }
        let missing = ((self.full - now) / jet.ramp.max(PHYSICS.clock.frame)).clamp(0.0, 1.0);
        let force = force * (1.0 - missing);
        (braked + force * PHYSICS.clock.frame).min(jet.speed)
    }

    /// Does what the timers want if they are over, and tells whether it is time to start.
    fn switch(&mut self, jet: &Jet, now: f64, dice: &mut Dice) -> bool {
        if now >= self.stop {
            self.stop = now + ending(draw(jet.duration, dice));
            if dice.roll() < jet.stops {
                self.stop = f64::INFINITY;
                self.turn_off(jet, now, dice);
            }
        }
        let is_due = now >= self.start;
        if is_due {
            self.start = now + ending(draw(jet.interval, dice));
        }
        is_due && dice.roll() < jet.starts
    }

    /// Starts it at once, or some time after a jump. It waits anew if the bot cannot jump because it is in the air. A jump
    /// before the end of that time does not change it.
    fn begin(&mut self, jet: &Jet, stands: bool, now: f64, dice: &mut Dice) {
        match jet.jump {
            None => self.turn_on(jet, now, dice),
            Some(hop) if !hop.in_air && !stands => {
                self.follows = f64::INFINITY;
                self.turn_off(jet, now, dice);
            }
            Some(hop) if self.follows == f64::INFINITY => {
                self.start = f64::INFINITY;
                self.follows = now + draw(hop.delay, dice);
            }
            Some(_) => self.start = f64::INFINITY,
        }
    }

    /// Starts it.
    fn turn_on(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        self.follows = f64::INFINITY;
        self.force = Some(draw(jet.force, dice));
        self.full = now + jet.ramp;
        self.start = f64::INFINITY;
        self.stop = now + ending(draw(jet.duration, dice));
    }

    /// Stops it. It waits for its next start from now on.
    fn turn_off(&mut self, jet: &Jet, now: f64, dice: &mut Dice) {
        self.force = None;
        self.start = now + ending(draw(jet.interval, dice));
    }
}

/// Returns after which time a timer ends. One without a time never does.
fn ending(time: f64) -> f64 {
    if time > 0.0 { time } else { f64::INFINITY }
}

#[cfg(test)]
mod tests;
