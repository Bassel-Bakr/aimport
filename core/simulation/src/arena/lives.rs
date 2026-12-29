//! When characters come back after they died (0x141065350, 0x141073330, 0x141070a60 and 0x141064600 in KovaaKs,
//! docs/porting-followup.md, C-107).
//!
//! Two clocks count here. The time until a character comes back is a timer of the game, which runs after all characters have moved.
//! What follows are delays of the character itself, which count once in each of its frames and are over as soon as nothing is left.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use crate::SIMULATION;
use logic::Ledger;
use physics::heights::dice::Dice;

/// How a character comes back.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Terms {
    /// The least and the longest time until then.
    pub delay: [f64; 2],
    /// Whether it always takes the least time.
    pub is_least: bool,
    /// How long it appears before it is there.
    pub fading: f64,
    /// The group that only comes back together, or 0 if it is in none.
    pub group: i64,
}

/// What a frame of a character brings while it comes back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Step {
    /// Whether it loses its speed.
    pub stops: bool,
    /// Whether it is there again, if its place is still free.
    pub shows: bool,
    /// Whether it gets its gravity back, and its way of flying if that follows its view.
    pub lands: bool,
    /// Whether the recording begins that comes with appearing.
    pub plays: bool,
}

/// The delays of a character, in the order in which they come.
#[derive(Debug, Clone, Copy)]
enum Delay {
    /// Until it loses its speed.
    Settling,
    /// Until it is there.
    Fading,
    /// Until the time begins after which it can jump.
    Landing,
    /// Until its recording begins. The game only asks there whether the run has started, so it takes no time (0x1411f7590).
    Playing,
}

/// The lives of a character.
#[derive(Debug, Clone)]
pub struct Lives {
    /// How many it has left. One that starts with 0 never runs out of them, because this only gets lower.
    left: i64,
    /// How often it has died.
    pub deaths: u32,
    /// Whether it has never appeared yet.
    pub is_new: bool,
    /// When it comes back anew.
    timer: Option<f64>,
    /// When its jump key works again.
    jumps: Option<f64>,
    /// What is left of its delays, in the order of [`Delay`].
    delays: [Option<f64>; 4],
    /// Where it writes its timers down: that for coming back, that for looking for a place and that of its jump key.
    ledgers: [Ledger; 3],
}

/// Counts a delay down by a frame, and tells whether it is over.
fn count(delay: &mut Option<f64>, beat: f64) -> bool {
    let left = delay.map(|left| left - beat);
    let is_over = left.is_some_and(|left| left <= 0.0);
    *delay = left.filter(|_| !is_over);
    is_over
}

impl Lives {
    /// Returns the lives of a new character, of which there is no end if it has 0. It writes three timers down: that for coming back, that
    /// for looking for a place and that of its jump key.
    pub fn new(left: i64, ledgers: [Ledger; 3]) -> Self {
        Self {
            left,
            deaths: 0,
            is_new: true,
            timer: None,
            jumps: None,
            delays: [None; 4],
            ledgers,
        }
    }

    /// Takes one of its lives, and tells whether that was the last one.
    pub fn lose(&mut self) -> bool {
        self.left -= 1;
        self.left == 0
    }

    /// Tells whether it has just lost the last one.
    pub fn is_out(&self) -> bool {
        self.left == 0
    }

    /// Waits until it comes back, instead of what it waited for until now. Without a time to wait, it has to come back at once, which
    /// this tells.
    pub fn wait(&mut self, terms: &Terms, now: f64, dice: &mut Dice) -> bool {
        let [least, most] = terms.delay;
        let delay = if terms.is_least {
            least
        } else {
            least + dice.roll() * (most - least)
        };
        if delay > 0.0 {
            self.plan(Some(now + delay));
        }
        delay <= 0.0
    }

    /// Forgets its timers, because it comes back now.
    pub fn forget(&mut self) {
        self.plan(None);
        self.wait_to_jump(None);
    }

    /// Comes back anew at a time, or not any more. The game has one timer for that and for looking for a place (+0x560), so it does not look for
    /// one any more either.
    fn plan(&mut self, due: Option<f64>) {
        let [back, seeks, _] = &self.ledgers;
        self.timer = due;
        back.set(0, due.unwrap_or(f64::INFINITY));
        seeks.set(0, f64::INFINITY);
    }

    /// Lets its jump key work again at a time, or does not wait for that any more.
    fn wait_to_jump(&mut self, due: Option<f64>) {
        let [_, _, jumps] = &self.ledgers;
        self.jumps = due;
        jumps.set(0, due.unwrap_or(f64::INFINITY));
    }

    /// Looks for a place again as soon as timers run, because none was free, unless it comes back anew before that (0x141064600 and
    /// 0x143049b40).
    pub fn seek(&self) {
        let [_, seeks, _] = &self.ledgers;
        seeks.soon(0);
    }

    /// Comes back anew a little later, because somebody stood in its place when it should have been there.
    pub fn retry(&mut self, now: f64) {
        self.plan(Some(now + SIMULATION.arena_lives.retry));
    }

    /// Has a place, and tells whether it is there at once, as in its first life. A delay that already runs goes on.
    pub fn arrive(&mut self) -> bool {
        let is_first = std::mem::take(&mut self.is_new);
        if !is_first {
            self.delay(Delay::Settling, SIMULATION.arena_lives.settling);
        }
        is_first
    }

    /// Waits as well for the life before this one, which began with a delay that still goes on.
    pub fn linger(&mut self) {
        self.delay(Delay::Settling, SIMULATION.arena_lives.settling);
    }

    /// Is there now, so that it can jump a little later.
    pub fn land(&mut self) {
        self.delay(Delay::Landing, SIMULATION.arena_lives.settling);
    }

    /// Waits for its next frame, in which the recording begins that comes with appearing.
    pub fn play(&mut self) {
        self.delay(Delay::Playing, 0.0);
    }

    /// Begins a delay, unless it already runs.
    fn delay(&mut self, delay: Delay, time: f64) {
        self.delays[delay as usize].get_or_insert(time);
    }

    /// Lives for a frame of its own that ends now. A delay that follows another one only counts from the next frame on.
    pub fn step(&mut self, terms: &Terms, beat: f64, now: f64) -> Step {
        let [stops, shows, lands, plays] = self.delays.each_mut().map(|delay| count(delay, beat));
        if stops {
            let fading = terms.fading.max(SIMULATION.arena_lives.shortest);
            self.delay(Delay::Fading, fading);
        }
        if lands {
            self.wait_to_jump(Some(now + SIMULATION.arena_lives.jumping));
        }
        Step {
            stops,
            shows,
            lands,
            plays,
        }
    }

    /// Notices that it comes back now.
    pub fn wake(&mut self) {
        self.timer = None;
    }

    /// Notices that its jump key works again.
    pub fn jump(&mut self) {
        self.jumps = None;
    }
}
